//! "Émail" — a white grand-feu enamel dial in the classical
//! tradition: flowing italic numerals, a star minute track, blued-steel pomme
//! hands, a date window at 3 and a rose-gold case.

use std::f32::consts::TAU;

use iced::widget::canvas::Frame;
use iced::{Color, Point, Size, Vector};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
use crate::complications::date_disc_offset;

const ENAMEL_CENTER: Color = rgb(0xFB, 0xF9, 0xF3);
const ENAMEL_EDGE: Color = rgb(0xEC, 0xE7, 0xDB);

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let ink = ctx.print(INK);
    let case = ctx.case_metal(ROSE_GOLD);
    let g = ctx
        .design
        .geom(frame.size())
        .tinted(ctx.dial_tint(ENAMEL_CENTER));
    let r = g.dial;

    if !ctx.traced {
        ctx.design.draw_case(frame, &g, case);
        radial_disc(
            frame,
            g.c,
            r,
            g.tint.of(ENAMEL_EDGE),
            g.tint.of(ENAMEL_CENTER),
        );
    }
    sunburst(frame, g.c, r, &g.tint);
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.008, 0.10);
        subsurface(frame, g.c, r, g.tint.of(ENAMEL_CENTER), ctx.subsurface);
    }

    draw_minute_track(frame, &g, ink);
    for n in 1..=12 {
        let a = n as f32 / 12.0 * TAU;
        // Wide numerals sit slightly further in so they clear the track.
        let radius = if n >= 10 { r * 0.735 } else { r * 0.755 };
        label(
            frame,
            &n.to_string(),
            g.polar(radius, a),
            r * 0.19,
            fonts::DIAL_ITALIC,
            ink,
        );
    }

    label(
        frame,
        "Fuseau",
        g.at(0.0, -0.40),
        r * 0.15,
        fonts::DIAL_ITALIC,
        ink,
    );
    label(
        frame,
        "ÉMAIL GRAND FEU",
        g.at(0.0, -0.28),
        r * 0.048,
        fonts::DIAL_ROMAN,
        rgba(ink, 0.75),
    );

    draw_date_window(frame, &g, date_print(ctx).ground);
    draw_day_night(frame, &g, ctx.reading.is_day(), case);
}

fn draw_minute_track(frame: &mut Frame, g: &Geom, ink: Color) {
    let r = g.dial;
    let track = r * 0.915;
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        if i % 15 == 0 {
            frame.fill(&diamond(g.c, track, a, r * 0.050, r * 0.024), ink);
        } else if i % 5 == 0 {
            frame.fill(&star(g.polar(track, a), r * 0.020, a), ink);
        } else {
            frame.fill(&star(g.polar(track, a), r * 0.012, a), rgba(ink, 0.85));
        }
    }
}

const DATE_SIZE: (f32, f32) = (0.17, 0.13);
/// The window's distance from the centre, in dial radii.
const DATE_AT: f32 = 0.50;

fn draw_date_window(frame: &mut Frame, g: &Geom, disc: Color) {
    let r = g.dial;
    let size = Size::new(r * DATE_SIZE.0, r * DATE_SIZE.1);
    let center = g.polar(r * DATE_AT, TAU / 4.0);
    let top_left = Point::new(center.x - size.width / 2.0, center.y - size.height / 2.0);

    let pad = r * 0.012;
    frame.fill_rectangle(
        Point::new(top_left.x - pad, top_left.y - pad),
        Size::new(size.width + 2.0 * pad, size.height + 2.0 * pad),
        rgb(0xB8, 0xB0, 0xA2),
    );
    frame.fill_rectangle(top_left, size, disc);
}

/// A light disc in the enamel's own tone.
fn date_print(ctx: &Context) -> DatePrint {
    let ground = ground(ctx);
    ctx.light_date(ground.tone(DATE_AT), ground.case)
}

/// The date disc behind the window at 3.
pub fn date_discs(size: Size, ctx: &Context) -> Vec<DateDisc> {
    let g = ctx.design.geom(size);
    let r = g.dial;
    let rd = ctx.reading;
    vec![DateDisc {
        center: g.polar(r * DATE_AT, TAU / 4.0),
        size: Size::new(r * DATE_SIZE.0, r * DATE_SIZE.1),
        travel: Travel::Slide(Vector::new(0.0, -r * 0.15)),
        print: date_print(ctx),
        figures: Figures::Serif { size: r * 0.11 },
        texts: DateDisc::days(rd.date),
        offset: date_disc_offset(rd.hour, rd.minute, rd.seconds) as f32,
        shade: 0.22,
    }]
}

/// Small aperture above 6 o'clock: sun by day, moon and stars by night.
fn draw_day_night(frame: &mut Frame, g: &Geom, is_day: bool, case: Metal) {
    let r = g.dial;
    day_night_aperture(frame, g.at(0.0, 0.40), r * 0.075, is_day, case.mid);
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial.
pub const HANDS: Hands = Hands {
    hour: 0.6,
    minute: 0.885,
    track: 0.89,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let blued = ctx.hand_color(BLUED);
    let g = ctx.design.geom(frame.size());
    let r = g.dial;
    let a = &ctx.angles;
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
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.024,
        a.second as f32,
        blued,
        |f, c, _| draw_seconds_hand(f, r, c, ctx.fine()),
    );
    ctx.hand_cap(frame, g.c, r * 0.036);
    if !ctx.traced {
        draw_sapphire(frame, &g);
    }
}

/// The case and the dial's ground, for the ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(ENAMEL_CENTER);
    Ground {
        case: ctx.case_metal(ROSE_GOLD),
        edge: tint.of(ENAMEL_EDGE),
        centre: tint.of(ENAMEL_CENTER),
        shape: Shape::Round,
    }
}
