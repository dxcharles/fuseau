// A watch's case and dial ground, ray-traced. See traced.rs.
//
// Lengths are in case radii: the case's edge is at 1. The dial lies in the
// plane z = 0, seen from straight above; x runs right and y down the
// screen. All colour is linear light until the last step.

struct Uniforms {
    // Case reflectance, roughness.
    metal: vec4f,
    // Dial centre, subsurface level.
    centre: vec4f,
    // Dial edge, 1 if the target wants sRGB-encoded values.
    edge: vec4f,
    // Shape (0 round, 1 octagon, 2 diver), radius of the dial opening,
    // 1 if the room is a map.
    form: vec4f,
    // The diver's insert.
    insert: vec4f,
}

@group(0) @binding(0) var<uniform> u: Uniforms;
// A photographed room, as the watch sees it: the map's top edge is what
// lies straight out from the dial, towards the camera, and its bottom edge
// what lies behind the watch. Each level is blurrier than the last.
@group(0) @binding(1) var room_map: texture_2d<f32>;
@group(0) @binding(2) var room_sampler: sampler;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Vertex {
    // One triangle over the viewport, which is the watch's bounds.
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    var out: Vertex;
    out.position = vec4f(x, y, 0.0, 1.0);
    out.at = vec2f(x, -y);
    return out;
}

// The case fills 0.93 of the square, leaving room for its shadow.
const CASE: f32 = 0.93;
// Where a plain bezel begins: the radius of a full-sized dial.
const RIM: f32 = 0.86;
// Height of the opening's wall above the dial: a watch's dial sits just
// under its bezel, not down a well.
const WALL_HEIGHT: f32 = 0.010;
// Octogone: the flats of the bezel's octagon, from the centre, and those
// of the wider octagonal case it sits on.
const FLATS: f32 = 0.9193;
const CASE_FLATS: f32 = 0.9655;

// The lamp that casts shadows: up and to the left, and wide enough for
// soft ones.
const LAMP: vec3f = vec3f(-0.5494, -0.5494, 0.6295);
const LAMP_SPREAD: f32 = 0.11;
// Share of the dial's light that comes from the room, not the lamp.
const ROOM: f32 = 0.30;

const GOLDEN: f32 = 2.3999632;

fn opening() -> f32 {
    return u.form.y;
}

// How far out `p` is, measured against a regular octagon with flats at
// 12, 3, 6 and 9 and between them (the distance to the flat it lies
// under), with the direction that flat faces.
fn octagon(p: vec2f) -> vec3f {
    let q = abs(p);
    let diagonal = (q.x + q.y) * 0.70710678;
    var reach = max(q.x, q.y);
    var face = vec2f(sign(p.x), 0.0);
    if q.y > q.x {
        face = vec2f(0.0, sign(p.y));
    }
    if diagonal > reach {
        reach = diagonal;
        face = sign(p) * 0.70710678;
    }
    return vec3f(reach, face);
}

// How far `p` is outside the case's silhouette; negative inside it.
fn beyond_case(p: vec2f) -> f32 {
    if u.form.x > 0.5 && u.form.x < 1.5 {
        return octagon(p).x - CASE_FLATS;
    }
    return length(p) - 1.0;
}

// ------------------------------------------------------------------ dial

// Is the lamp, in direction `to`, seen from `p` on the dial? The ray
// leaves the opening where it crosses the wall's circle; it clears the
// wall if it has climbed above it by then.
fn sees(p: vec2f, to: vec3f) -> f32 {
    let d = to.xy;
    let a = dot(d, d);
    let b = dot(p, d);
    let c = dot(p, p) - opening() * opening();
    let reach = (-b + sqrt(max(b * b - a * c, 0.0))) / max(a, 1e-6);
    let height = reach * to.z;
    return smoothstep(WALL_HEIGHT * 0.9, WALL_HEIGHT * 1.1, height);
}

// Light arriving at `at` on the dial: 1 in the open.
fn irradiance(at: vec2f) -> f32 {
    // Light diffusing in the dial cannot leave through its edge: what
    // would have come from beyond it comes back from as far inside.
    let edge = opening();
    let beyond = length(at);
    var p = at;
    if beyond >= edge {
        p = at * clamp(2.0 * edge - beyond, 0.0, edge - 1e-4) / beyond;
    }
    let rho = length(p);
    // Shadow rays to points across the lamp.
    let side = normalize(cross(LAMP, vec3f(0.0, 0.0, 1.0)));
    let up = cross(side, LAMP);
    var lit = 0.0;
    const RAYS: i32 = 6;
    for (var i = 0; i < RAYS; i++) {
        let turn = f32(i) * GOLDEN;
        let out = sqrt((f32(i) + 0.5) / f32(RAYS)) * LAMP_SPREAD;
        let to = normalize(LAMP + (side * cos(turn) + up * sin(turn)) * out);
        lit += sees(p, to);
    }
    lit /= f32(RAYS);
    // The wall hides part of the room from a point at its foot.
    let open = 1.0 - 0.35 * exp(-(edge - rho) / (WALL_HEIGHT * 2.0));
    return lit * (1.0 - ROOM) + ROOM * open;
}

