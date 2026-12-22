//! "Quantième" — an outsize-date watch in a rose-gold case on a solid
//! silver dial:
//!
//! * 12 — outsize date in two windows: a tens cross, blank before the
//!   10th, and a units ring, thrown over in an instant at midnight.
//! * Below centre — off-centre time dial with applied batons, lance hands
//!   and small seconds.
//! * 10 — day/night aperture.
//! * 2  — power reserve of a hand-wound movement wound every morning.

use std::f32::consts::TAU;

use iced::widget::canvas::{Frame, Path, Stroke};
use iced::{Color, Point, Size};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
use crate::complications::{RESERVE_HOURS, outsize_date_step, power_reserve};

const SILVER_CENTER: Color = rgb(0xEE, 0xEC, 0xE6);
const SILVER_EDGE: Color = rgb(0xD3, 0xD0, 0xC8);
const TIME_DIAL: Color = rgb(0xE6, 0xE3, 0xDC);
const PRINT: Color = rgb(0x2C, 0x27, 0x24);

// Dial furniture, in dial radii from the centre.
const TIME_Y: f32 = 0.14;
const TIME_R: f32 = 0.58;
const SECONDS_Y: f32 = TIME_Y + 0.31;
const SECONDS_R: f32 = 0.15;
const DATE_Y: f32 = -0.63;
const SIDE_X: f32 = 0.60;
const SIDE_Y: f32 = -0.36;
const RESERVE_R: f32 = 0.17;
/// Power reserve scale: from empty (left) to full (right), about 12.
const RESERVE_SWEEP: f32 = 1.05;

fn reserve_angle(fraction: f32) -> f32 {
    -RESERVE_SWEEP + 2.0 * RESERVE_SWEEP * fraction
}

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let case = ctx.case_metal(ROSE_GOLD);
    let g = ctx
        .design
        .geom(frame.size())
        .tinted(ctx.dial_tint(SILVER_CENTER));
    let r = g.dial;

    if !ctx.traced {
        ctx.design.draw_case(frame, &g, case);
        radial_disc(
            frame,
            g.c,
            r,
            g.tint.of(SILVER_EDGE),
            g.tint.of(SILVER_CENTER),
        );
    }
    sunburst(frame, g.c, r, &g.tint);
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.008, 0.10);
        subsurface(frame, g.c, r, g.tint.of(SILVER_CENTER), ctx.subsurface);
    }

    draw_time_dial(frame, &g, ctx.furniture_metal(ROSE_GOLD), ctx.print(PRINT));
    draw_outsize_date(frame, &g, case, date_print(ctx).ground);
    draw_reserve_scale(frame, &g, ctx.print(PRINT));
    day_night_aperture(
        frame,
        g.at(-SIDE_X, SIDE_Y),
        r * 0.10,
        ctx.reading.is_day(),
        case.mid,
    );
}

fn draw_time_dial(frame: &mut Frame, g: &Geom, indices: Metal, print: Color) {
    let r = g.dial;
    let c = g.at(0.0, TIME_Y);
    let t = r * TIME_R;
    frame.fill(&Path::circle(c, t), g.tint.of(TIME_DIAL));
    recess_edge(frame, c, t, r, rgba(print, 0.8));
    let thin = Stroke::default()
        .with_color(rgba(print, 0.8))
        .with_width(r * 0.0035);

    // Railway minute track.
    let (inner, outer) = (t * 0.90, t * 0.96);
    frame.stroke(&Path::circle(c, inner), thin);
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        frame.stroke(&Path::line(polar(c, inner, a), polar(c, outer, a)), thin);
    }

    for h in 0..12 {
        let a = h as f32 / 12.0 * TAU;
        if h == 6 {
            continue; // the small seconds
        }
        let (len, w) = if h % 3 == 0 {
            (t * 0.20, t * 0.050)
        } else {
            (t * 0.15, t * 0.040)
        };
        applied_baton(frame, c, t * 0.76, a, len, w, indices);
    }

    label(
        frame,
        "Fuseau",
        g.at(0.0, TIME_Y - 0.24),
        r * 0.10,
        fonts::DIAL_ITALIC,
        print,
    );
    label(
        frame,
        "QUANTIÈME",
        g.at(0.0, TIME_Y - 0.155),
        r * 0.034,
        fonts::DIAL_ROMAN,
        rgba(print, 0.75),
    );

    let sc = g.at(0.0, SECONDS_Y);
    let s = r * SECONDS_R;
    sunk_subdial(
        frame,
        sc,
        s,
        r,
        g.tint.of(rgb(0xDD, 0xDA, 0xD2)),
        rgba(print, 0.5),
    );
    seconds_scale(frame, sc, s, print);
}

