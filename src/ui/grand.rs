//! "Grande Complication" — white-gold case, silver guilloché dial,
//! Roman chapter ring and four complications:
//!
//! * 12 — moon phase; the sky turns pale by day and deep blue by night,
//!   doubling as the AM/PM indication a world clock needs. Mirrored for
//!   southern-hemisphere cities, where the moon waxes from the left.
//! * 9  — perpetual calendar: day of the week, month in a window.
//! * 3  — perpetual calendar: date, leap-year cycle in a window.
//! * 6  — flying one-minute tourbillon, which also shows the seconds.

use std::f32::consts::{PI, TAU};

use iced::widget::canvas::{Fill, Frame, Path, Stroke, gradient, path::Arc};
use iced::{Color, Point, Size};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
use crate::complications::{MONTHS, Tourbillon, WEEKDAYS, moon_disc_angle};

// Dial furniture, in dial radii from the centre.
const SUB_X: f32 = 0.44;
const SUB_R: f32 = 0.23;
const MOON_Y: f32 = -0.43;
const MOON_R: f32 = 0.24;
const TOURB_Y: f32 = 0.43;
const TOURB_R: f32 = 0.23;
const GUILLOCHE_R: f32 = 0.72;

const SILVER_EDGE: Color = rgb(0xD5, 0xD6, 0xD2);
const SILVER_MID: Color = rgb(0xF2, 0xF2, 0xEE);
const SILVER_FLAT: Color = rgb(0xEC, 0xEC, 0xE8);
const SUB_SILVER: Color = rgb(0xE2, 0xE3, 0xDF);
const STEEL: Color = rgb(0xC9, 0xCD, 0xD3);
const STEEL_DARK: Color = rgb(0x6B, 0x70, 0x78);
const GOLD: Color = rgb(0xDB, 0xB4, 0x5C);
const GOLD_DARK: Color = rgb(0x9A, 0x74, 0x2A);
const RUBY: Color = rgb(0xB3, 0x12, 0x35);

/// Weekday hand positions: 270° of arc, leaving the bottom for a window.
fn weekday_angle(weekday: u8) -> f32 {
    (-135.0 + 45.0 * weekday as f32).to_radians()
}

/// Date hand positions 1..=31 over the same 270° arc.
fn date_angle(day: u8) -> f32 {
    (-135.0 + 9.0 * (day as f32 - 1.0)).to_radians()
}

// =================================================================== dial

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let (blued, glint) = (ctx.hand_color(BLUED), ctx.hand_glint());
    let ink = ctx.print(INK);
    let g = Geom::new(frame.size()).tinted(ctx.dial_tint(SILVER_MID));
    let r = g.dial;

    let case = ctx.case_metal(WHITE_GOLD);
    if !ctx.traced {
        draw_case(frame, &g, case);

        // Chapter ring, then the engine-turned centre.
        radial_disc(frame, g.c, r, g.tint.of(SILVER_EDGE), g.tint.of(SILVER_MID));
    }
    sunburst(frame, g.c, r, &g.tint);
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.008, 0.12);
        subsurface(frame, g.c, r, g.tint.of(SILVER_MID), ctx.subsurface);
    }
    draw_guilloche(frame, &g);
    draw_railway_track(frame, &g, ink);
    draw_roman_numerals(frame, &g, ink);

    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.12),
        r * 0.10,
        fonts::DIAL_ITALIC,
        ink,
    );
    label(
        frame,
        "TOURBILLON",
        g.at(0.0, 0.12),
        r * 0.032,
        fonts::DIAL_ROMAN,
        rgba(ink, 0.8),
    );

    let cal = &ctx.calendar;
    let day_sub = g.at(-SUB_X, 0.0);
    let date_sub = g.at(SUB_X, 0.0);
    draw_subdial_base(frame, day_sub, r * SUB_R, r, g.tint);
    draw_subdial_base(frame, date_sub, r * SUB_R, r, g.tint);
    draw_weekday_scale(frame, day_sub, r * SUB_R, ink);
    draw_date_scale(frame, date_sub, r * SUB_R, ink);
    sub_window(frame, day_sub, r * SUB_R, MONTHS[cal.month as usize - 1]);
    let leap = match cal.leap_cycle {
        0 => "BISS.".to_string(),
        n => n.to_string(),
    };
    sub_window(frame, date_sub, r * SUB_R, &leap);

    draw_moon_phase(frame, &g, ctx);
    draw_tourbillon_aperture(frame, &g, case);

    // Calendar hands only move at midnight, so they live in the cached
    // layer (beneath the main hands either way).
    let s = r * SUB_R;
    let hand = Pomme::sub(s);
    with_shadow(
        frame,
        ctx.subsurface,
        day_sub,
        r,
        0.006,
        weekday_angle(cal.weekday),
        blued,
        |f, c, lit| hand.draw(f, c, lit.then_some(glint)),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        date_sub,
        r,
        0.006,
        date_angle(cal.day),
        blued,
        |f, c, lit| hand.draw(f, c, lit.then_some(glint)),
    );
    ctx.hand_cap(frame, day_sub, s * 0.10);
    ctx.hand_cap(frame, date_sub, s * 0.10);
}