// The dial at `p`: its own colour under the light that reaches it, or,
// when it is translucent, under the light that entered all around and
// diffused to here.
fn dial(p: vec2f) -> vec3f {
    let rho = length(p);
    let albedo = mix(u.edge.rgb, u.centre.rgb, min((1.0 - rho / opening()) * 1.6, 1.0));
    let level = u.centre.a;
    if level < 0.004 {
        return albedo * irradiance(p);
    }
    // Mean free paths: red travels furthest, as in enamel, lacquer, skin.
    let path = level * 0.085 * vec3f(1.0, 0.46, 0.26);
    let far = 5.0 * path.x;
    var gathered = vec3f(0.0);
    var weight = vec3f(0.0);
    const SAMPLES: i32 = 28;
    for (var k = 0; k < SAMPLES; k++) {
        // Evenly spaced in radius: the 1/r of the diffusion profile is
        // then in how thinly the outer samples are spread.
        let r = far * (f32(k) + 0.5) / f32(SAMPLES);
        let turn = f32(k) * GOLDEN;
        let origin = p + r * vec2f(cos(turn), sin(turn));
        let w = exp(-r / path) + exp(-r / (3.0 * path));
        gathered += w * irradiance(origin);
        weight += w;
    }
    return albedo * gathered / weight;
}

// ---------------------------------------------------------------- studio

// How much of a soft-edged round lamp at `centre` the ray sees.
fn lamp(ray: vec3f, centre: vec3f, half_angle: f32, soft: f32) -> f32 {
    let lo = cos(min(half_angle + soft, 3.1));
    let hi = cos(max(half_angle - soft, 0.0));
    return smoothstep(lo, hi + 1e-4, dot(ray, centre));
}

// The room a watch is photographed in, seen along `ray`. Metal has no
// colour of its own to show, only this: a large soft lamp overhead and to
// the left, whose edge passes near the zenith so that a level surface
// turning round the case swings from bright to dim; a small hard lamp
// lower down for glints; a weak fill from the lower right; grey walls, and
// a pale table under the watch, so that a surface turned away from the
// lamps dims but never goes black.
fn studio(ray: vec3f) -> f32 {
    let walls = mix(0.27, 0.36, smoothstep(-0.5, 0.55, ray.z));
    let key = 0.86 * lamp(ray, normalize(vec3f(-0.33, -0.33, 0.885)), 0.50, 0.13);
    let glint = 2.2 * lamp(ray, LAMP, 0.14, 0.04);
    let fill = 0.30 * lamp(ray, normalize(vec3f(0.55, 0.55, 0.63)), 0.30, 0.18);
    return walls + key + glint + fill;
}

// The room along `ray`, blurred by `blur` radians: the made-up studio, or
// the photographed one from its map.
fn room(ray: vec3f, blur: f32) -> vec3f {
    if u.form.z < 0.5 {
        return vec3f(studio(ray));
    }
    let across = atan2(ray.y, ray.x) / 6.2831853;
    let down = acos(clamp(ray.z, -1.0, 1.0)) / 3.1415927;
    // The levels' blurs roughly double, from 0.035.
    let level = clamp(log2(max(blur, 0.035) / 0.035), 0.0, 5.0);
    return textureSampleLevel(room_map, room_sampler, vec2f(across, down), level).rgb;
}

// The room as mirrored by a surface with this `normal`, seen from straight
// above. Reflection rays scatter about the mirror direction, by `rough`
// across the grain of the finish and `along` with it: a polished surface
// shows the lamps' edges, a blasted one their blur, a brushed one draws
// them out into streaks.
fn mirrored(normal: vec3f, rough: f32, along: f32) -> vec3f {
    let ray = vec3f(0.0, 0.0, -1.0) + 2.0 * normal.z * normal;
    // What the rays' spacing leaves out, the map's blur fills in.
    let blur = 0.6 * min(rough, along);
    var seen = vec3f(0.0);
    const RAYS: i32 = 9;
    for (var i = 0; i < RAYS; i++) {
        let turn = f32(i) * GOLDEN;
        let out = sqrt((f32(i) + 0.5) / f32(RAYS));
        let scatter = vec3f(cos(turn) * out * rough, sin(turn) * out * along, 0.0);
        seen += room(normalize(ray + scatter), blur);
    }
    return seen / f32(RAYS);
}

