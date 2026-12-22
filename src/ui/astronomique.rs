//! Astronomique. Civil time on the hands, a single revolution per
//! local day on the outer scale. Noon is at the top of the sky.

use iced::widget::canvas::{Frame, Path, Stroke, path::Arc};
use iced::{Color, Point, Vector};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
use crate::complications::{SYNODIC_MONTH, moon_illumination};
use crate::solar::equation_minutes;

const SKY: Color = rgb(0x12, 0x28, 0x52);
const EDGE: Color = rgb(0x03, 0x09, 0x20);
const IVORY: Color = rgb(0xF2, 0xE6, 0xC8);
const CHAMPAGNE: Color = rgb(0xF4, 0xCC, 0x80);
const TRACK: f32 = 0.813;

pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(SKY);
    Ground {
        case: ctx.case_metal(Metal::tinted([0x19, 0x2E, 0x52])),
        edge: tint.of(EDGE),
        centre: tint.of(SKY),
        shape: Shape::Round,
    }
}

/// Clockwise from noon, in the same convention as Geom::polar.
fn orbit(minutes: f32) -> f32 {
    (minutes - 720.0) * TAU / 1440.0
}

fn line(frame: &mut Frame, a: Point, b: Point, width: f32, color: Color) {
    frame.stroke(
        &Path::line(a, b),
        Stroke::default().with_width(width).with_color(color),
    );
}

fn rim(frame: &mut Frame, c: Point, rad: f32, width: f32, metal: Metal) {
    frame.stroke(
        &Path::circle(c, rad),
        Stroke {
            width,
            style: metal_bands(c, rad, metal, false).style,
            ..Stroke::default()
        },
    );
}

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let ink = ctx.print(IVORY);
    if !ctx.traced {
        let base = ground(ctx);
        ctx.design.draw_case(frame, &g, base.case);
        radial_disc(frame, g.c, r, base.edge, base.centre);
        inner_shadow(frame, g.c, r, 0.009 * r, 0.24);
        subsurface(frame, g.c, r, base.centre, ctx.subsurface);
    }
    let markers = ctx.furniture_metal(ROSE_GOLD);
    star_field(frame, &g, ink);
    solar_ring(frame, &g, ctx, ink);
    // A separate minute track keeps the inner 12-hour dial usable
    // without ever reading the outer 24-hour numerals as minutes.
    for i in 0..60 {
        let a = TAU * i as f32 / 60.0;
        if i % 5 == 0 {
            let major = i % 15 == 0;
            let len = if major { 0.115 } else { 0.078 };
            applied_baton(
                frame,
                g.c,
                r * (0.741 - len / 2.0),
                a,
                r * len,
                r * 0.024,
                markers,
            );
            if major {
                frame.fill(&diamond(g.c, r * 0.595, a, r * 0.035, r * 0.025), ink);
            }
        } else {
            line(
                frame,
                g.polar(r * 0.736, a),
                g.polar(r * 0.757, a),
                r * 0.005,
                rgba(ink, 0.79),
            );
        }
    }
    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.186),
        r * 0.121,
        fonts::DIAL_ITALIC,
        ink,
    );
    moon(
        frame,
        g.at(0.0, -0.419),
        r * 0.138,
        ctx.moon_age,
        ctx.southern,
        ink,
    );
    equation_scale(frame, &g);
}

/// Copper and silver inclusions in aventurine. Reserve clear areas
/// around the inscriptions and keep every fleck fixed between frames.
fn star_field(frame: &mut Frame, g: &Geom, ink: Color) {
    let mut seed = 0x68A4_D3EB_u32;
    let mut rand = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for i in 0..690 {
        let rho = 0.755 * rand().sqrt();
        let a = TAU * rand();
        let (x, y) = (rho * a.sin(), -rho * a.cos());
        let rad = g.dial * (0.0013 + 0.0035 * rand().powi(4));
        let alpha = 0.18 + rand() * 0.57;
        if x.abs() < 0.21 && (-0.28..-0.10).contains(&y) {
            continue;
        }
        let p = g.at(x, y);
        let color = rgba(if i % 4 == 0 { CHAMPAGNE } else { ink }, alpha);
        frame.fill(&Path::circle(p, rad), color);
        if i % 37 == 0 {
            frame.fill(&star(p, rad * 4.0, 0.0), color);
        }
    }
}

