//! "Aviateur" — a large pilot's watch in the observation-watch tradition:
//! satin steel case, polished bevel and optional conical crown, matte black dial, a
//! triangle flanked by two dots at 12, bold luminous numerals, propeller
//! hands, an eight-day power reserve at 3, day/night at 9 and a date at 6
//! whose disc creeps through the evening and snaps over at midnight.
//!
//! The numerals are drawn as geometric strokes rather than set in a font:
//! the bundled faces are serif, and a cockpit dial wants plain sans figures.

use std::f32::consts::TAU;

use iced::widget::canvas::{Frame, Path, Stroke};
use iced::{Color, Point, Size, Vector};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
use crate::complications::{date_disc_offset, eight_day_reserve};

const DIAL_CENTER: Color = rgb(0x1E, 0x1F, 0x23);
const DIAL_EDGE: Color = rgb(0x0B, 0x0C, 0x0E);
const LUME: Color = rgb(0xF1, 0xEC, 0xDB);
const PRINT: Color = rgb(0xE8, 0xE8, 0xE6);
const HAND: Color = rgb(0x30, 0x34, 0x3B);
const RED: Color = rgb(0xC0, 0x28, 0x2A);

// Dial furniture, in dial radii from the centre.
const RESERVE_X: f32 = 0.36;
const RESERVE_R: f32 = 0.19;
const DATE_Y: f32 = 0.40;
const NUMERALS_R: f32 = 0.73;
/// Power-reserve scale: 270° from empty (lower left) to full (lower right).
const RESERVE_SWEEP: f32 = 0.75 * TAU;

fn reserve_angle(fraction: f32) -> f32 {
    -RESERVE_SWEEP / 2.0 + RESERVE_SWEEP * fraction
}

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let (print, lume) = (ctx.print(PRINT), ctx.print(LUME));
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
        inner_shadow(frame, g.c, r, r * 0.010, 0.30);
        subsurface(frame, g.c, r, g.tint.of(DIAL_CENTER), ctx.subsurface);
    }

    // Minute track.
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let (inner, width) = if i % 5 == 0 {
            (0.875, 0.016)
        } else {
            (0.915, 0.007)
        };
        if i == 0 {
            continue; // the triangle
        }
        frame.stroke(
            &Path::line(g.polar(r * inner, a), g.polar(r * 0.965, a)),
            Stroke::default().with_color(print).with_width(r * width),
        );
    }

    // Index triangle and its two dots: the orientation mark at 12.
    let tri = Path::new(|b| {
        b.move_to(g.polar(r * 0.72, 0.0));
        b.line_to(g.polar(r * 0.93, -0.085));
        b.line_to(g.polar(r * 0.93, 0.085));
        b.close();
    });
    frame.fill(&tri, lume);
    for side in [-1.0, 1.0] {
        frame.fill(
            &Path::circle(g.polar(r * 0.90, side * 0.16), r * 0.022),
            lume,
        );
    }

    for n in 1..12 {
        let a = n as f32 / 12.0 * TAU;
        draw_number(
            frame,
            &n.to_string(),
            g.polar(r * NUMERALS_R, a),
            r * 0.15,
            0.14,
            lume,
        );
    }

    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.42),
        r * 0.10,
        fonts::DIAL_ITALIC,
        print,
    );
    label(
        frame,
        "AVIATEUR",
        g.at(0.0, -0.33),
        r * 0.036,
        fonts::DIAL_ROMAN,
        rgba(print, 0.7),
    );

    draw_reserve_scale(frame, &g, print);
    day_night_aperture(
        frame,
        g.at(-RESERVE_X, 0.0),
        r * 0.085,
        ctx.reading.is_day(),
        case.mid,
    );
    draw_date_aperture(frame, &g, date_print(ctx, &g).ground);
}

