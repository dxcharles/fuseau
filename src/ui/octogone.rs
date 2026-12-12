//! "Octogone" — a 1970s luxury sports watch: brushed steel, an octagonal
//! bezel held by eight white-gold screws, a blue dial embossed with a grid
//! of small squares ("tapisserie"), applied baton markers, luminous baton
//! hands, centre seconds and a date at 3.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_8, TAU};

use iced::widget::canvas::{Frame, LineCap, Path, Stroke};
use iced::{Color, Point, Size, Vector};

use super::common::*;
use super::face::Context;
use super::fonts;
use crate::complications::date_disc_offset;

const BLUE_CENTER: Color = rgb(0x24, 0x45, 0x7C);
const BLUE_EDGE: Color = rgb(0x0E, 0x20, 0x45);
const FLANGE: Color = rgb(0x12, 0x27, 0x50);
const PRINT: Color = rgb(0xEE, 0xF0, 0xF4);
const LUME: Color = rgb(0xF3, 0xF1, 0xE4);

/// Dial opening, in `Geom::dial` radii: the bezel takes the rest.
const OPENING: f32 = 0.88;

fn octagon(center: Point, radius: f32) -> Path {
    Path::new(|b| {
        for k in 0..8 {
            let p = polar(center, radius, FRAC_PI_8 + k as f32 * TAU / 8.0);
            if k == 0 { b.move_to(p) } else { b.line_to(p) }
        }
        b.close();
    })
}

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let print = ctx.print(PRINT);
    let case = ctx.case_metal(STEEL);
    let g = Geom::new(frame.size()).tinted(ctx.dial_tint(BLUE_CENTER));
    let r = g.dial * OPENING;

    draw_case(frame, &g, case);
    draw_bezel(frame, &g, case);

    // Dial: the embossed centre inside a plain flange for the minutes.
    radial_disc(frame, g.c, r, g.tint.of(BLUE_EDGE), g.tint.of(BLUE_CENTER));
    sunburst(frame, g.c, r, &g.tint);
    let field = r * 0.90;
    let pitch = r * 0.082;
    for direction in [0.0, FRAC_PI_2] {
        hatch(
            frame,
            g.c,
            field,
            direction,
            pitch,
            0.5,
            pitch * 0.24,
            rgba(Color::BLACK, 0.42),
        );
        hatch(
            frame,
            g.c,
            field,
            direction,
            pitch,
            0.5 + 0.19,
            pitch * 0.10,
            rgba(Color::WHITE, 0.13),
        );
    }
    frame.stroke(
        &Path::circle(g.c, (field + r) / 2.0),
        Stroke::default()
            .with_color(g.tint.of(FLANGE))
            .with_width(r - field + r * 0.01),
    );
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let width = if i % 5 == 0 { 0.012 } else { 0.006 };
        frame.stroke(
            &Path::line(g.polar(r * 0.925, a), g.polar(r * 0.975, a)),
            Stroke::default().with_color(print).with_width(r * width),
        );
    }
    inner_shadow(frame, g.c, r, r * 0.012, 0.35);

    // Applied markers, doubled at 12; 3 gives way to the date.
    for h in 0..12 {
        let a = h as f32 / 12.0 * TAU;
        match h {
            0 => {
                for side in [-1.0, 1.0] {
                    marker(frame, &g, r * 0.745, a + side * 0.047, r * 0.19, r * 0.046);
                }
            }
            3 => {}
            _ => marker(frame, &g, r * 0.745, a, r * 0.19, r * 0.052),
        }
    }

    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.36 * OPENING),
        r * 0.125,
        fonts::DIAL_ITALIC,
        print,
    );
    label(
        frame,
        "OCTOGONE",
        g.at(0.0, -0.255 * OPENING),
        r * 0.042,
        fonts::DIAL_ROMAN,
        rgba(print, 0.8),
    );
    day_night_aperture(
        frame,
        g.at(0.0, 0.40 * OPENING),
        r * 0.085,
        ctx.reading.is_day(),
        WHITE_GOLD.mid,
    );
    date_window(
        frame,
        g.polar(r * 0.72, TAU / 4.0),
        Size::new(r * 0.20, r * 0.15),
        WHITE_GOLD.mid,
    );
}

/// The date disc behind the window at 3.
pub fn date_discs(size: Size, ctx: &Context) -> Vec<DateDisc> {
    let g = Geom::new(size);
    let r = g.dial * OPENING;
    let rd = ctx.reading;
    vec![DateDisc {
        center: g.polar(r * 0.72, TAU / 4.0),
        size: Size::new(r * 0.20, r * 0.15),
        travel: Travel::Slide(Vector::new(0.0, -r * 0.172)),
        ground: DATE_DISC_WHITE,
        figures: Figures::Serif {
            size: r * 0.125,
            color: INK,
        },
        texts: DateDisc::days(rd.date),
        offset: date_disc_offset(rd.hour, rd.minute, rd.seconds) as f32,
        shade: 0.22,
    }]
}