fn solar_ring(frame: &mut Frame, g: &Geom, ctx: &Context, ink: Color) {
    let r = g.dial;
    let radius = r * TRACK;
    let rail = Path::circle(g.c, radius);
    frame.stroke(
        &rail,
        Stroke::default()
            .with_color(rgb(0x09, 0x13, 0x30))
            .with_width(r * 0.077),
    );
    frame.stroke(
        &rail,
        Stroke::default()
            .with_color(rgb(0x24, 0x3D, 0x70))
            .with_width(r * 0.056),
    );
    if let Some(day) = ctx.daylight {
        for span in &day.spans {
            // The path API starts at three o'clock. Midnight may split
            // the daylight into two sections on the same civil date.
            let arc = Path::new(|b| {
                b.arc(Arc {
                    center: g.c,
                    radius,
                    start_angle: (orbit(span.start) - FRAC_PI_2).into(),
                    end_angle: (orbit(span.end) - FRAC_PI_2).into(),
                })
            });
            frame.stroke(
                &arc,
                Stroke {
                    style: metal_fill(
                        g.c,
                        radius,
                        [rgb(0xFF, 0xEF, 0xB9), CHAMPAGNE, rgb(0xC7, 0x86, 0x43)],
                        false,
                    )
                    .style,
                    width: r * 0.061,
                    ..Stroke::default()
                },
            );
            frame.stroke(
                &arc,
                Stroke::default()
                    .with_color(rgba(Color::WHITE, 0.25))
                    .with_width(r * 0.008),
            );
        }
    }
    for scale in [0.776, 0.85, 0.986] {
        rim(frame, g.c, r * scale, r * 0.007, YELLOW_GOLD);
    }
    for i in 0..96 {
        let a = orbit(i as f32 * 15.0);
        let major = i % 4 == 0;
        let len = if major { 0.028 } else { 0.014 };
        line(
            frame,
            g.polar(r * 0.86, a),
            g.polar(r * (0.86 + len), a),
            r * if major { 0.006 } else { 0.0035 },
            rgba(ink, if major { 0.94 } else { 0.65 }),
        );
        if i % 8 == 0 {
            let hour = i / 4;
            label(
                frame,
                &format!("{hour:02}"),
                g.polar(r * 0.934, a),
                r * 0.083,
                fonts::DIAL_ROMAN,
                ink,
            );
        }
    }

    // Point to the two moving boundaries. Do not invent an event at midnight
    // on days with only a sunrise, only a sunset or neither.
    if let Some(day) = ctx.daylight {
        for event in [day.sunrise, day.sunset].into_iter().flatten() {
            let a = orbit(event as f32);
            let point = |d, offset| g.polar(r * d, a + offset);
            let tip = point(0.859, 0.0);
            let mid = point(0.784, 0.0);
            let left = point(0.784, -0.032);
            let right = point(0.784, 0.032);
            let edge = Path::new(|b| {
                b.move_to(left);
                b.line_to(tip);
                b.line_to(right);
                b.close()
            });
            frame.fill(&edge, ROSE_GOLD.mid);
            frame.fill(
                &Path::new(|b| {
                    b.move_to(left);
                    b.line_to(tip);
                    b.line_to(mid);
                    b.close()
                }),
                IVORY,
            );
            frame.stroke(
                &edge,
                Stroke::default().with_width(0.006 * r).with_color(EDGE),
            );
        }
    }
}

/// Fixed scale centred on mean solar time. Keep the needle independent of
/// the local date and the cached dial (including on zone-only watches).
fn equation_angle(minutes: f32) -> f32 {
    (minutes * 7.5).to_radians()
}