fn draw_reserve_scale(frame: &mut Frame, g: &Geom, print: Color) {
    let r = g.dial;
    let c = g.at(RESERVE_X, 0.0);
    let s = r * RESERVE_R;
    sunk_subdial(
        frame,
        c,
        s,
        r,
        g.tint.of(rgb(0x16, 0x17, 0x1A)),
        rgba(print, 0.35),
    );
    const DAYS: usize = 8;
    for d in 0..=DAYS {
        let a = reserve_angle(d as f32 / DAYS as f32);
        let color = if d == 0 { RED } else { print };
        frame.stroke(
            &Path::line(polar(c, s * 0.78, a), polar(c, s * 0.94, a)),
            Stroke::default().with_color(color).with_width(s * 0.05),
        );
        if d % 2 == 0 {
            draw_number(
                frame,
                &d.to_string(),
                polar(c, s * 0.54, a),
                s * 0.22,
                0.14,
                print,
            );
        }
    }
    // Red quarter-day band before empty.
    let red = Path::new(|b| {
        let steps = 8;
        for k in 0..=steps {
            let f = k as f32 / steps as f32 / DAYS as f32;
            let p = polar(c, s * 0.86, reserve_angle(f));
            if k == 0 { b.move_to(p) } else { b.line_to(p) }
        }
    });
    frame.stroke(&red, Stroke::default().with_color(RED).with_width(s * 0.10));
    label(
        frame,
        "JOURS",
        Point::new(c.x, c.y + s * 0.62),
        s * 0.15,
        fonts::DIAL_ROMAN,
        rgba(print, 0.75),
    );
}

const DATE_SIZE: (f32, f32) = (0.156, 0.112);
const DATE_DISC: Color = rgb(0x12, 0x13, 0x15);

/// The date at 6: an aperture cut through the dial with chamfered edges,
/// over a matte date disc a shade off the dial's.
fn draw_date_aperture(frame: &mut Frame, g: &Geom, disc: Color) {
    let r = g.dial;
    let center = g.at(0.0, DATE_Y);
    let (hw, hh) = (r * DATE_SIZE.0 / 2.0, r * DATE_SIZE.1 / 2.0);
    let chamfer = r * 0.013;
    // Chamfered edges of the cut: those under the top and left turn from
    // the light, those along the bottom and right catch it.
    let corner = |sx: f32, sy: f32, grow: f32| {
        Point::new(center.x + sx * (hw + grow), center.y + sy * (hh + grow))
    };
    let facet = |from: (f32, f32), to: (f32, f32)| {
        Path::new(|b| {
            b.move_to(corner(from.0, from.1, chamfer));
            b.line_to(corner(to.0, to.1, chamfer));
            b.line_to(corner(to.0, to.1, 0.0));
            b.line_to(corner(from.0, from.1, 0.0));
            b.close();
        })
    };
    for (path, color) in [
        (facet((-1.0, -1.0), (1.0, -1.0)), rgb(0x04, 0x04, 0x05)),
        (facet((-1.0, -1.0), (-1.0, 1.0)), rgb(0x09, 0x09, 0x0B)),
        (facet((1.0, -1.0), (1.0, 1.0)), rgb(0x3A, 0x3C, 0x42)),
        (facet((-1.0, 1.0), (1.0, 1.0)), rgb(0x4E, 0x51, 0x58)),
    ] {
        frame.fill(&path, color);
    }
    frame.fill_rectangle(corner(-1.0, -1.0, 0.0), Size::new(2.0 * hw, 2.0 * hh), disc);
}

/// A disc in the dial's colour, printed as the dial is: white figures on
/// black, as the face was designed.
fn date_print(ctx: &Context, g: &Geom) -> DatePrint {
    ctx.matched_date(g.tint.of(DATE_DISC), ctx.print(PRINT))
}

