"""Build assets/environments/*.env from Poly Haven HDRIs (CC0, polyhaven.com).

The ray-traced renderer mirrors a room in each watch's case. These are real
rooms: photo studios photographed as high-dynamic-range panoramas. An 8K
panorama is some 90 MB, so each is reduced here to a small map the shader
can look up directly, with blurrier copies for rougher metal.

Inputs (download the 8K EXR of each from https://polyhaven.com/hdris):
  photo_studio_01_8k.exr, studio_small_08_8k.exr,
  photo_studio_broadway_hall_8k.exr, studio_small_02_8k.exr,
  paul_lobe_haus_8k.exr

Usage:  python tools/make_environments.py <dir-with-the-exr-files> [preview-dir]

Needs numpy and OpenEXR (pip install numpy OpenEXR).

What is done to each panorama:
  * It is turned to the watch's point of view. The watch faces the camera,
    so the middle of the map (its pole) is what lies behind the camera, and
    the room's lamps ring it. The room is also turned about its vertical so
    that its brightest lamp is up and to the left, where every watch in
    Fuseau is lit from.
  * It is scaled so the half of the room the watch faces has the same
    average brightness in every map, and its lamps are capped, so that a
    case looks about as bright whichever room it is in.
  * It is blurred on the sphere by six growing amounts, one per level.

Output: a header (the bytes "FENV1", three zero bytes, then width, height
and level count as little-endian u32), then each level's pixels, row by
row, as RGBA half floats. Level n is half the size of level n-1.
"""

import struct
import sys
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parent.parent / "assets" / "environments"

# Output name -> Poly Haven asset.
ROOMS = {
    "white_room": "photo_studio_01",
    "octabox": "studio_small_08",
    "hall": "photo_studio_broadway_hall",
    "cyclorama": "studio_small_02",
    "atrium": "paul_lobe_haus",
}

WIDTH, HEIGHT = 256, 128
# Blur of each level, as the angular radius (radians) of its kernel.
BLURS = [0.0, 0.07, 0.15, 0.30, 0.55, 0.90]
# Average brightness of the half of the room the watch faces.
LEVEL = 0.42
# Lamps are capped at this, after scaling.
CAP = 24.0
# Where the brightest lamp is put: this far round from straight up the
# screen, towards the left.
LAMP_TURN = np.radians(45.0)


def read_exr(path):
    import OpenEXR

    channels = OpenEXR.File(str(path)).channels()
    if "RGB" in channels:
        return np.asarray(channels["RGB"].pixels, dtype=np.float32)
    return np.stack(
        [np.asarray(channels[c].pixels, dtype=np.float32) for c in "RGB"], axis=-1
    )


def shrink(image, factor):
    h, w, _ = image.shape
    return image.reshape(h // factor, factor, w // factor, factor, 3).mean(axis=(1, 3))


def directions(width, height, jitter=(0.5, 0.5)):
    """Unit vectors of a map's pixels, in the watch's frame: x right, y down
    the screen, z towards the camera. The map's top row is the pole at +z."""
    u = (np.arange(width) + jitter[0]) / width * 2.0 * np.pi
    v = (np.arange(height) + jitter[1]) / height * np.pi
    sin_v = np.sin(v)[:, None]
    return np.stack(
        [
            sin_v * np.cos(u)[None, :],
            sin_v * np.sin(u)[None, :],
            np.broadcast_to(np.cos(v)[:, None], (height, width)),
        ],
        axis=-1,
    ).astype(np.float32)


def look_up(panorama, world):
    """The panorama (equirectangular, y up) along world directions."""
    h, w, _ = panorama.shape
    longitude = np.arctan2(world[..., 0], -world[..., 2])
    latitude = np.arcsin(np.clip(world[..., 1], -1.0, 1.0))
    x = (longitude / (2.0 * np.pi) + 0.5) * w - 0.5
    y = (0.5 - latitude / np.pi) * h - 0.5
    x0 = np.floor(x).astype(int)
    y0 = np.clip(np.floor(y).astype(int), 0, h - 2)
    fx = (x - x0)[..., None]
    fy = np.clip(y - y0, 0.0, 1.0)[..., None]
    x0, x1 = x0 % w, (x0 + 1) % w
    top = panorama[y0, x0] * (1 - fx) + panorama[y0, x1] * fx
    bottom = panorama[y0 + 1, x0] * (1 - fx) + panorama[y0 + 1, x1] * fx
    return top * (1 - fy) + bottom * fy


def to_world(watch, yaw):
    """Watch-frame directions as the room's: the watch stands upright in
    it, facing the camera, turned `yaw` about the room's vertical."""
    x, y, z = watch[..., 0], watch[..., 1], watch[..., 2]
    # Room: x right, y up, -z ahead of the camera. The watch faces the
    # camera, so what it mirrors straight back lies behind the camera.
    rx, ry, rz = x, -y, z
    c, s = np.cos(yaw), np.sin(yaw)
    return np.stack([c * rx + s * rz, ry, -s * rx + c * rz], axis=-1)


def from_room(panorama, yaw):
    """The room as the watch sees it, each pixel an average over its area."""
    total = np.zeros((HEIGHT, WIDTH, 3), dtype=np.float32)
    taps = [(i + 0.5) / 4 for i in range(4)]
    for jx in taps:
        for jy in taps:
            total += look_up(panorama, to_world(directions(WIDTH, HEIGHT, (jx, jy)), yaw))
    return total / 16.0


def luminance(image):
    return image @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)