/// Engine-turned centre: a radiating wave pattern, cut so fine that it
/// reads as a shimmer.
fn draw_guilloche(frame: &mut Frame, g: &Geom) {
    let r = g.dial;
    let outer = r * GUILLOCHE_R;
    frame.fill(&Path::circle(g.c, outer), g.tint.of(rgb(0xE6, 0xE7, 0xE3)));
    const LINES: usize = 220;
    const SEGMENTS: usize = 28;
    for i in 0..LINES {
        let base = i as f32 / LINES as f32 * TAU;
        let path = Path::new(|b| {
            for k in 0..=SEGMENTS {
                let t = k as f32 / SEGMENTS as f32;
                let rad = outer * (0.04 + 0.96 * t);
                let wobble = 0.018 * (t * 9.0 * TAU).sin();
                let p = g.polar(rad, base + wobble);
                if k == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
        });
        frame.stroke(
            &path,
            Stroke::default()
                .with_color(rgba(Color::BLACK, 0.075))
                .with_width(r * 0.0035),
        );
    }
    inner_shadow(frame, g.c, outer, r * 0.006, 0.10);
    frame.stroke(
        &Path::circle(g.c, outer),
        Stroke::default()
            .with_color(rgba(g.tint.ink(INK), 0.45))
            .with_width(r * 0.004),
    );
}

fn draw_railway_track(frame: &mut Frame, g: &Geom, ink: Color) {
    let r = g.dial;
    let (inner, outer) = (r * 0.915, r * 0.96);
    let thin = Stroke::default()
        .with_color(rgba(ink, 0.8))
        .with_width(r * 0.004);
    frame.stroke(&Path::circle(g.c, inner), thin);
    frame.stroke(&Path::circle(g.c, outer), thin);
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        if i % 5 == 0 {
            frame.fill(
                &diamond(g.c, (inner + outer) / 2.0, a, r * 0.05, r * 0.018),
                ink,
            );
        } else {
            frame.stroke(&Path::line(g.polar(inner, a), g.polar(outer, a)), thin);
        }
    }
}

fn draw_roman_numerals(frame: &mut Frame, g: &Geom, ink: Color) {
    const NUMERALS: [&str; 12] = [
        "XII", "I", "II", "III", "IIII", "V", "VI", "VII", "VIII", "IX", "X", "XI",
    ];
    let r = g.dial;
    for (i, n) in NUMERALS.iter().enumerate() {
        let a = i as f32 / 12.0 * TAU;
        label(
            frame,
            n,
            g.polar(r * 0.82, a),
            r * 0.095,
            fonts::DIAL_ROMAN,
            ink,
        );
    }
}

/// Recessed subdial with circular "azurage" graining.
fn draw_subdial_base(frame: &mut Frame, c: Point, s: f32, r: f32, tint: Tint) {
    sunk_subdial(
        frame,
        c,
        s,
        r,
        tint.of(SUB_SILVER),
        rgba(tint.ink(INK), 0.5),
    );
}

fn draw_weekday_scale(frame: &mut Frame, c: Point, s: f32, ink: Color) {
    for (i, day) in WEEKDAYS.iter().enumerate() {
        let a = weekday_angle(i as u8);
        label(
            frame,
            day,
            polar(c, s * 0.62, a),
            s * 0.20,
            fonts::DIAL_ROMAN,
            ink,
        );
        frame.fill(&Path::circle(polar(c, s * 0.90, a), s * 0.025), ink);
    }
}

