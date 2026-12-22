//! "Plongeur" — a professional diver's watch: steel case, a black
//! sixty-minute timing bezel with a luminous pearl at zero, a matte black
//! dial with large luminous dots, batons and a triangle at 12 in white-gold
//! surrounds, broad sword hands, a lollipop seconds hand and a date at 3.

use std::f32::consts::TAU;

use iced::widget::canvas::{Frame, Path, Stroke};
use iced::{Color, Point, Size, Vector};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
use crate::complications::date_disc_offset;

const DIAL_CENTER: Color = rgb(0x1C, 0x1D, 0x21);
const DIAL_EDGE: Color = rgb(0x0A, 0x0B, 0x0D);
const INSERT: Color = rgb(0x12, 0x13, 0x16);
const ENGRAVING: Color = rgb(0xD9, 0xDB, 0xDE);
const LUME: Color = rgb(0xEE, 0xF2, 0xE2);
const PRINT: Color = rgb(0xE8, 0xE8, 0xE6);
const RED: Color = rgb(0xD2, 0x3A, 0x34);

/// Dial opening, in `Geom::dial` radii: the timing bezel takes the rest.
const OPENING: f32 = 0.775;

pub fn draw_dial(frame: &mut Frame, ctx: &Context) {
    let print = ctx.print(PRINT);
    let case = ctx.case_metal(STEEL);
    let g = ctx
        .design
        .geom(frame.size())
        .tinted(ctx.dial_tint(DIAL_CENTER));
    let r = g.dial * OPENING;

    if !ctx.traced {
        ctx.design.draw_case(frame, &g, case);
    }
    draw_bezel(frame, &g, case, ctx.engraving(ENGRAVING), ctx.traced);

    if !ctx.traced {
        radial_disc(frame, g.c, r, g.tint.of(DIAL_EDGE), g.tint.of(DIAL_CENTER));
    }
    sunburst(frame, g.c, r, &g.tint);
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.012, 0.30);
        subsurface(frame, g.c, r, g.tint.of(DIAL_CENTER), ctx.subsurface);
    }

    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let (inner, width) = if i % 5 == 0 {
            (0.915, 0.016)
        } else {
            (0.935, 0.008)
        };
        frame.stroke(
            &Path::line(g.polar(r * inner, a), g.polar(r * 0.975, a)),
            Stroke::default().with_color(print).with_width(r * width),
        );
    }

    // Luminous markers in polished surrounds.
    let at = r * 0.755;
    for h in 0..12 {
        let a = h as f32 / 12.0 * TAU;
        match h {
            0 => {
                let tri = |grow: f32| {
                    Path::new(|b| {
                        b.move_to(g.polar(at - r * (0.105 + grow * 1.6), 0.0));
                        b.line_to(g.polar(at + r * (0.105 + grow), -0.150 - grow * 1.6));
                        b.line_to(g.polar(at + r * (0.105 + grow), 0.150 + grow * 1.6));
                        b.close();
                    })
                };
                frame.fill(&tri(0.016), WHITE_GOLD.mid);
                frame.fill(&tri(0.0), LUME);
            }
            3 => {}
            6 | 9 => {
                for (len, width, color) in [
                    (r * 0.121, r * 0.107, WHITE_GOLD.mid),
                    (r * 0.105, r * 0.075, LUME),
                ] {
                    frame.stroke(
                        &Path::line(g.polar(at - len, a), g.polar(at + len, a)),
                        Stroke::default().with_color(color).with_width(width),
                    );
                }
            }
            _ => {
                frame.fill(&Path::circle(g.polar(at, a), r * 0.074), WHITE_GOLD.mid);
                frame.fill(&Path::circle(g.polar(at, a), r * 0.058), LUME);
            }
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
        "PLONGEUR",
        g.at(0.0, -0.255 * OPENING),
        r * 0.044,
        fonts::DIAL_ROMAN,
        rgba(print, 0.8),
    );
    label(
        frame,
        "300 m",
        g.at(0.0, 0.215 * OPENING),
        r * 0.058,
        fonts::DIAL_ROMAN,
        RED,
    );
    day_night_aperture(
        frame,
        g.at(0.0, 0.40 * OPENING),
        r * 0.080,
        ctx.reading.is_day(),
        case.mid,
    );
    date_window(
        frame,
        g.polar(r * DATE_AT, TAU / 4.0),
        Size::new(r * 0.21, r * 0.16),
        WHITE_GOLD.mid,
        date_print(ctx).ground,
    );
}

