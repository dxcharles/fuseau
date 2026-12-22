//! "Guilloché" — an engine-turned dress watch in the classical tradition:
//! rose-gold case, silvered dial with a hobnail ("clous de Paris") centre,
//! a satin chapter ring of Roman numerals read from the centre, beaded
//! borders, an off-centre small seconds in basket weave, blued pomme hands,
//! the signature on a plaque under 12 and, at the owner's choice, a date
//! at 3 in a bevelled gold frame.

use std::f32::consts::{FRAC_PI_4, TAU};

use iced::widget::canvas::{Frame, Path, Stroke};
use iced::{Color, Point, Size, Vector};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
use crate::complications::date_disc_offset;

const SILVER: Color = rgb(0xE4, 0xE4, 0xE0);
const SATIN_LIGHT: Color = rgb(0xF4, 0xF4, 0xF1);
const SATIN_DARK: Color = rgb(0xCB, 0xCC, 0xC8);
const ENGRAVED: Color = rgb(0xD6, 0xD7, 0xD3);

// Dial furniture, in dial radii from the centre.
const RING_OUTER: f32 = 0.895;
const RING_INNER: f32 = 0.70;
const CENTRE_R: f32 = 0.672;
const SECONDS_X: f32 = 0.12;
const SECONDS_Y: f32 = 0.41;
const SECONDS_R: f32 = 0.215;
const DAY_NIGHT_X: f32 = -0.335;
const DAY_NIGHT_Y: f32 = 0.235;
const DATE_X: f32 = 0.43;
const DATE_SIZE: (f32, f32) = (0.175, 0.135);

const NUMERALS: [&str; 12] = [
    "XII", "I", "II", "III", "IIII", "V", "VI", "VII", "VIII", "IX", "X", "XI",
];

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let ink = ctx.print(INK);
    let case = ctx.case_metal(ROSE_GOLD);
    let g = ctx.design.geom(frame.size()).tinted(ctx.dial_tint(SILVER));
    let r = g.dial;

    if !ctx.traced {
        ctx.design.draw_case(frame, &g, case);
        frame.fill(&Path::circle(g.c, r), g.tint.of(SILVER));
        subsurface(frame, g.c, r, g.tint.of(SILVER), ctx.subsurface);
    }

    // Outer edge: a beaded border, then a dot for every minute.
    beads(frame, g.c, r * 0.972, 150, r * 0.0062, rgba(ink, 0.55));
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let size = if i % 5 == 0 { 0.013 } else { 0.0075 };
        frame.fill(&Path::circle(g.polar(r * 0.932, a), r * size), ink);
    }

    draw_chapter_ring(frame, &g, ink);
    draw_hobnail(frame, &g);
    draw_plaque(frame, &g, ink);
    draw_day_night(frame, &g, ctx.reading.is_day(), case);
    draw_seconds_dial(frame, &g, ink);
    if ctx.date {
        bevelled_date_window(
            frame,
            g.at(DATE_X, 0.0),
            Size::new(r * DATE_SIZE.0, r * DATE_SIZE.1),
            case,
            date_print(ctx).ground,
        );
    }
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.008, 0.10);
    }
}

/// A silvered disc on the silver dial, and a light one on any other.
fn date_print(ctx: &Context) -> DatePrint {
    let ground = ground(ctx);
    ctx.light_date(ground.tone(DATE_X), ground.case)
}

/// The date disc behind the optional window at 3.
pub fn date_discs(size: Size, ctx: &Context) -> Vec<DateDisc> {
    if !ctx.date {
        return Vec::new();
    }
    let g = ctx.design.geom(size);
    let r = g.dial;
    let rd = ctx.reading;
    vec![DateDisc {
        center: g.at(DATE_X, 0.0),
        size: Size::new(r * DATE_SIZE.0, r * DATE_SIZE.1),
        travel: Travel::Slide(Vector::new(0.0, -r * 0.155)),
        print: date_print(ctx),
        figures: Figures::Serif { size: r * 0.115 },
        texts: DateDisc::days(rd.date),
        offset: date_disc_offset(rd.hour, rd.minute, rd.seconds) as f32,
        shade: 0.30,
    }]
}

