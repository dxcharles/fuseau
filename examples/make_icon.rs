//! Renders the application icon into `assets/icon/`:
//!
//! * `fuseau.ico`        — Windows executable icon (PNG entries, 16–256 px)
//! * `fuseau-<n>.png`    — 32…1024 px, for packaging (.app/.icns, .desktop)
//! * `fuseau-64.rgba`    — raw RGBA embedded as the window icon
//!
//! Run with `cargo run --example make_icon` after changing the design.
//!
//! The design: a rose-gold watch with a white enamel dial on a dark warm
//! tile, the dial ruled with faint meridians (a world clock), blued hands
//! at 10:09. Each size is drawn from vectors at its own resolution; small
//! sizes drop the fine detail and thicken what is left.

use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point,
    RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
};

const ICO_SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const PNG_SIZES: [u32; 6] = [32, 64, 128, 256, 512, 1024];
const WINDOW_ICON: u32 = 64;

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a * 255.0).round() as u8)
}

fn paint(shader: Shader<'static>) -> Paint<'static> {
    Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    }
}

fn solid(c: Color) -> Paint<'static> {
    paint(Shader::SolidColor(c))
}

fn circle(cx: f32, cy: f32, r: f32) -> tiny_skia::Path {
    PathBuilder::from_circle(cx, cy, r).unwrap()
}

fn linear(a: (f32, f32), b: (f32, f32), stops: &[(f32, Color)]) -> Shader<'static> {
    LinearGradient::new(
        Point::from_xy(a.0, a.1),
        Point::from_xy(b.0, b.1),
        stops
            .iter()
            .map(|&(t, c)| GradientStop::new(t, c))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap()
}

/// Point at `r` from (cx, cy), `a` radians clockwise from 12.
fn polar(cx: f32, cy: f32, r: f32, a: f32) -> (f32, f32) {
    (cx + r * a.sin(), cy - r * a.cos())
}