/// The window's distance from the centre, in radii of the dial opening.
const DATE_AT: f32 = 0.735;

/// A disc in the dial's black, printed as the dial is.
fn date_print(ctx: &Context) -> DatePrint {
    ctx.matched_date(ground(ctx).tone(DATE_AT), ctx.print(PRINT))
}

/// The date disc behind the window at 3.
pub fn date_discs(size: Size, ctx: &Context) -> Vec<DateDisc> {
    let g = ctx.design.geom(size);
    let r = g.dial * OPENING;
    let rd = ctx.reading;
    vec![DateDisc {
        center: g.polar(r * DATE_AT, TAU / 4.0),
        size: Size::new(r * 0.21, r * 0.16),
        travel: Travel::Slide(Vector::new(0.0, -r * 0.184)),
        print: date_print(ctx),
        figures: Figures::Serif { size: r * 0.135 },
        texts: DateDisc::days(rd.date),
        offset: date_disc_offset(rd.hour, rd.minute, rd.seconds) as f32,
        shade: 0.22,
    }]
}

/// The timing bezel: a black insert engraved with a sixty-minute scale,
/// graduated minute by minute for the first quarter of an hour.
fn draw_bezel(frame: &mut Frame, g: &Geom, case: Metal, engraving: Color, traced: bool) {
    let outer = g.dial;
    let inner = g.dial * OPENING * 1.03;
    let mid = (outer + inner) / 2.0;
    let band = outer - inner;
    // Ray-traced, only the engraving is left to draw.
    if !traced {
        frame.fill(&Path::circle(g.c, outer), INSERT);
        // A soft sheen on the upper left of the insert.
        frame.fill(
            &Path::circle(g.c, outer),
            metal_fill(
                g.c,
                outer,
                [
                    rgba(Color::WHITE, 0.10),
                    rgba(Color::WHITE, 0.0),
                    rgba(Color::BLACK, 0.25),
                ],
                false,
            ),
        );
        feather(frame, &Path::circle(g.c, outer), INSERT);
    }

    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        if i == 0 {
            let tri = Path::new(|b| {
                b.move_to(g.polar(mid - band * 0.34, 0.0));
                b.line_to(g.polar(mid + band * 0.36, -0.095));
                b.line_to(g.polar(mid + band * 0.36, 0.095));
                b.close();
            });
            frame.fill(&tri, engraving);
            let pearl = g.polar(mid + band * 0.085, 0.0);
            frame.fill(
                &Path::circle(pearl, band * 0.186),
                metal_bands(pearl, band * 0.186, WHITE_GOLD, true),
            );
            frame.fill(&Path::circle(pearl, band * 0.15), INSERT);
            radial_disc(frame, pearl, band * 0.124, rgb(0xAF, 0xB5, 0xAC), LUME);
        } else if i % 10 == 0 {
            frame.with_save(|f| {
                let at = g.polar(mid, a);
                f.translate(iced::Vector::new(at.x, at.y));
                f.rotate(a);
                draw_number(
                    f,
                    &i.to_string(),
                    Point::ORIGIN,
                    band * 0.56,
                    0.15,
                    engraving,
                );
            });
        } else if i % 5 == 0 {
            frame.stroke(
                &Path::line(g.polar(mid - band * 0.27, a), g.polar(mid + band * 0.27, a)),
                Stroke::default()
                    .with_color(engraving)
                    .with_width(band * 0.13),
            );
        } else if i < 15 {
            frame.stroke(
                &Path::line(g.polar(mid + band * 0.02, a), g.polar(mid + band * 0.30, a)),
                Stroke::default()
                    .with_color(engraving)
                    .with_width(band * 0.05),
            );
        }
    }

    if traced {
        return;
    }
    // Polished lip between insert and dial.
    frame.fill(
        &Path::circle(g.c, inner),
        metal_bands(g.c, inner, case, true),
    );
    feather(frame, &Path::circle(g.c, inner), rgba(case.dark, 0.5));
    let edge = Path::circle(g.c, g.dial * OPENING * 1.003);
    frame.stroke(
        &edge,
        Stroke::default()
            .with_color(rgba(case.dark, 0.9))
            .with_width((g.dial * 0.006).max(1.2)),
    );
    feather(frame, &edge, rgba(case.dark, 0.7));
}