fn draw_date_scale(frame: &mut Frame, c: Point, s: f32, ink: Color) {
    for d in 1..=31u8 {
        let a = date_angle(d);
        let major = d == 1 || d % 5 == 0 || d == 31;
        frame.stroke(
            &Path::line(
                polar(c, s * 0.86, a),
                polar(c, s * if major { 0.97 } else { 0.93 }, a),
            ),
            Stroke::default()
                .with_color(ink)
                .with_width(s * if major { 0.025 } else { 0.012 }),
        );
        if major && d != 30 {
            label(
                frame,
                &d.to_string(),
                polar(c, s * 0.66, a),
                s * 0.20,
                fonts::DIAL_ROMAN,
                ink,
            );
        }
    }
}

/// Small window at the bottom of a subdial (month, leap year).
fn sub_window(frame: &mut Frame, c: Point, s: f32, text: &str) {
    let size = Size::new(s * 0.56, s * 0.22);
    let center = Point::new(c.x, c.y + s * 0.67);
    let tl = Point::new(center.x - size.width / 2.0, center.y - size.height / 2.0);
    let pad = s * 0.03;
    frame.fill_rectangle(
        Point::new(tl.x - pad, tl.y - pad),
        Size::new(size.width + 2.0 * pad, size.height + 2.0 * pad),
        rgb(0xA9, 0xAC, 0xB0),
    );
    frame.fill_rectangle(tl, size, rgb(0xFC, 0xFC, 0xFA));
    let shade: Fill = gradient::Linear::new(tl, Point::new(tl.x, tl.y + size.height * 0.4))
        .add_stop(0.0, rgba(Color::BLACK, 0.22))
        .add_stop(1.0, rgba(Color::BLACK, 0.0))
        .into();
    frame.fill_rectangle(tl, Size::new(size.width, size.height * 0.4), shade);
    let side: Fill = gradient::Linear::new(tl, Point::new(tl.x + size.width * 0.12, tl.y))
        .add_stop(0.0, rgba(Color::BLACK, 0.16))
        .add_stop(1.0, rgba(Color::BLACK, 0.0))
        .into();
    frame.fill_rectangle(tl, Size::new(size.width * 0.12, size.height), side);
    label(frame, text, center, s * 0.17, fonts::DIAL_ROMAN, INK);
}

// ------------------------------------------------------------- moon phase