fn render(size: u32) -> Pixmap {
    let mut pm = Pixmap::new(size, size).unwrap();
    let s = size as f32;
    let detail = size >= 48;
    let id = Transform::identity();

    // Tile: rounded square with a soft top light.
    let inset = s * 0.03;
    let tile = {
        let (x, y, w) = (inset, inset, s - 2.0 * inset);
        let k = w * 0.225;
        let mut pb = PathBuilder::new();
        pb.move_to(x + k, y);
        pb.line_to(x + w - k, y);
        pb.quad_to(x + w, y, x + w, y + k);
        pb.line_to(x + w, y + w - k);
        pb.quad_to(x + w, y + w, x + w - k, y + w);
        pb.line_to(x + k, y + w);
        pb.quad_to(x, y + w, x, y + w - k);
        pb.line_to(x, y + k);
        pb.quad_to(x, y, x + k, y);
        pb.close();
        pb.finish().unwrap()
    };
    pm.fill_path(
        &tile,
        &paint(linear(
            (0.0, 0.0),
            (0.0, s),
            &[(0.0, rgb(0x3A, 0x30, 0x29)), (1.0, rgb(0x15, 0x11, 0x0F))],
        )),
        FillRule::Winding,
        id,
        None,
    );

    let (cx, cy) = (s / 2.0, s / 2.0);
    let case = s * 0.40;
    let dial = case * 0.84;

    // Drop shadow.
    for i in 0..6 {
        let t = i as f32 / 6.0;
        pm.fill_path(
            &circle(cx + s * 0.006, cy + s * 0.016, case * (1.0 + 0.05 * t)),
            &solid(rgba(0, 0, 0, 0.10 * (1.0 - t))),
            FillRule::Winding,
            id,
            None,
        );
    }

    // Rose-gold case: outer ring lit from the top left, inner bezel reversed.
    let gold = |flip: bool| {
        let (a, b) = if flip {
            ((cx + case, cy + case), (cx - case, cy - case))
        } else {
            ((cx - case, cy - case), (cx + case, cy + case))
        };
        paint(linear(
            a,
            b,
            &[
                (0.0, rgb(0xF8, 0xD9, 0xC0)),
                (0.5, rgb(0xD6, 0x9D, 0x7A)),
                (1.0, rgb(0x7E, 0x4E, 0x38)),
            ],
        ))
    };
    pm.fill_path(
        &circle(cx, cy, case),
        &gold(false),
        FillRule::Winding,
        id,
        None,
    );
    pm.fill_path(
        &circle(cx, cy, case * 0.93),
        &gold(true),
        FillRule::Winding,
        id,
        None,
    );

    // Enamel dial.
    let enamel = RadialGradient::new(
        Point::from_xy(cx - dial * 0.2, cy - dial * 0.25),
        Point::from_xy(cx, cy),
        dial * 1.1,
        vec![
            GradientStop::new(0.0, rgb(0xFE, 0xFD, 0xF8)),
            GradientStop::new(0.7, rgb(0xF4, 0xF0, 0xE5)),
            GradientStop::new(1.0, rgb(0xDF, 0xD8, 0xC8)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    pm.fill_path(
        &circle(cx, cy, dial),
        &paint(enamel),
        FillRule::Winding,
        id,
        None,
    );

    let ink = rgb(0x1E, 0x1D, 0x24);
    let blued = rgb(0x1B, 0x26, 0x6E);

    // A globe on the dial: meridians and parallels.
    if detail {
        let globe = dial * 0.80;
        let line = Stroke {
            width: (s * 0.004).max(0.6),
            ..Stroke::default()
        };
        let tint = solid(rgba(0x4A, 0x62, 0xC8, 0.20));
        pm.stroke_path(&circle(cx, cy, globe), &tint, &line, id, None);
        for k in 1..4 {
            let w = globe * k as f32 / 4.0;
            if let Some(r) = Rect::from_xywh(cx - w, cy - globe, 2.0 * w, 2.0 * globe) {
                let e = PathBuilder::from_oval(r).unwrap();
                pm.stroke_path(&e, &tint, &line, id, None);
            }
        }
        for k in [-2.0f32, -1.0, 0.0, 1.0, 2.0] {
            let y = globe * k / 3.0;
            let half = (globe * globe - y * y).sqrt();
            let mut pb = PathBuilder::new();
            pb.move_to(cx - half, cy + y);
            pb.line_to(cx + half, cy + y);
            pm.stroke_path(&pb.finish().unwrap(), &tint, &line, id, None);
        }
    }

    // Hour markers: diamonds at the quarters, dots elsewhere.
    for h in 0..12 {
        let a = h as f32 / 12.0 * TAU;
        let rad = dial * 0.86;
        if h % 3 == 0 {
            let (len, w) = (dial * 0.16, dial * if detail { 0.07 } else { 0.10 });
            let o = polar(cx, cy, rad + len / 2.0, a);
            let i = polar(cx, cy, rad - len / 2.0, a);
            let m = polar(cx, cy, rad, a);
            let (px, py) = (a.cos() * w / 2.0, a.sin() * w / 2.0);
            let mut pb = PathBuilder::new();
            pb.move_to(o.0, o.1);
            pb.line_to(m.0 + px, m.1 + py);
            pb.line_to(i.0, i.1);
            pb.line_to(m.0 - px, m.1 - py);
            pb.close();
            pm.fill_path(
                &pb.finish().unwrap(),
                &solid(ink),
                FillRule::Winding,
                id,
                None,
            );
        } else if detail || size >= 32 {
            let p = polar(cx, cy, rad, a);
            pm.fill_path(
                &circle(p.0, p.1, dial * 0.028),
                &solid(ink),
                FillRule::Winding,
                id,
                None,
            );
        }
    }

    // Blued pomme hands at 10:09, with shadows.
    let hand = |length: f32, base: f32, ring_at: f32, ring_r: f32| {
        let mut pb = PathBuilder::new();
        let tip_w = base * 0.45;
        pb.move_to(-base / 2.0, dial * 0.08);
        pb.line_to(base / 2.0, dial * 0.08);
        pb.line_to(tip_w / 2.0, -length);
        pb.line_to(-tip_w / 2.0, -length);
        pb.close();
        pb.push_circle(0.0, 0.0, base * 1.1);
        let body = pb.finish().unwrap();
        let ring = circle(0.0, -ring_at, ring_r);
        (body, ring)
    };
    let thick = if detail { 1.0 } else { 1.7 };
    let hands = [
        (
            (10.0 + 9.0 / 60.0) / 12.0 * TAU,
            hand(dial * 0.55, dial * 0.07 * thick, dial * 0.38, dial * 0.07),
        ),
        (
            9.0 / 60.0 * TAU,
            hand(dial * 0.84, dial * 0.055 * thick, dial * 0.62, dial * 0.055),
        ),
    ];
    for (shadow, color) in [(true, rgba(0, 0, 0, 0.22)), (false, blued)] {
        for (angle, (body, ring)) in &hands {
            let off = if shadow { s * 0.012 } else { 0.0 };
            let t =
                Transform::from_rotate(angle.to_degrees()).post_translate(cx + off * 0.6, cy + off);
            pm.fill_path(body, &solid(color), FillRule::Winding, t, None);
            if detail {
                let ring_stroke = Stroke {
                    width: dial * 0.022,
                    ..Stroke::default()
                };
                pm.stroke_path(ring, &solid(color), &ring_stroke, t, None);
            }
        }
    }

    // Cap with a glint.
    pm.fill_path(
        &circle(cx, cy, dial * 0.06),
        &solid(blued),
        FillRule::Winding,
        id,
        None,
    );
    if detail {
        pm.fill_path(
            &circle(cx - dial * 0.018, cy - dial * 0.02, dial * 0.02),
            &solid(rgba(255, 255, 255, 0.8)),
            FillRule::Winding,
            id,
            None,
        );
    }

    // Crystal reflection.
    pm.fill_path(
        &circle(cx, cy, dial),
        &paint(linear(
            (cx - dial, cy - dial),
            (cx + dial * 0.2, cy + dial * 0.2),
            &[
                (0.0, rgba(255, 255, 255, 0.16)),
                (0.45, rgba(255, 255, 255, 0.0)),
            ],
        )),
        FillRule::Winding,
        id,
        None,
    );
    pm
}

/// An .ico whose entries are PNG images (supported since Windows Vista).
fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, png) in images {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in images {
        out.extend_from_slice(png);
    }
    out
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icon");
    fs::create_dir_all(&dir).unwrap();

    let entries: Vec<(u32, Vec<u8>)> = ICO_SIZES
        .iter()
        .map(|&n| (n, render(n).encode_png().unwrap()))
        .collect();
    fs::write(dir.join("fuseau.ico"), ico(&entries)).unwrap();

    for n in PNG_SIZES {
        render(n)
            .save_png(dir.join(format!("fuseau-{n}.png")))
            .unwrap();
    }

    let window = render(WINDOW_ICON);
    let rgba: Vec<u8> = window
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    fs::write(dir.join(format!("fuseau-{WINDOW_ICON}.rgba")), rgba).unwrap();

    println!("icons written to {}", dir.display());
}