/// The case, the timing bezel's insert and the dial's ground, for the
/// ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(DIAL_CENTER);
    Ground {
        case: ctx.case_metal(STEEL),
        edge: tint.of(DIAL_EDGE),
        centre: tint.of(DIAL_CENTER),
        shape: Shape::Diver {
            opening: OPENING,
            insert: INSERT,
        },
    }
}

/// A sword hand: a polished blade around a luminous panel.
struct Sword {
    length: f32,
    width: f32,
    tail: f32,
    /// Inset of the luminous panel from the blade's edges, 0..1.
    lume: f32,
}

impl Sword {
    fn outline(&self, inset: f32) -> Path {
        let (l, w) = (self.length, self.width / 2.0 * (1.0 - inset));
        let start = if inset > 0.0 { -l * 0.24 } else { self.tail };
        Path::new(|b| {
            b.move_to(Point::new(-w * 0.62, start));
            b.line_to(Point::new(-w, -l * 0.74));
            b.line_to(Point::new(0.0, -l * (1.0 - inset * 0.16)));
            b.line_to(Point::new(w, -l * 0.74));
            b.line_to(Point::new(w * 0.62, start));
            b.close();
        })
    }

    fn draw(&self, frame: &mut Frame, color: Color, lit: bool) {
        frame.fill(&self.outline(0.0), color);
        frame.fill(&Path::circle(Point::ORIGIN, self.width * 0.55), color);
        if lit {
            frame.fill(&self.outline(self.lume), LUME);
        }
    }
}

/// Seconds hand with a luminous disc near the tip.
fn lollipop(frame: &mut Frame, r: f32, color: Color, lit: bool, k: f32) {
    frame.stroke(
        &Path::line(Point::new(0.0, r * 0.22), Point::new(0.0, -r * 0.92)),
        Stroke::default()
            .with_color(color)
            .with_width(r * 0.012 * k),
    );
    frame.fill(&Path::circle(Point::new(0.0, r * 0.22), r * 0.030), color);
    frame.fill(&Path::circle(Point::new(0.0, -r * 0.62), r * 0.046), color);
    if lit {
        frame.fill(&Path::circle(Point::new(0.0, -r * 0.62), r * 0.031), LUME);
    }
}

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial's opening.
pub const HANDS: Hands = Hands {
    hour: 0.56,
    minute: 0.9,
    track: 0.915,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let g = ctx.design.geom(frame.size());
    let r = g.dial * OPENING;
    let a = &ctx.angles;
    let metal = ctx.hand_color(WHITE_GOLD.mid);
    let lume = ctx.lume_inset(0.42);
    let k = ctx.stout();

    let hour = Sword {
        length: r * HANDS.hour,
        width: r * 0.125 * k,
        tail: r * 0.08,
        lume,
    };
    let minute = Sword {
        length: r * HANDS.minute,
        width: r * 0.095 * k,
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
        metal,
        |f, c, lit| hour.draw(f, c, lit),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.018,
        a.minute as f32,
        metal,
        |f, c, lit| minute.draw(f, c, lit),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.024,
        a.second as f32,
        metal,
        |f, c, lit| lollipop(f, r, c, lit, ctx.hand_gain(2.0)),
    );
    draw_metal_cap(frame, g.c, r * 0.040, ctx.hand_metal(WHITE_GOLD));
    if !ctx.traced {
        draw_sapphire(frame, &Geom { dial: r, ..g });
    }
}
