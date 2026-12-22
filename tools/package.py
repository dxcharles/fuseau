"""Build a portable archive and native package for the current Rust host."""
import argparse
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from xml.sax.saxutils import quoteattr

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "assets/icon"


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8")


def notices(meta, dest):
    """Inventory the host build, including build dependencies, excluding dev-only edges."""
    dest.mkdir(parents=True, exist_ok=True)
    for name in ("LICENSE-MIT", "LICENSE-APACHE", "THIRD_PARTY_NOTICES.md", "assets/fonts/OFL.txt"):
        (dest / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, dest / name)
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    seen = set()
    pending = [meta["resolve"]["root"]]
    while pending:
        ident = pending.pop()
        if ident in seen:
            continue
        seen.add(ident)
        for dep in nodes[ident]["deps"]:
            if any(k["kind"] != "dev" for k in dep["dep_kinds"]):
                pending.append(dep["pkg"])
    # Registry crates, and the patched copies under vendor/ (not Fuseau itself).
    vendor = ROOT / "vendor"
    packages = [p for p in meta["packages"] if p["id"] in seen and (
        p["source"] or Path(p["manifest_path"]).parent.parent == vendor)]
    folders = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
    texts = {}
    entries = []
    for p in packages:
        name, version = p["name"], p["version"]
        folder = Path(p["manifest_path"]).parent
        if name.startswith("iced_") and "iced" in folders:
            folder = folders["iced"]
        if name == "clipboard-win" and "error-code" in folders:
            folder = folders["error-code"]  # same Boost 1.0 text
        files = [f for f in sorted(folder.iterdir()) if f.is_file() and
                 f.name.lower().startswith(("license", "licence", "notice", "copying"))]
        if p["license_file"]:
            files.append(Path(p["manifest_path"]).parent / p["license_file"])
        if not files and "Apache-2.0" in (p["license"] or ""):
            files.append(ROOT / "LICENSE-APACHE")
        refs = []
        for f in files:
            text = f.read_text(encoding="utf-8", errors="replace").strip()
            if text:
                refs.append(str(texts.setdefault(text, len(texts) + 1)))
        if p["license"] == "CC0-1.0":
            refs.append("https://creativecommons.org/publicdomain/zero/1.0/legalcode")
        entries.append("\n".join([
            f"{name} {version}    {p['license'] or 'see license file'}",
            f"https://crates.io/crates/{name}/{version}",
            f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
            "Notices: " + (", ".join(refs) or "see upstream source"),
        ] + ([f"Patched for Fuseau: see vendor/{name}/README.md in the Fuseau source"] if not p["source"] else [])))
    entries.extend(f"--- Notice {number} ---\n{text}" for text, number in texts.items())
    (dest / "DEPENDENCIES.txt").write_text("\n\n".join(entries) + "\n", encoding="utf-8")


def windows(stage, out, version, arch):
    arch = {"x86_64": "x64", "aarch64": "arm64"}[arch]
    sdk = Path(os.environ["ProgramFiles(x86)"]) / "Windows Kits/10/bin"
    makeappx = shutil.which("makeappx") or sorted(sdk.glob("*/x64/makeappx.exe"))[-1]
    publisher = os.getenv("FUSEAU_PUBLISHER", "CN=dxcharles")
    for size in (64, 256):
        shutil.copy2(ICONS / f"fuseau-{size}.png", stage)
    (stage / "AppxManifest.xml").write_text(f"""<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
 xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
 xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
 IgnorableNamespaces="uap rescap">
 <Identity Name="dxcharles.Fuseau" Publisher={quoteattr(publisher)} Version="{version}.0" ProcessorArchitecture="{arch}"/>
 <Properties><DisplayName>Fuseau</DisplayName><PublisherDisplayName>dxcharles</PublisherDisplayName>
 <Logo>fuseau-64.png</Logo></Properties>
 <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0"/></Dependencies>
 <Resources><Resource Language="en-us"/></Resources>
 <Applications><Application Id="Fuseau" Executable="fuseau.exe" EntryPoint="Windows.FullTrustApplication">
 <uap:VisualElements DisplayName="Fuseau" Description="Mechanical world clock" BackgroundColor="transparent"
 Square150x150Logo="fuseau-256.png" Square44x44Logo="fuseau-64.png"/>
 </Application></Applications>
 <Capabilities><rescap:Capability Name="runFullTrust"/></Capabilities>
</Package>
""", encoding="utf-8")
    package = f"{out}-unsigned.msix"
    run(makeappx, "pack", "/o", "/d", stage, "/p", package)