fn equation_scale(frame: &mut Frame, g: &Geom) {
    let (c, s) = equation_dial(g);
    sunk_subdial(
        frame,
        c,
        s,
        g.dial,
        rgb(0x0A, 0x1B, 0x3A),
        rgba(CHAMPAGNE, 0.7),
    );
    rim(frame, c, s, g.dial * 0.008, ROSE_GOLD);
    let at = |p: f32, m: f32| polar(c, p * s, equation_angle(m));
    let compact = s < 38.0;
    for m in -15_i32..=17 {
        let col = if m < 0 {
            rgb(0xBB, 0xDC, 0xFF)
        } else if m == 0 {
            IVORY
        } else {
            CHAMPAGNE
        };
        let major = m % 5 == 0;
        let n = m as f32;
        if m < 17 {
            line(
                frame,
                at(0.65, n),
                at(0.65, n + 1.0),
                s * 0.012,
                rgba(col, 0.83),
            );
        }
        line(
            frame,
            at(if major { 0.51 } else { 0.58 }, n),
            at(0.65, n),
            s * if major { 0.028 } else { 0.015 },
            col,
        );
        if major && (!compact || m == 0 || m.abs() == 15) {
            let val = match m {
                0 => "0".into(),
                1.. => format!("+{m}"),
                _ => format!("−{}", -m),
            };
            label(
                frame,
                &val,
                at(0.812, n),
                s * if compact { 0.222 } else { 0.187 },
                fonts::DIAL_ROMAN,
                col,
            );
        }
    }
    if compact {
        label(
            frame,
            "MIN",
            Point::new(c.x, c.y + s * 0.55),
            s * 0.207,
            fonts::DIAL_ROMAN,
            IVORY,
        );
    } else {
        label(
            frame,
            "ÉQ. DU TEMPS",
            Point::new(c.x, c.y + s * 0.486),
            s * 0.158,
            fonts::DIAL_ROMAN,
            IVORY,
        );
        label(
            frame,
            "MIN",
            Point::new(c.x, c.y + s * 0.703),
            s * 0.148,
            fonts::DIAL_ROMAN,
            CHAMPAGNE,
        );
    }
}

fn equation_dial(g: &Geom) -> (Point, f32) {
    (g.at(0.0, 0.345), g.dial * 0.218)
}

fn equation_hand(frame: &mut Frame, g: &Geom, ctx: &Context) {
    let (c, s) = equation_dial(g);
    let angle = equation_angle(equation_minutes(ctx.now).clamp(-15.0, 17.0));
    let needle = Leaf {
        length: s * 0.665,
        width: s * 0.09 * ctx.broad(),
        tail: s * 0.21,
    };
    metal_hand(
        frame,
        ctx.subsurface,
        c,
        s,
        0.021,
        angle,
        YELLOW_GOLD,
        |f, col, lit| needle.draw(f, col, lit),
    );
    draw_metal_cap(frame, c, s * 0.086, YELLOW_GOLD);
}

