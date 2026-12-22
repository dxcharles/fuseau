//! "Bauhaus" — a functionalist watch in the manner of the Bauhaus school:
//! slim steel case, galvanised silver-white dial, hairline sans numerals
//! alternating with baton markers, slender blued hands and small seconds
//! at 6. Nothing on the dial that does not tell the time.

use std::f32::consts::TAU;

use iced::widget::canvas::{Frame, LineCap, Path, Stroke};
use iced::{Color, Point};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};

const DIAL_CENTER: Color = rgb(0xF5, 0xF4, 0xEF);
const DIAL_EDGE: Color = rgb(0xE2, 0xE1, 0xDA);
const SUB_BASE: Color = rgb(0xEC, 0xEB, 0xE5);
const PRINT: Color = rgb(0x22, 0x22, 0x26);

const SECONDS_Y: f32 = 0.47;
const SECONDS_R: f32 = 0.19;

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let print = ctx.print(PRINT);
    let case = ctx.case_metal(STEEL);
    let g = ctx
        .design
        .geom(frame.size())
        .tinted(ctx.dial_tint(DIAL_CENTER));
    let r = g.dial;

    if !ctx.traced {
        ctx.design.draw_case(frame, &g, case);
        radial_disc(frame, g.c, r, g.tint.of(DIAL_EDGE), g.tint.of(DIAL_CENTER));
    }
    sunburst(frame, g.c, r, &g.tint);
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.008, 0.10);
        subsurface(frame, g.c, r, g.tint.of(DIAL_CENTER), ctx.subsurface);
    }

    // Minute track: hairlines, a little heavier every five minutes.
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let (inner, width) = if i % 5 == 0 {
            (0.905, 0.008)
        } else {
            (0.925, 0.004)
        };
        frame.stroke(
            &Path::line(g.polar(r * inner, a), g.polar(r * 0.965, a)),
            Stroke::default().with_color(print).with_width(r * width),
        );
    }

    // Even hours in figures, odd hours as batons; 6 gives way to the
    // seconds.
    for h in 1..=12 {
        let a = h as f32 / 12.0 * TAU;
        if h == 6 {
            continue;
        }
        if h % 2 == 0 {
            draw_number(
                frame,
                &h.to_string(),
                g.polar(r * 0.74, a),
                r * 0.155,
                0.062,
                print,
            );
        } else {
            frame.stroke(
                &Path::line(g.polar(r * 0.66, a), g.polar(r * 0.84, a)),
                Stroke::default().with_color(print).with_width(r * 0.011),
            );
        }
    }

    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.33),
        r * 0.105,
        fonts::DIAL_ITALIC,
        print,
    );
    label(
        frame,
        "BAUHAUS",
        g.at(0.0, -0.235),
        r * 0.036,
        fonts::DIAL_ROMAN,
        rgba(print, 0.7),
    );
    day_night_aperture(
        frame,
        g.at(0.0, -0.49),
        r * 0.058,
        ctx.reading.is_day(),
        case.mid,
    );

    let sc = g.at(0.0, SECONDS_Y);
    let s = r * SECONDS_R;
    sunk_subdial(frame, sc, s, r, g.tint.of(SUB_BASE), rgba(print, 0.45));
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let (inner, width) = if i % 10 == 0 {
            (0.70, 0.022)
        } else if i % 5 == 0 {
            (0.78, 0.016)
        } else {
            (0.85, 0.011)
        };
        frame.stroke(
            &Path::line(polar(sc, s * inner, a), polar(sc, s * 0.94, a)),
            Stroke::default().with_color(print).with_width(s * width),
        );
    }
}

/// A slender straight hand with a short counterpoise.
fn baton(
    frame: &mut Frame,
    length: f32,
    tail: f32,
    width: f32,
    color: Color,
    glint: Option<Color>,
) {
    frame.stroke(
        &Path::line(Point::new(0.0, tail), Point::new(0.0, -length)),
        Stroke::default().with_color(color).with_width(width),
    );
    if let Some(glint) = glint {
        // The polished flank of tempered steel.
        frame.stroke(
            &Path::line(
                Point::new(-width * 0.22, tail * 0.6),
                Point::new(-width * 0.22, -length * 0.97),
            ),
            Stroke::default()
                .with_color(rgba(glint, 0.75))
                .with_width(width * 0.28)
                .with_line_cap(LineCap::Round),
        );
    }
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial.
pub const HANDS: Hands = Hands {
    hour: 0.56,
    minute: 0.895,
    track: 0.905,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let (blued, glint) = (ctx.hand_color(BLUED), ctx.hand_glint());
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let a = &ctx.angles;
    // The slender batons gain more than a broad hand would.
    let (k, fine) = (ctx.hand_gain(1.5), ctx.hand_gain(2.2));
    let (hour, minute) = (r * 0.030 * k, r * 0.022 * k);

    let s = r * SECONDS_R;
    let sc = g.at(0.0, SECONDS_Y);
    with_shadow(
        frame,
        ctx.subsurface,
        sc,
        r,
        0.006,
        a.second as f32,
        blued,
        |f, c, _| {
            baton(f, s * 0.88, s * 0.24, s * 0.045 * fine, c, None);
            f.fill(&Path::circle(Point::ORIGIN, s * 0.085), c);
        },
    );

    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.010,
        a.hour as f32,
        blued,
        |f, c, lit| baton(f, r * HANDS.hour, r * 0.10, hour, c, lit.then_some(glint)),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.016,
        a.minute as f32,
        blued,
        |f, c, lit| {
            baton(
                f,
                r * HANDS.minute,
                r * 0.12,
                minute,
                c,
                lit.then_some(glint),
            )
        },
    );
    ctx.hand_cap(frame, g.c, r * 0.032);
    if !ctx.traced {
        draw_sapphire(frame, &g);
    }
}

/// The case and the dial's ground, for the ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(DIAL_CENTER);
    Ground {
        case: ctx.case_metal(STEEL),
        edge: tint.of(DIAL_EDGE),
        centre: tint.of(DIAL_CENTER),
        shape: Shape::Round,
    }
}