// ------------------------------------------------------------------ case

// A surface of the case: which way it faces, and how it is finished.
struct Facet {
    normal: vec3f,
    // Scatter of reflections across and along the finish's grain.
    rough: f32,
    along: f32,
    // 0 for the case's metal, 1 for the diver's ceramic insert.
    ceramic: f32,
    // Shade from parts standing above it.
    shade: f32,
}

// A surface leaning `tilt` radians from level towards `out`.
fn leaning(out: vec2f, tilt: f32) -> vec3f {
    return vec3f(out * sin(tilt), cos(tilt));
}

// The foot of a bezel at `inner`: a short flange facing the dial, turning
// into a polished chamfer.
fn foot_tilt(rho: f32, inner: f32) -> f32 {
    return mix(-0.95, -0.42, smoothstep(inner + 0.003, inner + 0.010, rho));
}

// The profile of a plain bezel from its foot at `inner` to the case's
// edge: the flange and chamfer, a broad top that is gently domed, level
// by the chamfer and leaning outward by the shoulder, and the rounded
// shoulder itself. The dome is what lets the top show the room turning
// round it; a dead-level one would mirror a single patch of ceiling.
fn bezel_tilt(rho: f32, inner: f32) -> f32 {
    let top = smoothstep(inner + 0.024, inner + 0.036, rho);
    let dome = mix(0.04, 0.34, smoothstep(inner + 0.03, 0.965, rho));
    let turn = smoothstep(0.955, 1.0, rho);
    return mix(mix(foot_tilt(rho, inner), dome, top), 0.80, turn * turn);
}

fn facet(p: vec2f) -> Facet {
    let rho = length(p);
    let out = p / max(rho, 1e-6);
    let rough = u.metal.a * 0.75 + 0.012;
    let kind = u.form.x;
    var f: Facet;
    f.rough = rough;
    f.along = rough;
    f.ceramic = 0.0;
    f.shade = 1.0;

    if kind < 0.5 {
        f.normal = leaning(out, bezel_tilt(rho, opening()));
        return f;
    }

    if kind < 1.5 {
        // Octogone. Which flat of the octagon is nearest, and how far out.
        let flat_under = octagon(p);
        let reach = flat_under.x;
        let face = flat_under.yz;
        if reach > CASE_FLATS - 0.014 {
            // The polished chamfer round the case's edge.
            f.normal = leaning(face, 0.80);
            f.rough = rough * 0.6;
            f.along = f.rough;
        } else if reach > FLATS {
            // The case below the bezel: eight brushed facets sloping
            // away, in the bezel's shadow where they pass under it.
            f.normal = leaning(face, 0.30);
            f.rough = max(rough, 0.30);
            f.along = rough * 0.35;
            f.shade = mix(0.78, 1.0, smoothstep(0.0, 0.02, reach - FLATS));
        } else if reach > FLATS * 0.972 {
            // The polished bevel round the top.
            f.normal = leaning(face, 0.62);
            f.rough = rough * 0.6;
            f.along = f.rough;
        } else if rho > opening() * 1.045 {
            // The top, brushed from 12 to 6: reflections scatter widely
            // across the grain, hardly at all along it.
            f.normal = leaning(face, 0.11);
            f.rough = max(rough, 0.30);
            f.along = rough * 0.35;
        } else {
            // The polished step down to the dial.
            f.normal = leaning(out, foot_tilt(rho, opening()));
        }
        return f;
    }

    // Plongeur. A polished lip round the dial, the insert, then the
    // bezel's grip out to the case's edge.
    if rho < opening() * 1.03 {
        f.normal = leaning(out, foot_tilt(rho, opening()));
    } else if rho < RIM {
        // The insert slopes gently outward, and is glazed.
        f.normal = leaning(out, 0.10);
        f.rough = 0.03;
        f.along = 0.03;
        f.ceramic = 1.0;
    } else {
        let turn = smoothstep(0.955, 1.0, rho);
        let grip = mix(-0.30, 0.10, smoothstep(RIM, RIM + 0.012, rho))
            + 0.24 * smoothstep(RIM + 0.012, 0.965, rho);
        f.normal = leaning(out, mix(grip, 0.80, turn * turn));
    }
    return f;
}