/// Two windows side by side in an applied gold frame.
fn draw_outsize_date(frame: &mut Frame, g: &Geom, case: Metal, disc: Color) {
    let r = g.dial;
    let cell = Size::new(r * 0.165, r * 0.215);
    let gap = r * 0.030;
    let center = g.at(0.0, DATE_Y);

    // Applied frame around both windows, with its shadow.
    let fw = cell.width * 2.0 + gap + r * 0.07;
    let fh = cell.height + r * 0.07;
    let tl = Point::new(center.x - fw / 2.0, center.y - fh / 2.0);
    frame.fill_rectangle(
        Point::new(tl.x + r * 0.008, tl.y + r * 0.012),
        Size::new(fw, fh),
        rgba(Color::BLACK, 0.18),
    );
    frame.fill_rectangle(
        tl,
        Size::new(fw, fh),
        metal_fill(center, fw / 2.0, [case.light, case.mid, case.dark], false),
    );
    frame.fill_rectangle(
        Point::new(tl.x + r * 0.012, tl.y + r * 0.012),
        Size::new(fw - r * 0.024, fh - r * 0.024),
        metal_fill(center, fw / 2.0, [case.light, case.mid, case.bezel], true),
    );

    let dx = (cell.width + gap) / 2.0;
    for x in [-dx, dx] {
        date_window(
            frame,
            Point::new(center.x + x, center.y),
            cell,
            case.dark,
            disc,
        );
    }
}

/// Light discs in the gold frame, whatever the dial.
fn date_print(ctx: &Context) -> DatePrint {
    let ground = ground(ctx);
    ctx.light_date(ground.tone(-DATE_Y), ground.case)
}

/// The two discs of the outsize date, each turning on an arbor below its
/// window: on the left the tens cross, its four arms bearing 1 to 3 and a blank, and
/// on the right the units ring, bearing 0 to 9. Each is thrown over in an
/// instant at midnight, and only when its own figure changes: from the
/// 31st to the 1st the units ring stays where it is.
pub fn date_discs(size: Size, ctx: &Context) -> Vec<DateDisc> {
    let g = ctx.design.geom(size);
    let r = g.dial;
    let rd = ctx.reading;
    let cell = Size::new(r * 0.165, r * 0.215);
    let dx = (cell.width + r * 0.030) / 2.0;
    let center = g.at(0.0, DATE_Y);
    let step = outsize_date_step(rd.date, rd.hour, rd.minute, rd.seconds);
    let print = date_print(ctx);
    // `figures` on the disc, printed at `radius` from its arbor, with
    // `zero` standing for its nought.
    let disc = |x: f32, digit: fn(u8) -> u8, figures: u8, radius: f32, zero: &str| {
        let (from, to) = (digit(step.from), digit(step.to));
        let center = Point::new(center.x + x, center.y);
        DateDisc {
            center,
            size: cell,
            // Anticlockwise: the figures cross the window right to left.
            travel: Travel::Turn {
                pivot: Point::new(center.x, center.y + radius),
                step: -TAU / figures as f32,
            },
            print,
            figures: Figures::Serif { size: r * 0.20 },
            // A disc whose figure does not change stays put.
            offset: if from == to { 0.0 } else { step.offset as f32 },
            texts: [from, to, (to + 1) % figures].map(|d| match d {
                0 => zero.to_string(),
                d => d.to_string(),
            }),
            shade: 0.22,
        }
    };
    vec![
        // Before the 10th the tens window is empty.
        disc(-dx, |d| d / 10, 4, cell.width, ""),
        disc(dx, |d| d % 10, 10, cell.width * 1.75, "0"),
    ]
}