def solid_angles(width, height):
    v = (np.arange(height) + 0.5) / height * np.pi
    return np.broadcast_to(np.sin(v)[:, None], (height, width)).astype(np.float32)


def blurred(source, weights, width, height, radius):
    """`source` convolved on the sphere with a kernel of this angular
    radius, sampled as a width x height map."""
    src_dirs = directions(source.shape[1], source.shape[0]).reshape(-1, 3)
    src = source.reshape(-1, 3) * weights.reshape(-1, 1)
    w = weights.reshape(-1)
    out_dirs = directions(width, height).reshape(-1, 3)
    out = np.empty((out_dirs.shape[0], 3), dtype=np.float32)
    sharpness = 1.0 / (radius * radius)
    for start in range(0, out_dirs.shape[0], 1024):
        cosines = out_dirs[start : start + 1024] @ src_dirs.T
        kernel = np.exp((cosines - 1.0) * sharpness)
        out[start : start + 1024] = (kernel @ src) / (kernel @ w)[:, None]
    return out.reshape(height, width, 3)


def brightest_azimuth(panorama):
    """Longitude of the room's main lamp: where a heavily blurred copy of
    its upper half is brightest."""
    small = shrink(panorama, panorama.shape[0] // 64)
    h, w, _ = small.shape
    capped = np.minimum(luminance(small), 50.0 * np.median(luminance(small)))
    column = capped[: h // 2 + h // 8].sum(axis=0)
    # Circular smoothing over about 40 degrees.
    span = max(w // 9, 1)
    padded = np.concatenate([column[-span:], column, column[:span]])
    smooth = np.convolve(padded, np.ones(2 * span + 1), mode="valid")
    return (np.argmax(smooth) + 0.5) / w * 2.0 * np.pi - np.pi


def build(name, asset, source_dir, preview_dir):
    panorama = shrink(read_exr(source_dir / f"{asset}_8k.exr"), 8)
    # The lamp is at this longitude in the room; ahead of the camera is
    # longitude 0, behind it pi. Seen by the watch, a lamp behind and to
    # the camera's left is mirrored up and to the left.
    yaw = brightest_azimuth(panorama) - (np.pi - LAMP_TURN)
    room = from_room(panorama, yaw)

    weights = solid_angles(WIDTH, HEIGHT)
    facing = weights * (directions(WIDTH, HEIGHT)[..., 2] > 0.0)
    room = np.minimum(room, 400.0 * np.median(luminance(room)))
    for _ in range(3):
        mean = (luminance(room) * facing).sum() / facing.sum()
        room = np.minimum(room * (LEVEL / mean), CAP)

    levels = []
    for n, radius in enumerate(BLURS):
        w, h = WIDTH >> n, HEIGHT >> n
        levels.append(room if n == 0 else blurred(room, weights, w, h, radius))

    OUT.mkdir(parents=True, exist_ok=True)
    with open(OUT / f"{name}.env", "wb") as f:
        f.write(b"FENV1\0\0\0")
        f.write(struct.pack("<3I", WIDTH, HEIGHT, len(levels)))
        for level in levels:
            rgba = np.concatenate(
                [level, np.ones(level.shape[:2] + (1,), dtype=np.float32)], axis=-1
            )
            f.write(rgba.astype("<f2").tobytes())

    if preview_dir:
        from PIL import Image

        strip = np.concatenate(
            [
                np.repeat(np.repeat(l, WIDTH // l.shape[1], axis=1), WIDTH // l.shape[1], axis=0)
                for l in levels[:4]
            ],
            axis=0,
        )
        shown = (np.clip(strip / (1.0 + strip) * 1.6, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)
        Image.fromarray(shown).save(Path(preview_dir) / f"{name}.png")
    print(f"{name}: lamp at {np.degrees(yaw):.0f} deg, peak {room.max():.1f}")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    source_dir = Path(sys.argv[1])
    preview_dir = sys.argv[2] if len(sys.argv) > 2 else None
    for name, asset in ROOMS.items():
        build(name, asset, source_dir, preview_dir)


if __name__ == "__main__":
    main()