// The case at `p`, a point between the dial and the case's edge.
fn body(p: vec2f) -> vec3f {
    let f = facet(p);
    let seen = mirrored(f.normal, f.rough, f.along);
    var colour: vec3f;
    if f.ceramic > 0.5 {
        // Ceramic: its own colour, under a glaze that mirrors a little.
        colour = u.insert.rgb * 0.9 + 0.05 * seen;
    } else {
        // A metal reflects in its own colour, whiter at a glancing angle,
        // and a coated one has a thin clear sheen over it besides.
        let glance = 0.5 * pow(1.0 - f.normal.z, 5.0) * (1.0 - u.metal.a);
        colour = mix(u.metal.rgb, vec3f(1.0), glance) * seen + 0.025 * (1.0 - u.metal.a) * seen;
        // Where a case is turned from the lamps, the light it shows has
        // mostly come off metal once already, and is deeper in the metal's
        // hue for it: the shaded side of gold is amber, not olive.
        let hue = u.metal.rgb / max(max(u.metal.r, u.metal.g), max(u.metal.b, 1e-4));
        let dim = 1.0 - smoothstep(0.25, 0.9, dot(seen, vec3f(0.2126, 0.7152, 0.0722)));
        colour *= mix(vec3f(1.0), hue, 0.85 * dim);
    }
    colour *= f.shade;
    // A fine dark edge keeps the silhouette crisp on any window.
    colour *= mix(1.0, 0.82, smoothstep(-0.012, 0.0, beyond_case(p)));
    return colour;
}

// The case or the dial at `p`, with the dial's colour already found.
fn surface(p: vec2f, ground: vec3f) -> vec3f {
    let rho = length(p);
    if rho < opening() {
        return ground;
    }
    // Past the silhouette, a point just inside it.
    return body(p * (1.0 - max(beyond_case(p), 0.0) / max(rho, 1e-6)) * 0.9995);
}

// ----------------------------------------------------------------- pixel

// Highlights roll off instead of clipping.
fn rolled(c: vec3f) -> vec3f {
    let knee = vec3f(0.8);
    let over = max(c - knee, vec3f(0.0));
    return min(c, knee) + 0.2 * (1.0 - exp(-over / 0.2));
}

fn encode(c: vec3f) -> vec3f {
    let low = c * 12.92;
    let high = 1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3f(0.0031308));
}

@fragment
fn fragment(in: Vertex) -> @location(0) vec4f {
    let p = in.at / CASE;
    let rho = length(p);
    // One pixel across and down, in case radii.
    let across = dpdx(p);
    let down = dpdy(p);
    let pixel = max(length(across), length(down));

    var colour = vec3f(0.0);
    let beyond = beyond_case(p);
    if beyond < 1.5 * pixel {
        // The dial is smooth: once a pixel is enough.
        var ground = vec3f(0.0);
        if rho < opening() + 2.0 * pixel {
            ground = dial(p * min(1.0, (opening() - 1e-4) / max(rho, 1e-6)));
        }
        // Edges and the case's reflections are not: eight rays a pixel,
        // averaged in linear light.
        var grid = array<vec2f, 8>(
            vec2f(0.0625, -0.1875),
            vec2f(-0.0625, 0.1875),
            vec2f(0.3125, 0.0625),
            vec2f(-0.1875, -0.3125),
            vec2f(-0.3125, 0.3125),
            vec2f(-0.4375, -0.0625),
            vec2f(0.1875, 0.4375),
            vec2f(0.4375, -0.4375),
        );
        for (var i = 0; i < 8; i++) {
            colour += surface(p + grid[i].x * across + grid[i].y * down, ground);
        }
        colour /= 8.0;
    }
    colour = rolled(colour);
    if u.edge.a > 0.5 {
        colour = encode(colour);
    }
    // A little noise, so smooth shading doesn't band at eight bits.
    let grain = fract(52.9829189 * fract(dot(in.position.xy, vec2f(0.06711056, 0.00583715))));
    colour += (grain - 0.5) / 255.0;

    // The silhouette is a circle or an octagon: how much of the pixel it
    // covers is known from how far the pixel's centre is from its edge.
    let inside = 1.0 - smoothstep(-1.0, 1.0, beyond / pixel);
    // The watch's shadow on the window, cast down and to the right.
    let fall = beyond_case(p - vec2f(0.012, 0.030));
    let shade = 0.30 * pow(1.0 - smoothstep(-0.01, 0.045, fall), 2.0);
    let alpha = inside + shade * (1.0 - inside);
    return vec4f(colour * inside, alpha);
}
