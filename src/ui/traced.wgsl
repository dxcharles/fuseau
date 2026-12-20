// A watch's case and dial ground, ray-traced. See traced.rs.
//
// Lengths are in case radii: the case's edge is at 1. The dial lies in the
// plane z = 0, seen from straight above; x runs right and y down the
// screen. All colour is linear light until the last step.

// See Lighting::uniforms. The diffuser changes the light in front of the
// watch without changing the finish or the geometry of any surface.
struct Lighting {
    softness: f32,
    variance: f32,
    lamp_spread: f32,
    fill: f32,
}

struct Uniforms {
    // Case reflectance, roughness.
    metal: vec4f,
    // Dial centre, subsurface level.
    centre: vec4f,
    // Dial edge, 1 if the target wants sRGB-encoded values.
    edge: vec4f,
    // Shape (0 round, 1 octagon, 2 diver), radius of the dial opening,
    // Lighting (0 studio, 1 panorama, 2 Cyclorama), detail radius.
    form: vec4f,
    // Diver insert RGB and case radius relative to the tile.
    insert: vec4f,
    lighting: Lighting,
    bands: array<vec4f, 8>,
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
        let out = sqrt((f32(i) + 0.5) / f32(RAYS)) * u.lighting.lamp_spread;
        let to = normalize(LAMP + (side * cos(turn) + up * sin(turn)) * out);
        lit += sees(p, to);
    }
    lit /= f32(RAYS);
    // The wall hides part of the room from a point at its foot.
    let open = 1.0 - 0.35 * exp(-(edge - rho) / (WALL_HEIGHT * 2.0));
    return lit * (1.0 - u.lighting.fill) + u.lighting.fill * open;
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
    let s = u.lighting.softness;
    let walls = mix(0.27, 0.36, smoothstep(-0.5, 0.55, ray.z));
    let key = 0.86 * lamp(ray, normalize(vec3f(-0.33, -0.33, 0.885)), 0.50, 0.13 + 0.34 * s);
    let glint = (2.2 - 1.5 * s) * lamp(ray, LAMP, 0.14, 0.04 + 0.22 * s);
    let fill = 0.30 * lamp(ray, normalize(vec3f(0.55, 0.55, 0.63)), 0.30, 0.18);
    return walls + key + glint + fill;
}

// The room along `ray`, blurred by `blur` radians: the made-up studio, or
// the photographed one from its map.
fn room(ray: vec3f, blur: f32) -> vec3f {
    let fill = 0.40 * u.lighting.softness;
    if u.form.z < 0.5 {
        return vec3f(mix(studio(ray), 0.55, fill));
    }
    let across = atan2(ray.y, ray.x) / 6.2831853;
    let down = acos(clamp(ray.z, -1.0, 1.0)) / 3.1415927;
    // Cyclorama's strip light is almost directly behind the camera. Diffuse
    // it near the pole, leaving the side walls and their glints intact.
    let diffuser = select(0.0, smoothstep(0.74, 0.94, ray.z), u.form.z > 1.5);
    // Add the diffuser's variance to the surface blur. The same single
    // lookup works for the case, the crystal and the engraved dial.
    let base = max(blur, 0.095 * diffuser);
    let spread = sqrt(base * base + u.lighting.variance);
    // The levels' blurs roughly double, from 0.035.
    let level = clamp(log2(max(spread, 0.035) / 0.035), 0.0, 5.0);
    let light = textureSampleLevel(room_map, room_sampler, vec2f(across, down), level).rgb;
    // Roll off the lamp in linear light, with a little fill from the sweep.
    let peak = max(max(light.r, light.g), light.b);
    let lit = light / (1.0 + diffuser * 0.46 * peak) + vec3f(0.060 * diffuser);
    return mix(lit, vec3f(0.42), fill);
}