/// The date disc behind the aperture at 6. Under a window at 6 the disc's
/// rim moves from left to right.
pub fn date_discs(size: Size, ctx: &Context) -> Vec<DateDisc> {
    let g = ctx.design.geom(size).tinted(ctx.dial_tint(DIAL_CENTER));
    let r = g.dial;
    let rd = ctx.reading;
    vec![DateDisc {
        center: g.at(0.0, DATE_Y),
        size: Size::new(r * DATE_SIZE.0, r * DATE_SIZE.1),
        travel: Travel::Slide(Vector::new(r * 0.15, 0.0)),
        print: date_print(ctx, &g),
        figures: Figures::Sans {
            height: r * 0.068,
            weight: 0.14,
        },
        texts: DateDisc::days(rd.date),
        offset: date_disc_offset(rd.hour, rd.minute, rd.seconds) as f32,
        shade: 0.55,
    }]
}

// ------------------------------------------------------------------ hands

/// A propeller hand: narrow neck, broad luminous blade, pointed tip.
/// Drawn pointing up (−y) around the origin.
struct Propeller {
    length: f32,
    width: f32,
    tail: f32,
    /// Inset of the luminous panel from the blade's edges, 0..1.
    lume: f32,
}

impl Propeller {
    fn outline(&self, inset: f32) -> Path {
        let (l, w) = (self.length, self.width / 2.0);
        let k = 1.0 - inset;
        Path::new(|b| {
            let start = if inset > 0.0 { -l * 0.20 } else { self.tail };
            let neck = w * 0.30 * k;
            b.move_to(Point::new(-neck, start));
            b.line_to(Point::new(-neck, -l * 0.18));
            b.line_to(Point::new(-w * k, -l * 0.60));
            b.line_to(Point::new(0.0, -l * (1.0 - inset * 0.12)));
            b.line_to(Point::new(w * k, -l * 0.60));
            b.line_to(Point::new(neck, -l * 0.18));
            b.line_to(Point::new(neck, start));
            b.close();
        })
    }

    fn draw(&self, frame: &mut Frame, color: Color, lit: bool) {
        frame.fill(&self.outline(0.0), color);
        frame.fill(&Path::circle(Point::ORIGIN, self.width * 0.28), color);
        if lit {
            frame.fill(&self.outline(self.lume), LUME);
        }
    }
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial.
pub const HANDS: Hands = Hands {
    hour: 0.54,
    minute: 0.86,
    track: 0.875,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let cap = ctx.hand_metal(ctx.furniture_metal(STEEL));
    let hand = ctx.hand_color(HAND);
    let lume = ctx.lume_inset(0.38);
    let k = ctx.stout();
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let a = &ctx.angles;
    let rd = ctx.reading;

    // Power reserve.
    let pc = g.at(RESERVE_X, 0.0);
    let s = r * RESERVE_R;
    let reserve = eight_day_reserve(rd.date, rd.hour, rd.minute, rd.seconds) as f32;
    let small = Propeller {
        length: s * 0.80,
        width: s * 0.16 * ctx.broad(),
        tail: s * 0.15,
        lume,
    };
    with_shadow(
        frame,
        ctx.subsurface,
        pc,
        r,
        0.005,
        reserve_angle(reserve),
        hand,
        |f, c, lit| small.draw(f, c, lit),
    );
    draw_metal_cap(frame, pc, s * 0.09, cap);

    let hour = Propeller {
        length: r * HANDS.hour,
        width: r * 0.105 * k,
        tail: r * 0.08,
        lume,
    };
    let minute = Propeller {
        length: r * HANDS.minute,
        width: r * 0.085 * k,
        tail: r * 0.10,
        lume,
    };
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.012,
        a.hour as f32,
        hand,
        |f, c, lit| hour.draw(f, c, lit),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.018,
        a.minute as f32,
        hand,
        |f, c, lit| minute.draw(f, c, lit),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.024,
        a.second as f32,
        ctx.hand_color(LUME),
        |f, c, _| draw_seconds_hand(f, r, c, ctx.fine()),
    );
    draw_metal_cap(frame, g.c, r * 0.034, cap);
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