/// Brushed octagon with a polished bevel and eight hexagonal screws whose
/// slots follow the circle.
fn draw_bezel(frame: &mut Frame, g: &Geom, case: Metal) {
    let outer = g.case * 0.995;
    let stops = [case.light, case.mid, case.dark];
    frame.fill(&octagon(g.c, outer), metal_fill(g.c, outer, stops, false));
    // Polished bevel around the brushed top.
    frame.stroke(
        &octagon(g.c, outer * 0.985),
        Stroke::default()
            .with_color(rgba(Color::WHITE, 0.55))
            .with_width(g.case * 0.012),
    );
    frame.fill(
        &octagon(g.c, outer * 0.965),
        metal_fill(
            g.c,
            outer,
            [
                lerp(case.light, case.mid, 0.35),
                case.mid,
                lerp(case.mid, case.dark, 0.55),
            ],
            false,
        ),
    );
    // Vertical brushing.
    hatch(
        frame,
        g.c,
        outer * 0.89,
        0.0,
        g.case * 0.011,
        0.0,
        g.case * 0.003,
        rgba(Color::BLACK, 0.07),
    );
    // Polished step down to the dial.
    let opening = g.dial * OPENING;
    frame.fill(
        &Path::circle(g.c, opening * 1.045),
        metal_fill(g.c, opening * 1.045, stops, true),
    );
    frame.stroke(
        &Path::circle(g.c, opening * 1.004),
        Stroke::default()
            .with_color(rgba(case.dark, 0.9))
            .with_width(opening * 0.008),
    );

    let ring = (opening * 1.045 + outer * 0.965 * FRAC_PI_8.cos()) / 2.0;
    let size = g.case * 0.034;
    for k in 0..8 {
        let a = FRAC_PI_8 + k as f32 * TAU / 8.0;
        let at = g.polar(ring * 1.035, a);
        let hex = |radius: f32| {
            Path::new(|b| {
                for i in 0..6 {
                    let p = polar(at, radius, a + i as f32 * TAU / 6.0);
                    if i == 0 { b.move_to(p) } else { b.line_to(p) }
                }
                b.close();
            })
        };
        frame.fill(&hex(size * 1.16), rgba(Color::BLACK, 0.35));
        frame.fill(
            &hex(size),
            metal_fill(
                at,
                size,
                [WHITE_GOLD.light, WHITE_GOLD.mid, WHITE_GOLD.bezel],
                false,
            ),
        );
        frame.stroke(
            &Path::line(
                polar(at, size * 0.78, a + FRAC_PI_2),
                polar(at, size * 0.78, a - FRAC_PI_2),
            ),
            Stroke::default()
                .with_color(rgba(case.dark, 0.95))
                .with_width(size * 0.22),
        );
    }
}

/// An applied white-gold baton with a luminous strip.
fn marker(frame: &mut Frame, g: &Geom, radius: f32, angle: f32, len: f32, width: f32) {
    applied_baton(frame, g.c, radius, angle, len, width, WHITE_GOLD);
    frame.stroke(
        &Path::line(
            g.polar(radius - len * 0.36, angle),
            g.polar(radius + len * 0.36, angle),
        ),
        Stroke::default()
            .with_color(LUME)
            .with_width(width * 0.40)
            .with_line_cap(LineCap::Round),
    );
}

/// A round-ended baton hand: white gold around a luminous strip. `lume` is
/// the strip's inset from the hand's edges (0..1); None for shadows.
fn baton(frame: &mut Frame, length: f32, tail: f32, width: f32, color: Color, lume: Option<f32>) {
    let stroke = |c: Color, w: f32| {
        Stroke::default()
            .with_color(c)
            .with_width(w)
            .with_line_cap(LineCap::Round)
    };
    frame.stroke(
        &Path::line(Point::new(0.0, tail), Point::new(0.0, -length)),
        stroke(color, width),
    );
    if let Some(inset) = lume {
        frame.stroke(
            &Path::line(
                Point::new(-width * 0.36, tail),
                Point::new(-width * 0.36, -length),
            ),
            stroke(rgba(Color::WHITE, 0.75), width * 0.14),
        );
        frame.stroke(
            &Path::line(
                Point::new(0.0, -length * 0.30),
                Point::new(0.0, -length * 0.97),
            ),
            stroke(LUME, width * (1.0 - inset)),
        );
    }
}

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let g = Geom::new(frame.size());
    let r = g.dial * OPENING;
    let a = &ctx.angles;
    let metal = ctx.hand_color(WHITE_GOLD.mid);
    let lume = ctx.lume_inset(0.54);

    with_shadow(frame, g.c, r, 0.012, a.hour as f32, metal, |f, c, lit| {
        baton(f, r * 0.50, r * 0.09, r * 0.068, c, lit.then_some(lume))
    });
    with_shadow(frame, g.c, r, 0.018, a.minute as f32, metal, |f, c, lit| {
        baton(f, r * 0.80, r * 0.10, r * 0.056, c, lit.then_some(lume))
    });
    with_shadow(frame, g.c, r, 0.024, a.second as f32, metal, |f, c, _| {
        draw_seconds_hand(f, r, c)
    });
    draw_metal_cap(frame, g.c, r * 0.036, ctx.hand_metal(WHITE_GOLD));
    draw_glare(frame, &Geom { dial: r, ..g });
}