// The room as mirrored by a surface with this `normal`, seen from straight
// above. Reflection rays scatter about the mirror direction, by `rough`
// across the grain of the finish and `along` with it: a polished surface
// shows the lamps' edges, a blasted one their blur, a brushed one draws
// them out into streaks.
fn mirrored(normal: vec3f, rough: f32, along: f32, across:vec2f) -> vec3f {
    let ray = vec3f(0.0, 0.0, -1.0) + 2.0 * normal.z * normal;
    // What the rays' spacing leaves out, the map's blur fills in.
    let blur = 0.6 * min(rough, along);
    var seen = vec3f(0.0);
    const RAYS: i32 = 9;
    for (var i = 0; i < RAYS; i++) {
        let turn = f32(i) * GOLDEN;
        let out = sqrt((f32(i) + 0.5) / f32(RAYS));
        let plane = across * (cos(turn) * rough) + vec2f(-across.y, across.x) * (sin(turn) * along);
        let scatter = vec3f(out * plane, 0.0);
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
    circular: bool,
    cut: bool,
    gloss: f32,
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

// Each band holds its outer limit, two normal angles, and a surface code.
// See Design::uniforms in case.rs. Use the normalised band position to
// turn the light across the profile without changing the dial diameter.
fn bezel(p: vec2f, inner: f32, pixel: f32) -> Facet {
    let rho = length(p);
    let radial = p / rho;
    let tangent = vec2f(-radial.y, radial.x);
    let t = (rho - inner) / (1.0 - inner);
    var band = u.bands[0];
    var left = 0.0;
    var after_step = false;
    for (var i = 1; i < 8; i++) {
        if t <= band.x { break; }
        left = band.x;
        after_step = band.w < 0.0;
        band = u.bands[i];
    }
    let v = smoothstep(left, band.x, t);
    let tilt = mix(band.y, band.z, v);
    let finish = band.w;
    let roughness = clamp((u.metal.a - 0.08) / 0.82, 0.0, 1.0);
    let matte = roughness * roughness;
    var f: Facet;
    f.circular = true;
    f.normal = leaning(radial, tilt);
    f.rough = 0.045;
    f.along = 0.025;
    f.shade = 1.0;
    f.gloss = 0.0;
    if finish < 0.0 {
        // Gasket and the seam beneath a raised bezel.
        f.shade = 0.17;
    } else if finish < 0.5 {
        f.gloss = 0.74;
    } else if finish < 2.5 {
        // Fine circular tool marks. Fade out before the grooves alias.
        let brushed = finish > 1.5;
        f.rough = select(0.145, 0.36, brushed);
        f.along = f.rough * 0.39;
        let fine = 1.0 - smoothstep(1.4, 3.1, pixel * 960.0);
        let grain = 0.064 * sin(960.0 * rho + 0.5 * sin(57.0 * rho));
        f.shade = select(1.10, 0.87, brushed) + fine * grain;
    } else {
        // Shallow scallops cut into the side, separated by broad lands.
        // Blend the groove into the shoulder so it cannot flash across
        // the full width of the rim when the room has bright strip lights.
        let phase = finish * atan2(p.y, p.x);
        let visible = 1.0 - smoothstep(1.3, 3.1, pixel * finish / rho);
        let cut = visible * smoothstep(0.36 - 0.69 * v, 1.0, cos(phase));
        let slope = 0.43 * cut * sin(phase);
        f.normal = normalize(leaning(radial, tilt - cut * 0.12) + vec3f(tangent * slope, 0.0));
        f.rough = 0.26;
        f.along = 0.19;
        f.shade = 0.94 - 0.58 * cut;
        f.cut = true;
    }
    if after_step {
        f.shade *= mix(0.42, 1.0, smoothstep(0.0, 0.012, (t - left) * (1.0 - inner)));
    }
    f.rough = mix(f.rough, 0.72, matte);
    f.along = mix(f.along, 0.68, matte);
    return f;
}

fn facet(p: vec2f, pixel: f32) -> Facet {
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
        return bezel(p, opening(), pixel);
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
    let rim = u.form.w;
    if rho < opening() * 1.03 {
        f.normal = leaning(out, foot_tilt(rho, opening()));
    } else if rho < rim {
        let ring = (rho - opening() * 1.03) / (rim - opening() * 1.03);
        f.normal = leaning(out, mix(0.06, 0.18, ring));
        f.rough = 0.09;
        f.along = 0.09;
        f.ceramic = 1.0;
        f.shade = 0.58 + 0.42 * smoothstep(0.0, 0.065, min(ring, 1.0 - ring));
    } else {
        return bezel(p, rim, pixel);
    }
    return f;
}

// The case at `p`, a point between the dial and the case's edge.
fn body(p: vec2f, pixel: f32) -> vec3f {
    let f = facet(p, pixel);
    let across = select(vec2f(1.0, 0.0), normalize(p), f.circular);
    var seen = mirrored(f.normal, f.rough, f.along, across);
    if f.cut {
        // Light reflected between the two walls of a cut fills dark
        // recesses. Keep its peak lower than the polished retaining lip.
        let peak = max(max(seen.r, seen.g), seen.b);
        seen = vec3f(0.11) + seen / (1.0 + 0.48 * peak);
    }
    var colour: vec3f;
    if f.ceramic > 0.5 {
        // Keep the glaze below the engraved scale even in an HDR studio.
        // Compress the highlight by its peak channel to preserve its hue.
        let peak = max(max(seen.r, seen.g), seen.b);
        colour = u.insert.rgb * 0.9 + 0.034 * seen / (1.0 + 0.35 * peak);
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
    if f.circular {
        // Studio strip lights with a dark flag between them. Photographed
        // environments supply their own highlights. A polished blue or
        // black coating also reflects light at the clear outer surface.
        let ray = reflect(vec3f(0.0, 0.0, -1.0), f.normal);
        let gloss = clamp(1.0 - f.rough * 1.85, 0.0, 1.0);
        var reflection = seen * 0.085;
        if u.form.z < 0.5 {
            // Wider strips spread the same light over a larger angle.
            let s = u.lighting.softness;
            let w = 0.045 + f.rough * 0.54 + 0.24 * s;
            let strength = 1.0 / (1.0 + 1.2 * s);
            let h = dot(ray.xy, vec2f(-0.86, 0.51));
            let band = strength * (1.0 - smoothstep(0.07, 0.07 + w, abs(h - 0.40)));
            let fill = strength * (1.0 - smoothstep(0.12, 0.12 + w, abs(h + 0.68)));
            let flag = smoothstep(0.01, 0.12 + w, abs(h + 0.13));
            let gain = 0.63 + 1.6 * band + 0.83 * fill;
            colour *= mix(1.0, gain * (0.38 + 0.62 * flag), gloss * (1.0 - 0.68 * s));
            reflection = vec3f(0.9, 0.96, 1.0) * (0.042 + 0.25 * band + 0.185 * fill);
        }
        colour += gloss * (0.08 + f.gloss) * reflection;
    }
    colour *= f.shade;
    // A fine dark edge keeps the silhouette crisp on any window.
    colour *= mix(1.0, 0.82, smoothstep(-0.012, 0.0, beyond_case(p)));
    return colour;
}

// The case or the dial at `p`, with the dial's colour already found.
fn surface(p: vec2f, ground: vec3f, pixel: f32) -> vec3f {
    let rho = length(p);
    if rho < opening() {
        return ground;
    }
    // Past the silhouette, a point just inside it.
    return body(p * (1.0 - max(beyond_case(p), 0.0) / max(rho, 1e-6)) * 0.9995, pixel);
}

// A pair of crossing rose-engine cuts. Their slopes perturb the
// surface normal. Fade each cut as its pitch approaches two pixels.
fn engraved(q: vec2f, px: f32, base: vec3f) -> vec3f {
    let r = max(length(q), 0.0001);
    let radial = q / r;
    let tangent = vec2f(-radial.y, radial.x);
    let turn = atan2(q.y, q.x);
    let boundary = u.form.w;
    var slope: vec2f;
    var value: f32;
    if r < boundary {
        // Choose a whole number of cuts for each scale to keep the
        // pattern continuous at the seam, even on the compact watch.
        let cuts = clamp(round(0.55 / px), 48.0, 88.0);
        let phase = cuts * turn;
        let wave = 50.26548 * r / boundary;
        let depth = 1.0 - smoothstep(1.5, 3.15, px * (cuts / r + 65.0));
        let a = sin(phase + 2.05 * sin(wave));
        let b = sin(phase - 2.05 * sin(wave));
        slope = depth * (0.21 * (a + 0.56*b) * tangent
              + 0.16 * cos(wave) * (a - 0.56*b) * radial);
        // A sharp shadow in the trough and a polished arris beside it.
        let groove = cos(phase + 2.05 * sin(wave));
        let notch = max(groove, 0.0);
        value = 0.89 + depth * (0.060 * (a + b) - 0.145 * notch * notch * notch);
    } else {
        let grain = (1.0 - smoothstep(1.6, 3.2, 440.0 * px)) * sin(r * 440.0);
        slope = radial * (0.085 + 0.055 * grain);
        value = 0.97 + 0.025 * grain;
    }
    let normal = normalize(vec3f(slope, 1.0));
    let reflection = room(reflect(vec3f(0.0,0.0,-1.0),normal), 0.13);
    let sheen = reflection / (0.65 + reflection);
    return base * (value + 0.22 * (normal.z - 1.0) + 0.30 * (sheen - 0.47))
        + (0.001 + 0.021 * length(slope)) * sheen;
}

// A separate, premultiplied layer above the hands. The sapphire is
// almost flat in the middle, with a much faster roll at the perimeter.
@fragment
fn sapphire(in: Vertex) -> @location(0) vec4f {
    let q = in.at / (u.insert.a * opening());
    let r = length(q);
    let px = length(dpdx(q));
    if r >= 1.0 { return vec4f(0.0); }
    let edge = smoothstep(0.87, 1.0, r);
    let n = normalize(vec3f(q * (0.23 + 0.32 * edge), 1.0));
    let ray = reflect(vec3f(0.0, 0.0, -1.0), n);
    let seen = room(ray, 0.055);
    let energy = dot(seen, vec3f(0.2126,0.7152,0.0722));
    let highlight = max(energy - 0.42, 0.0);
    let intensity = highlight / (0.85 + highlight);
    let lip = smoothstep(0.978, 0.997, r);
    let alpha = (0.012 * edge + 0.055 * lip + intensity * (0.043 + 0.095 * edge))
        * smoothstep(0.0, px, 1.0 - r);
    let coating = mix(vec3f(0.84,0.90,1.0),vec3f(0.46,0.51,1.0), edge);
    var colour = coating * clamp(seen / max(energy, 0.2), vec3f(0.45), vec3f(1.2));
    if u.edge.a > 0.5 { colour = encode(colour); }
    return vec4f(colour * alpha, alpha);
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
    let p = in.at / u.insert.a;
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
            if u.form.x < 0.5 && u.form.w > 0.0 {
                ground = engraved(p / opening(), pixel / opening(), ground);
            }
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
            colour += surface(p + grid[i].x * across + grid[i].y * down, ground, pixel);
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