/// Classic two-moon disc behind an arched window with two "humps" that
/// hide the moon as it rises and sets.
fn draw_moon_phase(frame: &mut Frame, g: &Geom, ctx: &Context) {
    let r = g.dial;
    let plaque = g.at(0.0, MOON_Y);
    let w = r * 0.19; // window radius
    let m = r * 0.066; // moon radius
    let rm = w - m - r * 0.012; // moons' distance from the disc axis
    let hump = m * 1.06;
    let base = Point::new(plaque.x, plaque.y + r * 0.04);

    // Flat plaque the window is cut into.
    frame.fill(&Path::circle(plaque, r * MOON_R), g.tint.of(SILVER_FLAT));
    recess_edge(frame, plaque, r * MOON_R, r, rgba(g.tint.ink(INK), 0.5));

    // The moon disc: deep blue lacquer, whatever the hour.
    let (top, bottom) = (rgb(0x07, 0x0F, 0x3A), rgb(0x1F, 0x35, 0x86));
    let window = Path::new(|b| {
        b.move_to(Point::new(base.x - w, base.y));
        b.arc(Arc {
            center: base,
            radius: w,
            start_angle: PI.into(),
            end_angle: TAU.into(),
        });
        b.close();
    });
    let sky: Fill = gradient::Linear::new(Point::new(base.x, base.y - w), base)
        .add_stop(0.0, top)
        .add_stop(1.0, bottom)
        .into();
    frame.fill(&window, sky);

    let mut theta = moon_disc_angle(ctx.moon_age) as f32;
    if ctx.southern {
        theta = -theta;
    }

    // Gold stars painted on the disc, turning with it.
    let mut seed = 0x9E37_79B9_u32;
    let mut rand = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..34 {
        let (fr, a, size) = (0.22 + 0.72 * rand(), rand() * TAU, 0.35 + rand());
        // Keep clear of the two moons.
        let rel = (a + PI / 2.0).rem_euclid(PI);
        if (rel - PI / 2.0).abs() < 0.55 && fr > 0.45 {
            continue;
        }
        let p = polar(base, fr * w, a + theta);
        let sz = r * 0.009 * size;
        if p.y < base.y - sz {
            frame.fill(&star(p, sz, 0.0), rgba(rgb(0xF3, 0xD9, 0x8C), 0.95));
        }
    }

    for a in [theta, theta + PI] {
        let p = polar(base, rm, a);
        if p.y < base.y + m {
            draw_moon(frame, p, m);
        }
    }

    // The disc turns below the dial, in the shadow of the aperture's edge:
    // deepest under the arc, and thrown down and right from each hump.
    for i in 0..7 {
        let t = i as f32 / 7.0;
        frame.stroke(
            &Path::circle(base, w - r * 0.004 * (i as f32 + 0.5)),
            Stroke::default()
                .with_color(rgba(Color::BLACK, 0.34 * (1.0 - t)))
                .with_width(r * 0.004),
        );
    }
    for x in [base.x - rm, base.x + rm] {
        for (spread, alpha) in [(1.9, 0.10), (1.0, 0.22)] {
            let at = Point::new(x + r * 0.005 * spread, base.y + r * 0.003 * spread);
            frame.fill(&Path::circle(at, hump), rgba(Color::BLACK, alpha));
        }
    }

    // The plaque below the baseline and the two humps hide the setting
    // moons: cover the whole circular segment under the baseline.
    let pr = r * MOON_R * 0.97;
    let drop = base.y - plaque.y;
    let half_chord = (pr * pr - drop * drop).sqrt();
    let start = drop.atan2(half_chord);
    frame.fill(
        &Path::new(|b| {
            b.move_to(Point::new(plaque.x + half_chord, base.y));
            b.arc(Arc {
                center: plaque,
                radius: pr,
                start_angle: start.into(),
                end_angle: (PI - start).into(),
            });
            b.close();
        }),
        g.tint.of(SILVER_FLAT),
    );
    for x in [base.x - rm, base.x + rm] {
        frame.fill(
            &Path::circle(Point::new(x, base.y), hump),
            g.tint.of(SILVER_FLAT),
        );
    }

    let outline = Path::new(|b| {
        b.move_to(Point::new(base.x - w, base.y));
        b.arc(Arc {
            center: base,
            radius: w,
            start_angle: PI.into(),
            end_angle: TAU.into(),
        });
        b.line_to(Point::new(base.x + rm + hump, base.y));
        b.arc(Arc {
            center: Point::new(base.x + rm, base.y),
            radius: hump,
            start_angle: TAU.into(),
            end_angle: PI.into(),
        });
        b.line_to(Point::new(base.x - rm + hump, base.y));
        b.arc(Arc {
            center: Point::new(base.x - rm, base.y),
            radius: hump,
            start_angle: TAU.into(),
            end_angle: PI.into(),
        });
        b.close();
    });
    frame.stroke(
        &outline,
        Stroke::default()
            .with_color(rgba(g.tint.ink(INK), 0.55))
            .with_width(r * 0.004),
    );

    // The polished chamfer of the cut, catching the light where it faces
    // up and left: along the right of the arc and of each hump.
    let mut glint = |center: Point, radius: f32, from: f32, to: f32| {
        frame.stroke(
            &Path::new(|b| {
                b.arc(Arc {
                    center,
                    radius,
                    start_angle: from.into(),
                    end_angle: to.into(),
                });
            }),
            Stroke::default()
                .with_color(rgba(Color::WHITE, 0.75))
                .with_width(r * 0.0045),
        );
    };
    glint(base, w + r * 0.0045, -1.25, -0.02);
    for x in [base.x - rm, base.x + rm] {
        glint(
            Point::new(x, base.y),
            hump - r * 0.0045,
            PI + 0.15,
            PI + 1.35,
        );
    }

    label(
        frame,
        if ctx.southern {
            "LUNE · AUSTRAL"
        } else {
            "LUNE · BORÉAL"
        },
        Point::new(base.x, base.y + r * 0.12),
        r * 0.032,
        fonts::DIAL_ROMAN,
        rgba(ctx.print(INK), 0.75),
    );
}

