//! "Opaline" — a plain dress watch: yellow-gold case, silvered opaline dial,
//! applied faceted gold batons, dauphine hands and small seconds at 6.
//! The day/night aperture sits under 12.

use std::f32::consts::TAU;

use iced::Color;
use iced::widget::canvas::{Frame, Path, Stroke};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};

const OPALINE_CENTER: Color = rgb(0xF6, 0xF2, 0xE9);
const OPALINE_EDGE: Color = rgb(0xDF, 0xD9, 0xCB);
const SUB_BASE: Color = rgb(0xEA, 0xE5, 0xD8);
const PRINT: Color = rgb(0x3A, 0x33, 0x2A);

const SECONDS_Y: f32 = 0.46;
const SECONDS_R: f32 = 0.21;

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let print = ctx.print(PRINT);
    let case = ctx.case_metal(YELLOW_GOLD);
    let indices = ctx.furniture_metal(YELLOW_GOLD);
    let g = ctx
        .design
        .geom(frame.size())
        .tinted(ctx.dial_tint(OPALINE_CENTER));
    let r = g.dial;

    if !ctx.traced {
        ctx.design.draw_case(frame, &g, case);
        radial_disc(
            frame,
            g.c,
            r,
            g.tint.of(OPALINE_EDGE),
            g.tint.of(OPALINE_CENTER),
        );
    }
    sunburst(frame, g.c, r, &g.tint);
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.008, 0.10);
        subsurface(frame, g.c, r, g.tint.of(OPALINE_CENTER), ctx.subsurface);
    }

    // Printed minute track: fine ticks between two rings.
    let (inner, outer) = (r * 0.925, r * 0.965);
    let thin = Stroke::default()
        .with_color(rgba(print, 0.75))
        .with_width(r * 0.0035);
    frame.stroke(&Path::circle(g.c, inner), thin);
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        if i % 5 != 0 {
            frame.stroke(&Path::line(g.polar(inner, a), g.polar(outer, a)), thin);
        }
    }

    // Applied batons, doubled at 12; the 6 gives way to the subdial.
    for h in 0..12 {
        let a = h as f32 / 12.0 * TAU;
        let (len, w) = if h % 3 == 0 {
            (r * 0.17, r * 0.040)
        } else {
            (r * 0.13, r * 0.032)
        };
        match h {
            0 => {
                for side in [-1.0, 1.0] {
                    let da = side * 0.034;
                    applied_baton(frame, g.c, r * 0.81, a + da, len, w * 0.85, indices);
                }
            }
            6 => {}
            _ => applied_baton(frame, g.c, r * 0.83, a, len, w, indices),
        }
    }

    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.36),
        r * 0.12,
        fonts::DIAL_ITALIC,
        print,
    );
    label(
        frame,
        "OPALINE",
        g.at(0.0, -0.26),
        r * 0.040,
        fonts::DIAL_ROMAN,
        rgba(print, 0.75),
    );
    day_night_aperture(
        frame,
        g.at(0.0, -0.56),
        r * 0.065,
        ctx.reading.is_day(),
        case.mid,
    );

    let sc = g.at(0.0, SECONDS_Y);
    let s = r * SECONDS_R;
    sunk_subdial(frame, sc, s, r, g.tint.of(SUB_BASE), rgba(print, 0.5));
    seconds_scale(frame, sc, s, print);
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial.
pub const HANDS: Hands = Hands {
    hour: 0.58,
    minute: 0.9,
    track: 0.925,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let hands = ctx.hand_metal(ctx.furniture_metal(YELLOW_GOLD));
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let a = &ctx.angles;

    let s = r * SECONDS_R;
    let sc = g.at(0.0, SECONDS_Y);
    with_shadow(
        frame,
        ctx.subsurface,
        sc,
        r,
        0.006,
        a.second as f32,
        ctx.needle_color(hands.dark, hands),
        |f, c, _| draw_sub_seconds(f, s, c, ctx.fine()),
    );
    draw_metal_cap(frame, sc, s * 0.09, hands);

    let hour = Dauphine {
        length: r * HANDS.hour,
        width: r * 0.062 * ctx.broad(),
        tail: r * 0.08,
    };
    let minute = Dauphine {
        length: r * HANDS.minute,
        width: r * 0.052 * ctx.broad(),
        tail: r * 0.10,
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
    draw_metal_cap(frame, g.c, r * 0.030, hands);
    if !ctx.traced {
        draw_sapphire(frame, &g);
    }
}

/// The case and the dial's ground, for the ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(OPALINE_CENTER);
    Ground {
        case: ctx.case_metal(YELLOW_GOLD),
        edge: tint.of(OPALINE_EDGE),
        centre: tint.of(OPALINE_CENTER),
        shape: Shape::Round,
    }
}