/// Circular-grained satin ring carrying the hours.
fn draw_chapter_ring(frame: &mut Frame, g: &Geom, ink: Color) {
    let r = g.dial;
    let (inner, outer) = (r * RING_INNER, r * RING_OUTER);
    let mid = (inner + outer) / 2.0;
    frame.fill(
        &Path::circle(g.c, outer),
        metal_fill(
            g.c,
            outer,
            [SATIN_LIGHT, SATIN_DARK, SATIN_LIGHT].map(|c| g.tint.of(c)),
            false,
        ),
    );
    // Graining: faint concentric cuts.
    for k in 0..14 {
        let rad = inner + (outer - inner) * (k as f32 + 0.5) / 14.0;
        frame.stroke(
            &Path::circle(g.c, rad),
            Stroke::default()
                .with_color(rgba(Color::BLACK, 0.035))
                .with_width(r * 0.003),
        );
    }
    frame.stroke(
        &Path::circle(g.c, outer),
        Stroke::default()
            .with_color(rgba(ink, 0.55))
            .with_width(r * 0.004),
    );
    for (i, n) in NUMERALS.iter().enumerate() {
        let a = i as f32 / 12.0 * TAU;
        radial_label(frame, n, g.c, mid, a, r * 0.135, fonts::DIAL_ROMAN, ink);
    }
}

/// The engine-turned centre: rows of tiny pyramids. Ridges running one way
/// are lit on their upper-left flank and shaded on the other; grooves cut
/// across them break the ridges into points.
fn draw_hobnail(frame: &mut Frame, g: &Geom) {
    let r = g.dial;
    let field = r * CENTRE_R;
    let pitch = r * 0.027;
    frame.fill(&Path::circle(g.c, r * RING_INNER), g.tint.of(ENGRAVED));
    frame.fill(&Path::circle(g.c, field), g.tint.of(ENGRAVED));
    let (light, dark) = (
        rgba(Color::WHITE, g.tint.sheen(0.60)),
        rgba(Color::BLACK, 0.085),
    );
    hatch(
        frame,
        g.c,
        field,
        FRAC_PI_4,
        pitch,
        -0.25,
        pitch * 0.5,
        light,
    );
    hatch(frame, g.c, field, FRAC_PI_4, pitch, 0.25, pitch * 0.5, dark);
    hatch(
        frame,
        g.c,
        field,
        -FRAC_PI_4,
        pitch,
        0.0,
        pitch * 0.22,
        rgba(Color::BLACK, 0.13),
    );
    hatch(
        frame,
        g.c,
        field,
        -FRAC_PI_4,
        pitch,
        0.22,
        pitch * 0.16,
        rgba(Color::WHITE, g.tint.sheen(0.40)),
    );
    // A plain fillet and a beaded border tidy the edge of the pattern.
    frame.stroke(
        &Path::circle(g.c, (field + r * RING_INNER) / 2.0),
        Stroke::default()
            .with_color(g.tint.of(SATIN_LIGHT))
            .with_width(r * RING_INNER - field + r * 0.012),
    );
    beads(
        frame,
        g.c,
        (field + r * RING_INNER) / 2.0,
        110,
        r * 0.0065,
        rgba(g.tint.ink(INK), 0.6),
    );
}

/// The signature plaque under 12: a satin banner following the ring.
fn draw_plaque(frame: &mut Frame, g: &Geom, ink: Color) {
    let r = g.dial;
    let (lo, hi, half) = (r * 0.455, r * 0.585, 0.40);
    const STEPS: usize = 24;
    let banner = Path::new(|b| {
        for k in 0..=STEPS {
            let a = -half + 2.0 * half * k as f32 / STEPS as f32;
            let p = g.polar(hi, a);
            if k == 0 { b.move_to(p) } else { b.line_to(p) }
        }
        for k in (0..=STEPS).rev() {
            let a = -half + 2.0 * half * k as f32 / STEPS as f32;
            // The lower edge is flatter than the upper one.
            b.line_to(g.polar(lo / (a * 0.55).cos(), a * 0.9));
        }
        b.close();
    });
    frame.fill(&banner, g.tint.of(SATIN_LIGHT));
    frame.stroke(
        &banner,
        Stroke::default()
            .with_color(rgba(ink, 0.6))
            .with_width(r * 0.005),
    );
    label(
        frame,
        "FUSEAU",
        g.at(0.0, -0.512),
        r * 0.074,
        fonts::DIAL_ROMAN,
        ink,
    );
}

/// Day/night aperture in its own satin reserve, balancing the seconds.
fn draw_day_night(frame: &mut Frame, g: &Geom, is_day: bool, case: Metal) {
    let r = g.dial;
    let c = g.at(DAY_NIGHT_X, DAY_NIGHT_Y);
    frame.fill(&Path::circle(c, r * 0.118), g.tint.of(SATIN_LIGHT));
    frame.stroke(
        &Path::circle(c, r * 0.118),
        Stroke::default()
            .with_color(rgba(g.tint.ink(INK), 0.6))
            .with_width(r * 0.0035),
    );
    beads(
        frame,
        c,
        r * 0.098,
        28,
        r * 0.0055,
        rgba(g.tint.ink(INK), 0.6),
    );
    day_night_aperture(frame, c, r * 0.072, is_day, case.mid);
}