/// A moon of polished gold, slightly domed, its seas lightly engraved.
fn draw_moon(frame: &mut Frame, at: Point, m: f32) {
    radial_disc(frame, at, m, rgb(0xB9, 0x82, 0x28), rgb(0xF6, 0xD9, 0x88));
    for (dx, dy, s) in [(-0.3, -0.2, 0.18), (0.25, 0.15, 0.13), (0.05, 0.42, 0.10)] {
        let c = Point::new(at.x + m * dx, at.y + m * dy);
        frame.fill(&Path::circle(c, m * s), rgba(rgb(0x8E, 0x60, 0x18), 0.38));
        // The lower lip of each engraved sea catches the light.
        frame.stroke(
            &Path::new(|b| {
                b.arc(Arc {
                    center: c,
                    radius: m * s,
                    start_angle: 0.3.into(),
                    end_angle: 1.9.into(),
                });
            }),
            Stroke::default()
                .with_color(rgba(rgb(0xFF, 0xF1, 0xC4), 0.55))
                .with_width(m * 0.03),
        );
    }
    // The dome's sheen towards the light, and a crisp turned edge.
    frame.fill(
        &Path::circle(Point::new(at.x - m * 0.30, at.y - m * 0.34), m * 0.42),
        rgba(Color::WHITE, 0.16),
    );
    frame.fill(
        &Path::circle(Point::new(at.x - m * 0.38, at.y - m * 0.42), m * 0.14),
        rgba(Color::WHITE, 0.40),
    );
    frame.stroke(
        &Path::circle(at, m * 0.97),
        Stroke::default()
            .with_color(rgba(rgb(0x7A, 0x52, 0x12), 0.75))
            .with_width(m * 0.06),
    );
}

// ------------------------------------------------------------- tourbillon

/// The static part: bevelled opening, perlage-finished movement plate and
/// a seconds scale for the cage's pointer.
fn draw_tourbillon_aperture(frame: &mut Frame, g: &Geom, case: Metal) {
    let r = g.dial;
    let t = g.at(0.0, TOURB_Y);
    let a = r * TOURB_R;

    for i in 0..60 {
        let ang = i as f32 / 60.0 * TAU;
        let (len, width) = if i % 15 == 0 {
            (0.11, 0.022)
        } else if i % 5 == 0 {
            (0.08, 0.014)
        } else {
            (0.045, 0.008)
        };
        frame.stroke(
            &Path::line(polar(t, a * 1.08, ang), polar(t, a * (1.08 + len), ang)),
            Stroke::default()
                .with_color(g.tint.ink(INK))
                .with_width(a * width),
        );
    }

    let stops = [case.light, case.mid, case.dark];
    frame.fill(&Path::circle(t, a * 1.04), metal_fill(t, a, stops, true));
    frame.fill(&Path::circle(t, a * 0.97), metal_fill(t, a, stops, false));
    radial_disc(
        frame,
        t,
        a * 0.93,
        rgb(0x1E, 0x20, 0x25),
        rgb(0x44, 0x48, 0x50),
    );

    // Perlage: overlapping circular graining.
    let step = a * 0.16;
    let n = (a / step) as i32 + 1;
    for iy in -n..=n {
        for ix in -n..=n {
            let p = Point::new(
                t.x + ix as f32 * step + if iy % 2 == 0 { 0.0 } else { step / 2.0 },
                t.y + iy as f32 * step * 0.87,
            );
            if p.distance(t) + step * 0.55 < a * 0.92 {
                frame.stroke(
                    &Path::circle(p, step * 0.55),
                    Stroke::default()
                        .with_color(rgba(Color::WHITE, 0.06))
                        .with_width(a * 0.012),
                );
            }
        }
    }
    // The fixed fourth wheel under the cage: the escape pinion walks round
    // its teeth, which is what turns the escape wheel as the cage rotates.
    // It lies deep in the movement, so it is dimmer than the balance.
    let brass = rgb(0x86, 0x6A, 0x2E);
    frame.stroke(
        &Path::circle(t, a * 0.588),
        Stroke::default().with_color(brass).with_width(a * 0.030),
    );
    for i in 0..96 {
        let ang = i as f32 / 96.0 * TAU;
        frame.stroke(
            &Path::line(polar(t, a * 0.600, ang), polar(t, a * 0.626, ang)),
            Stroke::default().with_color(brass).with_width(a * 0.020),
        );
    }
    frame.stroke(
        &Path::circle(t, a * 0.576),
        Stroke::default()
            .with_color(rgba(Color::WHITE, 0.22))
            .with_width(a * 0.006),
    );
    inner_shadow(frame, t, a * 0.93, a * 0.03, 0.35);
}