def macos(stage, out, version):
    disk = stage.parent / "disk"
    app = disk / "Fuseau.app"
    contents = app / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    shutil.copy2(stage / "fuseau", contents / "MacOS/fuseau")
    resources = contents / "Resources"
    shutil.copytree(stage, resources, ignore=shutil.ignore_patterns("fuseau"))
    iconset = stage.parent / "Fuseau.iconset"
    iconset.mkdir()
    for size in (16, 32, 128, 256, 512):
        for factor in (1, 2):
            suffix = "@2x" if factor == 2 else ""
            target = iconset / f"icon_{size}x{size}{suffix}.png"
            pixels = size * factor
            run("sips", "-Z", str(pixels), ICONS / "fuseau-1024.png", "--out", target)
    run("iconutil", "-c", "icns", iconset, "-o", resources / "Fuseau.icns")
    (contents / "Info.plist").write_bytes(plistlib.dumps(dict(
        CFBundleName="Fuseau", CFBundleExecutable="fuseau", CFBundlePackageType="APPL",
        CFBundleIdentifier="com.github.dxcharles.fuseau", CFBundleIconFile="Fuseau.icns",
        CFBundleVersion=version, CFBundleShortVersionString=version,
    )))
    identity = os.getenv("FUSEAU_MAC_IDENTITY")
    profile = os.getenv("FUSEAU_NOTARY_PROFILE")
    if profile and not identity:
        sys.exit("FUSEAU_NOTARY_PROFILE needs FUSEAU_MAC_IDENTITY: Apple notarizes signed files only")
    if identity:
        run("codesign", "--force", "--options", "runtime", "--timestamp", "--sign", identity, app)
        run("codesign", "--verify", "--strict", app)
    (disk / "Applications").symlink_to("/Applications")
    dmg = f"{out}.dmg" if identity else f"{out}-unsigned.dmg"
    run("hdiutil", "create", "-ov", "-volname", "Fuseau", "-srcfolder", disk, "-format", "UDZO", dmg)
    run("hdiutil", "verify", dmg)
    if identity:
        # The disk image carries its own signature, apart from the app inside.
        run("codesign", "--force", "--timestamp", "--sign", identity, dmg)
        run("codesign", "--verify", "--strict", dmg)
    if profile:
        run("xcrun", "notarytool", "submit", dmg, "--keychain-profile", profile, "--wait")
        # Stapling fails unless Apple accepted the file, whatever notarytool returned.
        run("xcrun", "stapler", "staple", dmg)
        run("xcrun", "stapler", "validate", dmg)
        run("spctl", "--assess", "--type", "open", "--context", "context:primary-signature",
            "--verbose", dmg)


def linux(stage, out, version, arch):
    architecture = {"x86_64": "amd64", "aarch64": "arm64"}[arch]
    root = stage.parent / "deb"
    (root / "DEBIAN").mkdir(parents=True)
    (root / "DEBIAN/control").write_text(
        f"Package: fuseau\nVersion: {version}\nArchitecture: {architecture}\n"
        "Maintainer: dxcharles <32532996+dxcharles@users.noreply.github.com>\n"
        "Depends: libc6, libgcc-s1, libxkbcommon0, libwayland-client0 | libx11-6\n"
        "Description: Mechanical world clock with offline city search\n", encoding="utf-8")
    (root / "usr/bin").mkdir(parents=True)
    shutil.copy2(stage / "fuseau", root / "usr/bin/fuseau")
    share = root / "usr/share"
    shutil.copytree(stage, share / "doc/fuseau", ignore=shutil.ignore_patterns("fuseau"))
    icons = share / "icons/hicolor/256x256/apps"
    icons.mkdir(parents=True)
    shutil.copy2(ICONS / "fuseau-256.png", icons / "fuseau.png")
    (share / "applications").mkdir()
    (share / "applications/fuseau.desktop").write_text(
        "[Desktop Entry]\nName=Fuseau\nType=Application\nExec=fuseau\nIcon=fuseau\n"
        "Terminal=false\nCategories=Utility;Clock;\nStartupWMClass=fuseau\n",
        encoding="utf-8")
    run("dpkg-deb", "--root-owner-group", "--build", root, f"{out}.deb")
    run("dpkg-deb", "--info", f"{out}.deb")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--portable-only", action="store_true")
    args = parser.parse_args()
    host = next(line.split()[1] for line in output("rustc", "-vV").splitlines() if line.startswith("host:"))
    meta = json.loads(output("cargo", "metadata", "--format-version", "1", "--locked",
                             "--offline", "--filter-platform", host))
    version = next(p["version"] for p in meta["packages"] if p["id"] == meta["resolve"]["root"])
    exe = "fuseau.exe" if sys.platform == "win32" else "fuseau"
    target = Path(meta["target_directory"])
    dist = target / "dist"
    dist.mkdir(exist_ok=True)
    out = dist / f"fuseau-{version}-{host}"
    with tempfile.TemporaryDirectory(dir=target) as work:
        stage = Path(work) / "Fuseau"
        notices(meta, stage)
        shutil.copy2(target / "release" / exe, stage)
        fmt = "zip" if sys.platform == "win32" else "gztar"
        shutil.make_archive(str(out), fmt, root_dir=work, base_dir="Fuseau")
        if not args.portable_only:
            arch = host.split("-")[0]
            if sys.platform == "win32":
                windows(stage, out, version, arch)
            elif sys.platform == "darwin":
                macos(stage, out, version)
            elif sys.platform.startswith("linux"):
                linux(stage, out, version, arch)
    print(f"Packages in {dist}")


if __name__ == "__main__":
    main()