/// Small seconds, set off-centre: a basket-weave middle inside a satin
/// track.
fn draw_seconds_dial(frame: &mut Frame, g: &Geom, ink: Color) {
    let r = g.dial;
    let c = g.at(SECONDS_X, SECONDS_Y);
    let s = r * SECONDS_R;
    frame.fill(&Path::circle(c, s), g.tint.of(ENGRAVED));

    // Basket weave: squares hatched alternately across and down.
    let cell = s * 0.20;
    let n = (s * 0.80 / cell).ceil() as i32;
    for i in -n..=n {
        for j in -n..=n {
            let mid = Point::new(c.x + i as f32 * cell, c.y + j as f32 * cell);
            if (mid.x - c.x).hypot(mid.y - c.y) > s * 0.80 {
                continue;
            }
            let across = (i + j).rem_euclid(2) == 0;
            for k in 0..3 {
                let o = (k as f32 - 1.0) * cell / 3.0;
                let h = cell * 0.5;
                let (a, b) = if across {
                    (
                        Point::new(mid.x - h, mid.y + o),
                        Point::new(mid.x + h, mid.y + o),
                    )
                } else {
                    (
                        Point::new(mid.x + o, mid.y - h),
                        Point::new(mid.x + o, mid.y + h),
                    )
                };
                let shade = if across {
                    rgba(Color::WHITE, g.tint.sheen(0.60))
                } else {
                    rgba(Color::BLACK, 0.13)
                };
                frame.stroke(
                    &Path::line(a, b),
                    Stroke::default().with_color(shade).with_width(cell * 0.17),
                );
            }
        }
    }

    // Satin track over the ragged edge of the weave.
    frame.stroke(
        &Path::circle(c, s * 0.86),
        Stroke::default()
            .with_color(g.tint.of(SATIN_LIGHT))
            .with_width(s * 0.28),
    );
    let thin = Stroke::default()
        .with_color(rgba(ink, 0.6))
        .with_width(r * 0.0035);
    frame.stroke(&Path::circle(c, s * 0.72), thin);
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        if i % 5 == 0 {
            frame.fill(&Path::circle(polar(c, s * 0.86, a), s * 0.032), ink);
        } else {
            frame.stroke(
                &Path::line(polar(c, s * 0.81, a), polar(c, s * 0.91, a)),
                Stroke::default().with_color(ink).with_width(s * 0.013),
            );
        }
    }
    recess_edge(frame, c, s, r, rgba(ink, 0.6));
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial.
pub const HANDS: Hands = Hands {
    hour: 0.62,
    minute: 0.91,
    track: 0.919,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let blued = ctx.hand_color(BLUED);
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let a = &ctx.angles;

    let s = r * SECONDS_R;
    let sc = g.at(SECONDS_X, SECONDS_Y);
    // Already three times the width of a plain needle: it gains less.
    let seconds = Pomme::sub(s).weighted(ctx.broad());
    with_shadow(
        frame,
        ctx.subsurface,
        sc,
        r,
        0.006,
        a.second as f32,
        blued,
        |f, c, lit| seconds.draw(f, c, lit.then(|| ctx.pomme_glint(a.second))),
    );
    ctx.hand_cap(frame, sc, s * 0.085);

    let k = ctx.broad();
    let (hour, minute) = (
        Pomme::hour(r, HANDS.hour).weighted(k),
        Pomme::minute(r, HANDS.minute).weighted(k),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.010,
        a.hour as f32,
        blued,
        |f, c, lit| hour.draw(f, c, lit.then(|| ctx.pomme_glint(a.hour))),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.016,
        a.minute as f32,
        blued,
        |f, c, lit| minute.draw(f, c, lit.then(|| ctx.pomme_glint(a.minute))),
    );
    ctx.hand_cap(frame, g.c, r * 0.040);
    if !ctx.traced {
        draw_sapphire(frame, &g);
    }
}

/// The case and the dial's ground, for the ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(SILVER);
    Ground {
        case: ctx.case_metal(ROSE_GOLD),
        edge: tint.of(SILVER),
        centre: tint.of(SILVER),
        shape: Shape::Round,
    }
}