fn draw_reserve_scale(frame: &mut Frame, g: &Geom, print: Color) {
    let r = g.dial;
    let c = g.at(SIDE_X, SIDE_Y + 0.07);
    let s = r * RESERVE_R;
    let steps = (RESERVE_HOURS / 12.0) as usize; // a tick every 12 h
    for i in 0..=steps {
        let f = i as f32 / steps as f32;
        let a = reserve_angle(f);
        let major = i == 0 || i == steps;
        frame.stroke(
            &Path::line(
                polar(c, s * if major { 0.72 } else { 0.80 }, a),
                polar(c, s, a),
            ),
            Stroke::default()
                .with_color(print)
                .with_width(r * if major { 0.008 } else { 0.005 }),
        );
    }
    // Arc along the scale, reddened near empty.
    for k in 0..48 {
        let f0 = k as f32 / 48.0;
        let f1 = (k + 1) as f32 / 48.0;
        let color = if f0 < 1.0 / 6.0 {
            rgb(0xA8, 0x1E, 0x2A)
        } else {
            print
        };
        frame.stroke(
            &Path::line(
                polar(c, s, reserve_angle(f0)),
                polar(c, s, reserve_angle(f1)),
            ),
            Stroke::default().with_color(color).with_width(r * 0.004),
        );
    }
    label(
        frame,
        "0",
        polar(c, s * 1.22, reserve_angle(0.0)),
        r * 0.045,
        fonts::DIAL_ROMAN,
        print,
    );
    label(
        frame,
        &format!("{}", RESERVE_HOURS as u32),
        polar(c, s * 1.25, reserve_angle(1.0)),
        r * 0.045,
        fonts::DIAL_ROMAN,
        print,
    );
    label(
        frame,
        "RÉSERVE",
        Point::new(c.x, c.y + s * 0.42),
        r * 0.030,
        fonts::DIAL_ROMAN,
        rgba(print, 0.75),
    );
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the time dial, whose hand rests in the track.
pub const HANDS: Hands = Hands {
    hour: 0.62,
    minute: 0.94,
    track: 0.9,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let hands = ctx.hand_metal(ctx.furniture_metal(ROSE_GOLD));
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let a = &ctx.angles;
    let rd = ctx.reading;

    // A lance's thin shaft gains more than its head.
    let (shaft, head) = (ctx.hand_gain(1.8), ctx.broad());

    // Power reserve hand.
    let pc = g.at(SIDE_X, SIDE_Y + 0.07);
    let s = r * RESERVE_R;
    let reserve = power_reserve(rd.hour, rd.minute, rd.seconds) as f32;
    let hand = Lance {
        length: s * 0.92,
        shaft: s * 0.05 * shaft,
        head: s * 0.14 * head,
        head_len: s * 0.32,
        tail: s * 0.12,
        hub: s * 0.05 * 1.4,
    };
    metal_hand(
        frame,
        ctx.subsurface,
        pc,
        r,
        0.005,
        reserve_angle(reserve),
        hands,
        |f, c, lit| hand.draw(f, c, lit),
    );
    draw_metal_cap(frame, pc, s * 0.10, hands);

    // Small seconds.
    let sc = g.at(0.0, SECONDS_Y);
    let ss = r * SECONDS_R;
    with_shadow(
        frame,
        ctx.subsurface,
        sc,
        r,
        0.006,
        a.second as f32,
        ctx.needle_color(hands.dark, hands),
        |f, c, _| draw_sub_seconds(f, ss, c, ctx.fine()),
    );
    draw_metal_cap(frame, sc, ss * 0.10, hands);

    // Time.
    let tc = g.at(0.0, TIME_Y);
    let t = r * TIME_R;
    let hour = Lance {
        length: t * HANDS.hour,
        shaft: t * 0.034 * shaft,
        head: t * 0.13 * head,
        head_len: t * 0.26,
        tail: t * 0.12,
        hub: t * 0.034 * 1.4,
    };
    let minute = Lance {
        length: t * HANDS.minute,
        shaft: t * 0.028 * shaft,
        head: t * 0.10 * head,
        head_len: t * 0.28,
        tail: t * 0.14,
        hub: t * 0.028 * 1.4,
    };
    metal_hand(
        frame,
        ctx.subsurface,
        tc,
        r,
        0.012,
        a.hour as f32,
        hands,
        |f, c, lit| hour.draw(f, c, lit),
    );
    metal_hand(
        frame,
        ctx.subsurface,
        tc,
        r,
        0.018,
        a.minute as f32,
        hands,
        |f, c, lit| minute.draw(f, c, lit),
    );
    draw_metal_cap(frame, tc, t * 0.05, hands);
    if !ctx.traced {
        draw_sapphire(frame, &g);
    }
}

/// The case and the dial's ground, for the ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(SILVER_CENTER);
    Ground {
        case: ctx.case_metal(ROSE_GOLD),
        edge: tint.of(SILVER_EDGE),
        centre: tint.of(SILVER_CENTER),
        shape: Shape::Round,
    }
}