/// A spherical terminator projected onto the silver disc. The outer
/// limb is a semicircle, the other edge a signed semi-ellipse.
fn moon(frame: &mut Frame, c: Point, s: f32, age: f64, southern: bool, ink: Color) {
    radial_disc(frame, c, s, rgb(0x03, 0x08, 0x19), rgb(0x21, 0x30, 0x4E));
    rim(frame, c, s, s * 0.05, PLATINUM);
    let phase = (age / SYNODIC_MONTH).rem_euclid(1.0);
    let sign = if (phase < 0.5) ^ southern { 1.0 } else { -1.0 };
    let shadow_edge = 1.0 - 2.0 * moon_illumination(age) as f32;
    let m = s * 0.735;
    // Cut the relief once, then lay the shadow across it. This way a
    // crater cannot appear all at once as the terminator passes it.
    radial_disc(frame, c, m, rgb(0x94, 0xA4, 0xBA), rgb(0xF3, 0xF5, 0xFB));
    let orientation = if southern { -1.0 } else { 1.0 };
    for (x, y, size) in [
        (-0.46, -0.14, 0.23),
        (-0.27, -0.34, 0.185),
        (-0.58, 0.085, 0.14),
        (0.16, -0.28, 0.17),
        (0.35, -0.045, 0.18),
        (0.54, 0.12, 0.085),
        (0.65, -0.32, 0.095),
        (0.21, 0.29, 0.065),
        (-0.31, 0.23, 0.11),
        (-0.14, 0.60, 0.07),
        (0.40, 0.47, 0.045),
        (-0.65, -0.46, 0.045),
    ] {
        let at = c + Vector::new(x * m * orientation, y * m * orientation);
        frame.fill(
            &Path::circle(at, size * m),
            metal_fill(
                at,
                size * m,
                [
                    rgba(EDGE, 0.24),
                    rgba(EDGE, 0.13),
                    rgba(PLATINUM.light, 0.42),
                ],
                false,
            ),
        );
    }
    let shade = Path::new(|b| {
        b.move_to(Point::new(c.x, c.y - m));
        for k in 1..=48 {
            let a = PI * k as f32 / 48.0;
            b.line_to(c + Vector::new(-sign * m * a.sin(), -m * a.cos()));
        }
        for k in (1..48).rev() {
            let a = PI * k as f32 / 48.0;
            b.line_to(c + Vector::new(sign * m * shadow_edge * a.sin(), -m * a.cos()));
        }
        b.close();
    });
    frame.fill(&shade, rgba(rgb(0x07, 0x10, 0x25), 0.94));
    frame.stroke(
        &Path::circle(c, m),
        Stroke::default()
            .with_color(rgba(PLATINUM.light, 0.38))
            .with_width(s * 0.018),
    );
    for i in 0..30 {
        let a = TAU * i as f32 / 30.0;
        line(
            frame,
            polar(c, s * 0.845, a),
            polar(c, s * 0.926, a),
            s * 0.021,
            rgba(ink, 0.72),
        );
    }
    applied_dot(
        frame,
        polar(c, s * 0.897, phase as f32 * TAU),
        s * 0.079,
        YELLOW_GOLD,
    );
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial, whose hand rests in the track.
pub const HANDS: Hands = Hands {
    hour: 0.49,
    minute: 0.748,
    track: 0.736,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let rd = ctx.reading;
    let time = rd.hour as f32 * 60.0 + rd.minute as f32 + rd.seconds as f32 / 60.0;
    let sun = g.polar(r * TRACK, orbit(time));
    if ctx.daylight.is_some() {
        frame.fill(&Path::circle(sun, r * 0.057), rgba(EDGE, 0.89));
        for i in 0..12 {
            let a = TAU * i as f32 / 12.0;
            line(
                frame,
                polar(sun, r * 0.033, a),
                polar(sun, r * if i % 2 == 0 { 0.054 } else { 0.046 }, a),
                r * 0.005,
                CHAMPAGNE,
            );
        }
        radial_disc(
            frame,
            sun,
            r * 0.031,
            rgb(0xCA, 0x7E, 0x21),
            rgb(0xFF, 0xE8, 0x90),
        );
        frame.fill(
            &Path::circle(sun + Vector::new(-0.009 * r, -0.009 * r), r * 0.011),
            rgba(Color::WHITE, 0.61),
        );
    } else {
        frame.fill(
            &diamond(g.c, r * TRACK, orbit(time), r * 0.063, r * 0.046),
            IVORY,
        );
    }

    equation_hand(frame, &g, ctx);
    let hands = ctx.hand_metal(ROSE_GOLD);
    let a = &ctx.angles;
    for (angle, length, width, height) in [
        (a.hour, HANDS.hour, 0.064, 0.011),
        (a.minute, HANDS.minute, 0.043, 0.017),
    ] {
        let hand = Leaf {
            length: r * length,
            width: r * width * ctx.broad(),
            tail: r * 0.065,
        };
        metal_hand(
            frame,
            ctx.subsurface,
            g.c,
            r,
            height,
            angle as f32,
            hands,
            |f, c, lit| hand.draw(f, c, lit),
        );
    }
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.023,
        a.second as f32,
        ctx.needle_color(hands.light, hands),
        |f, c, _| draw_seconds_hand(f, r * 0.805, c, ctx.fine()),
    );
    draw_metal_cap(frame, g.c, r * 0.033, hands);
    if !ctx.traced {
        draw_sapphire(frame, &g);
    }
}
