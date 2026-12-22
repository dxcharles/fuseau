//! "Nuit" — a dark dress watch: white-gold case, deep blue aventurine dial
//! flecked like a night sky, applied white-gold indices, leaf hands and a
//! day/night aperture above 6.

use std::f32::consts::TAU;

use iced::widget::canvas::{Frame, Path};
use iced::{Color, Point};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};

const NIGHT_CENTER: Color = rgb(0x1A, 0x2A, 0x66);
const NIGHT_EDGE: Color = rgb(0x06, 0x0A, 0x22);
const PRINT: Color = rgb(0xDD, 0xE2, 0xEC);
const FLECK_WARM: Color = rgb(0xFF, 0xE9, 0xC4);
const FLECK_COLD: Color = rgb(0xD6, 0xE4, 0xFF);

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let print = ctx.print(PRINT);
    let case = ctx.case_metal(WHITE_GOLD);
    let indices = ctx.furniture_metal(WHITE_GOLD);
    let g = ctx.design.geom(frame.size());
    let r = g.dial;

    if !ctx.traced {
        ctx.design.draw_case(frame, &g, case);
        radial_disc(frame, g.c, r, NIGHT_EDGE, NIGHT_CENTER);
    }
    draw_aventurine(frame, &g);
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.010, 0.35);
        subsurface(frame, g.c, r, NIGHT_CENTER, ctx.subsurface);
    }

    // Printed dot minute track.
    for i in 0..60 {
        if i % 5 != 0 {
            let a = i as f32 / 60.0 * TAU;
            frame.fill(
                &Path::circle(g.polar(r * 0.935, a), r * 0.0065),
                rgba(print, 0.8),
            );
        }
    }

    for h in 0..12 {
        let a = h as f32 / 12.0 * TAU;
        match h {
            0 => {
                for side in [-1.0, 1.0] {
                    applied_baton(
                        frame,
                        g.c,
                        r * 0.82,
                        a + side * 0.032,
                        r * 0.15,
                        r * 0.032,
                        indices,
                    );
                }
            }
            3 | 6 | 9 => applied_baton(frame, g.c, r * 0.83, a, r * 0.15, r * 0.036, indices),
            _ => applied_dot(frame, g.polar(r * 0.85, a), r * 0.030, indices),
        }
    }

    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.38),
        r * 0.13,
        fonts::DIAL_ITALIC,
        print,
    );
    label(
        frame,
        "NUIT",
        g.at(0.0, -0.27),
        r * 0.042,
        fonts::DIAL_ROMAN,
        rgba(print, 0.75),
    );
    day_night_aperture(
        frame,
        g.at(0.0, 0.42),
        r * 0.085,
        ctx.reading.is_day(),
        case.mid,
    );
}

/// Copper-oxide flecks in blue glass: deterministic, so every redraw of the
/// dial shows the same sky.
fn draw_aventurine(frame: &mut Frame, g: &Geom) {
    let r = g.dial;
    let mut seed: u32 = 0x9E37_79B9;
    let mut next = || {
        // xorshift32
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for i in 0..900 {
        // Uniform over the disc.
        let rad = r * 0.97 * next().sqrt();
        let a = next() * TAU;
        let size = r * (0.0018 + 0.0045 * next().powi(3));
        let alpha = 0.25 + 0.7 * next();
        let color = if next() < 0.6 { FLECK_WARM } else { FLECK_COLD };
        let p: Point = g.polar(rad, a);
        frame.fill(&Path::circle(p, size), rgba(color, alpha));
        // A few catch the light.
        if i % 45 == 0 {
            frame.fill(&star(p, size * 4.5, 0.0), rgba(color, alpha * 0.8));
        }
    }
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial.
pub const HANDS: Hands = Hands {
    hour: 0.56,
    minute: 0.915,
    track: 0.9285,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let hands = ctx.hand_metal(ctx.furniture_metal(WHITE_GOLD));
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let a = &ctx.angles;

    let hour = Leaf {
        length: r * HANDS.hour,
        width: r * 0.070 * ctx.broad(),
        tail: r * 0.06,
    };
    let minute = Leaf {
        length: r * HANDS.minute,
        width: r * 0.056 * ctx.broad(),
        tail: r * 0.07,
    };
    metal_hand(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.012,
        a.hour as f32,
        hands,
        |f, c, lit| hour.draw(f, c, lit),
    );
    metal_hand(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.018,
        a.minute as f32,
        hands,
        |f, c, lit| minute.draw(f, c, lit),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.024,
        a.second as f32,
        hands.mid,
        |f, c, _| draw_seconds_hand(f, r, c, ctx.fine()),
    );
    draw_metal_cap(frame, g.c, r * 0.030, hands);
    if !ctx.traced {
        draw_sapphire(frame, &g);
    }
}

/// The case and the dial's ground, for the ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    Ground {
        case: ctx.case_metal(WHITE_GOLD),
        edge: NIGHT_EDGE,
        centre: NIGHT_CENTER,
        shape: Shape::Round,
    }
}