/// The moving tourbillon: escapement, balance, hairspring and cage.
fn draw_tourbillon(frame: &mut Frame, t: Point, a: f32, tb: &Tourbillon, blur: &[f32]) {
    let cage = tb.cage as f32;
    // Where a part `height` (in aperture radii) above the plate throws its
    // shadow, lit from the top left.
    let shadow = |p: Point, height: f32| Point::new(p.x + a * height * 0.55, p.y + a * height);
    let jewel = |frame: &mut Frame, p: Point, rad: f32| {
        frame.fill(&Path::circle(p, rad), RUBY);
        frame.fill(
            &Path::circle(Point::new(p.x - rad * 0.3, p.y - rad * 0.35), rad * 0.30),
            rgba(Color::WHITE, 0.75),
        );
    };

    // Shadows of the balance and of the cage on the plate beneath.
    frame.stroke(
        &Path::circle(shadow(t, 0.05), a * 0.48),
        Stroke::default()
            .with_color(rgba(Color::BLACK, 0.28))
            .with_width(a * 0.075),
    );
    frame.stroke(
        &Path::circle(shadow(t, 0.07), a * 0.86),
        Stroke::default()
            .with_color(rgba(Color::BLACK, 0.26))
            .with_width(a * 0.07),
    );
    for k in 0..3 {
        let ang = cage + k as f32 * TAU / 3.0;
        for side in [-1.0f32, 1.0] {
            frame.stroke(
                &Path::new(|b| {
                    b.move_to(shadow(polar(t, a * 0.12, ang + side * 0.35), 0.07));
                    b.quadratic_curve_to(
                        shadow(polar(t, a * 0.45, ang + side * 0.42), 0.07),
                        shadow(polar(t, a * 0.86, ang + side * 0.07), 0.07),
                    );
                }),
                Stroke::default()
                    .with_color(rgba(Color::BLACK, 0.22))
                    .with_width(a * 0.05)
                    .with_line_cap(iced::widget::canvas::LineCap::Round),
            );
        }
    }

    // Escape wheel, opposite the seconds arm.
    let esc_center = polar(t, a * 0.64, cage + PI);
    let teeth = crate::complications::ESCAPE_TEETH as usize;
    let esc_rot = cage + tb.escape as f32;
    let wheel = Path::new(|b| {
        for i in 0..teeth {
            let phi = esc_rot + i as f32 * TAU / teeth as f32;
            let root = polar(esc_center, a * 0.10, phi);
            let tip = polar(esc_center, a * 0.145, phi + 0.16);
            let back = polar(esc_center, a * 0.10, phi + TAU / teeth as f32 * 0.85);
            if i == 0 {
                b.move_to(root);
            } else {
                b.line_to(root);
            }
            b.line_to(tip);
            b.line_to(back);
        }
        b.close();
    });
    frame.fill(&wheel, GOLD);
    frame.stroke(
        &wheel,
        Stroke::default()
            .with_color(GOLD_DARK)
            .with_width(a * 0.008),
    );
    // Lightened between hub and rim, as a real one is to save inertia.
    for i in 0..5 {
        let phi = esc_rot + i as f32 * TAU / 5.0 + 0.3;
        frame.fill(
            &Path::circle(polar(esc_center, a * 0.068, phi), a * 0.019),
            rgba(Color::BLACK, 0.45),
        );
    }
    frame.fill(&Path::circle(esc_center, a * 0.035), STEEL);
    jewel(frame, esc_center, a * 0.016);

    // Pallet fork, snapping between its banking pins.
    let pivot = polar(t, a * 0.40, cage + PI);
    let dir = cage + tb.pallet as f32;
    let steel = |w: f32| {
        Stroke::default()
            .with_color(STEEL)
            .with_width(a * w)
            .with_line_cap(iced::widget::canvas::LineCap::Round)
    };
    frame.stroke(
        &Path::line(pivot, polar(pivot, a * 0.26, dir)),
        steel(0.035),
    );
    let (l, rr) = (
        polar(pivot, a * 0.14, dir + PI - 0.75),
        polar(pivot, a * 0.14, dir + PI + 0.75),
    );
    frame.stroke(&Path::line(l, rr), steel(0.03));
    frame.stroke(&Path::line(pivot, l), steel(0.03));
    frame.stroke(&Path::line(pivot, rr), steel(0.03));
    for p in [l, rr] {
        jewel(frame, p, a * 0.022);
    }

    // Balance: motion-blurred by drawing a few sub-frame positions.
    let n = blur.len().max(1) as f32;
    for (k, rel) in blur.iter().enumerate() {
        let beta = cage + rel;
        let alpha = if k + 1 == blur.len() { 1.0 } else { 0.9 / n };
        let gold = rgba(GOLD, alpha);
        frame.stroke(
            &Path::circle(t, a * 0.48),
            Stroke::default().with_color(gold).with_width(a * 0.055),
        );
        for s in 0..3 {
            let ang = beta + s as f32 * TAU / 3.0;
            frame.stroke(
                &Path::line(polar(t, a * 0.06, ang), polar(t, a * 0.47, ang)),
                Stroke::default().with_color(gold).with_width(a * 0.035),
            );
        }
        for s in 0..8 {
            let p = polar(t, a * 0.535, beta + s as f32 * TAU / 8.0 + 0.2);
            frame.fill(&Path::circle(p, a * 0.026), rgba(GOLD_DARK, alpha));
        }
    }
    // The rim is turned and polished: bright where its bevel faces the
    // light, dark where it turns away.
    let rim_arc = |frame: &mut Frame, radius: f32, from: f32, to: f32, color: Color| {
        frame.stroke(
            &Path::new(|b| {
                b.arc(Arc {
                    center: t,
                    radius,
                    start_angle: from.into(),
                    end_angle: to.into(),
                });
            }),
            Stroke::default().with_color(color).with_width(a * 0.014),
        );
    };
    let (lit, dim) = (rgba(Color::WHITE, 0.55), rgba(GOLD_DARK, 0.9));
    // Screen angles: 0 is right, a quarter turn is down.
    rim_arc(frame, a * 0.502, PI * 0.80, PI * 1.70, lit);
    rim_arc(frame, a * 0.502, -PI * 0.20, PI * 0.70, dim);
    rim_arc(frame, a * 0.458, -PI * 0.20, PI * 0.70, lit);
    rim_arc(frame, a * 0.458, PI * 0.80, PI * 1.70, dim);

    // Hairspring: inner end turns with the balance, outer end is pinned to
    // the cage, so the coils breathe as it swings.
    const TURNS: f32 = 9.0;
    const POINTS: usize = 260;
    let bal = tb.balance as f32;
    let spring = Path::new(|b| {
        for i in 0..=POINTS {
            let s = i as f32 / POINTS as f32;
            let rad = a * (0.07 + 0.30 * s);
            let ang = cage + 0.6 + s * TURNS * TAU + (1.0 - s) * bal;
            let p = polar(t, rad, ang);
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
    });
    frame.stroke(
        &spring,
        Stroke::default()
            .with_color(rgb(0x3D, 0x55, 0xB0))
            .with_width(a * 0.009),
    );

    // Cage: ring and three lyre arms over the balance.
    frame.stroke(
        &Path::circle(t, a * 0.86),
        Stroke::default().with_color(STEEL).with_width(a * 0.06),
    );
    frame.stroke(
        &Path::circle(t, a * 0.84),
        Stroke::default()
            .with_color(rgba(Color::WHITE, 0.6))
            .with_width(a * 0.012),
    );
    // Each arm is an open lyre: two slender polished bars bowing apart.
    for k in 0..3 {
        let ang = cage + k as f32 * TAU / 3.0;
        for side in [-1.0f32, 1.0] {
            let bar = Path::new(|b| {
                b.move_to(polar(t, a * 0.12, ang + side * 0.35));
                b.quadratic_curve_to(
                    polar(t, a * 0.45, ang + side * 0.42),
                    polar(t, a * 0.86, ang + side * 0.07),
                );
            });
            frame.stroke(
                &bar,
                Stroke::default()
                    .with_color(STEEL_DARK)
                    .with_width(a * 0.045)
                    .with_line_cap(iced::widget::canvas::LineCap::Round),
            );
            frame.stroke(
                &bar,
                Stroke::default()
                    .with_color(STEEL)
                    .with_width(a * 0.028)
                    .with_line_cap(iced::widget::canvas::LineCap::Round),
            );
        }
    }
    // Blued screws hold the arms to the ring, slots turned with the cage.
    for k in 0..3 {
        let ang = cage + k as f32 * TAU / 3.0 + TAU / 6.0;
        let p = polar(t, a * 0.86, ang);
        frame.fill(&Path::circle(p, a * 0.030), BLUED);
        frame.fill(
            &Path::circle(Point::new(p.x - a * 0.008, p.y - a * 0.010), a * 0.011),
            rgba(BLUED_LIGHT, 0.9),
        );
        frame.stroke(
            &Path::line(
                polar(p, a * 0.024, ang + 0.7),
                polar(p, a * 0.024, ang + 0.7 + PI),
            ),
            Stroke::default()
                .with_color(rgba(Color::BLACK, 0.7))
                .with_width(a * 0.008),
        );
    }
    // Seconds pointer on the cage.
    frame.stroke(
        &Path::line(polar(t, a * 0.86, cage), polar(t, a * 1.06, cage)),
        Stroke::default()
            .with_color(BLUED)
            .with_width(a * 0.035)
            .with_line_cap(iced::widget::canvas::LineCap::Round),
    );
    // Hub with the balance jewel in a gold chaton.
    frame.fill(&Path::circle(t, a * 0.13), STEEL);
    frame.fill(&Path::circle(t, a * 0.075), GOLD);
    jewel(frame, t, a * 0.045);
}

// ================================================================= moving

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let (blued, glint) = (ctx.hand_color(BLUED), ctx.hand_glint());
    let g = Geom::new(frame.size());
    let r = g.dial;

    draw_mechanism(frame, ctx, g.at(0.0, TOURB_Y), r * TOURB_R);

    let a = &ctx.angles;
    let (hour, minute) = (Pomme::hour(r), Pomme::minute(r, 0.90));
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.010,
        a.hour as f32,
        blued,
        |f, c, lit| hour.draw(f, c, lit.then_some(glint)),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.016,
        a.minute as f32,
        blued,
        |f, c, lit| minute.draw(f, c, lit.then_some(glint)),
    );
    ctx.hand_cap(frame, g.c, r * 0.036);
    draw_glare(frame, &g);
}

fn draw_mechanism(frame: &mut Frame, ctx: &Context, center: Point, radius: f32) {
    // Sample only for this face, over the last 1/60 s for motion blur.
    let balance_blur: [f32; 4] = std::array::from_fn(|k| {
        let dt = (3 - k) as f64 / 240.0;
        crate::complications::tourbillon(ctx.reading.seconds - dt, ctx.escapement).balance as f32
    });
    draw_tourbillon(
        frame,
        center,
        radius,
        &crate::complications::tourbillon(ctx.reading.seconds, ctx.escapement),
        &balance_blur,
    );
}

#[cfg(test)]
pub(crate) struct Loupe<'a>(pub Context<'a>);

#[cfg(test)]
impl iced::widget::canvas::Program<()> for Loupe<'_> {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let g = Geom::new(frame.size());
        let radius = g.dial * 0.86;
        radial_disc(&mut frame, g.c, radius * 1.24, SILVER_EDGE, SILVER_MID);
        let magnified = Geom {
            c: Point::new(g.c.x, g.c.y - radius * TOURB_Y / TOURB_R),
            dial: radius / TOURB_R,
            ..g
        };
        draw_tourbillon_aperture(&mut frame, &magnified, WHITE_GOLD);
        draw_mechanism(&mut frame, &self.0, g.c, radius);
        vec![frame.into_geometry()]
    }
}

/// The case and the dial's ground, for the ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(SILVER_MID);
    Ground {
        case: ctx.case_metal(WHITE_GOLD),
        edge: tint.of(SILVER_EDGE),
        centre: tint.of(SILVER_MID),
        shape: Shape::Round,
    }
}
