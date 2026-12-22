//! "Octogone" — a 1970s luxury sports watch: brushed steel, an octagonal
//! bezel held by eight white-gold screws, a blue dial embossed with a grid
//! of small squares ("tapisserie"), applied baton markers, luminous baton
//! hands, centre seconds and a date at 3.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_8, TAU};

use iced::widget::canvas::{Frame, LineCap, Path, Stroke, Style, gradient};
use iced::{Color, Point, Size, Vector};

use super::common::*;
use super::face::Context;
use super::fonts;
use super::traced::{Ground, Shape};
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
    let g = ctx
        .design
        .geom(frame.size())
        .tinted(ctx.dial_tint(BLUE_CENTER));
    let r = g.dial * OPENING;

    if !ctx.traced {
        draw_body(frame, &g, case);
    }
    draw_bezel(frame, &g, case, ctx.traced);

    // Dial: the embossed centre inside a plain flange for the minutes.
    if !ctx.traced {
        radial_disc(frame, g.c, r, g.tint.of(BLUE_EDGE), g.tint.of(BLUE_CENTER));
    }
    sunburst(frame, g.c, r, &g.tint);
    if !ctx.traced {
        subsurface(frame, g.c, r, g.tint.of(BLUE_CENTER), ctx.subsurface);
    }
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
    if !ctx.traced {
        inner_shadow(frame, g.c, r, r * 0.012, 0.35);
    }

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
        g.polar(r * DATE_AT, TAU / 4.0),
        Size::new(r * 0.20, r * 0.15),
        WHITE_GOLD.mid,
        date_print(ctx).ground,
    );
}

/// The window's distance from the centre, in radii of the dial opening.
const DATE_AT: f32 = 0.72;

/// A disc in the dial's blue, printed as the dial is.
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
        size: Size::new(r * 0.20, r * 0.15),
        travel: Travel::Slide(Vector::new(0.0, -r * 0.172)),
        print: date_print(ctx),
        figures: Figures::Serif { size: r * 0.125 },
        texts: DateDisc::days(rd.date),
        offset: date_disc_offset(rd.hour, rd.minute, rd.seconds) as f32,
        shade: 0.22,
    }]
}

/// The case, in `Geom::case` radii to its corners: an octagon a little
/// wider than the bezel, so that its facets show all round it.
const BODY: f32 = 1.045;

/// The hexagonal crown in profile. Its collar seats on the three o'clock
/// flat of the case, just outside the polished bezel.
pub(super) fn draw_crown(frame: &mut Frame, g: &Geom, metal: Metal) {
    let r = g.case;
    let seat = g.c.x + r * BODY * FRAC_PI_8.cos();
    let at = |x: f32, y: f32| Point::new(seat + r * x, g.c.y + r * y);
    let shadow = lerp(metal.dark, Color::BLACK, 0.52);
    let shine = metal.glint(0.46 * metal.polish);

    // A narrow gasket separates the cylindrical collar from the flats.
    frame.fill_rectangle(at(-0.004, -0.084), Size::new(r * 0.026, r * 0.168), shadow);
    frame.fill_rectangle(
        at(-0.003, -0.080),
        Size::new(r * 0.016, r * 0.160),
        gradient::Linear::new(at(0., -0.080), at(0., 0.080))
            .add_stop(0., metal.dark)
            .add_stop(0.24, shine)
            .add_stop(0.50, metal.mid)
            .add_stop(0.85, shadow)
            .add_stop(1., metal.mid),
    );

    // Three visible faces of a hexagon, with a narrow polished break
    // between them. The end bevel follows the same flats at a smaller radius.
    let section = |left: f32, right: f32, h: f32| {
        Path::new(|b| {
            b.move_to(at(left, -h * 0.88));
            b.line_to(at(left + 0.010, -h));
            b.line_to(at(right - 0.012, -h));
            b.line_to(at(right, -h * 0.86));
            b.line_to(at(right, h * 0.86));
            b.line_to(at(right - 0.012, h));
            b.line_to(at(left + 0.010, h));
            b.line_to(at(left, h * 0.88));
            b.close();
        })
    };
    let h = 0.125;
    let outline = section(0.018, 0.096, h);
    let across = gradient::Linear::new(at(0., -h), at(0., h));
    frame.fill(
        &outline,
        across
            .add_stop(0., shine)
            .add_stop(0.24, metal.mid)
            .add_stop(0.28, shadow)
            .add_stop(0.68, metal.mid)
            .add_stop(0.73, shine)
            .add_stop(0.8, metal.bezel)
            .add_stop(1., shadow),
    );
    frame.fill(
        &section(0.023, 0.085, h * 0.965),
        across
            .add_stop(0., metal.mid)
            .add_stop(0.22, metal.light)
            .add_stop(0.25, shine)
            .add_stop(0.28, lerp(metal.light, metal.mid, 0.6))
            .add_stop(0.71, lerp(metal.mid, metal.bezel, 0.58))
            .add_stop(0.75, metal.light)
            .add_stop(0.78, lerp(shadow, metal.dark, 0.58))
            .add_stop(1., lerp(metal.dark, metal.mid, 0.28)),
    );
    // Follow the brushing on the bezel. Let the satin gradient stand
    // alone when the tool marks would fall less than two pixels apart.
    if r * 0.011 >= 2. {
        for i in 0..5 {
            let x = 0.031 + i as f32 * 0.011;
            frame.stroke(
                &Path::line(at(x, -0.053), at(x, 0.052)),
                Stroke::default()
                    .with_color(rgba(shadow, 0.12))
                    .with_width(r * 0.003),
            );
        }
    }
    frame.stroke(
        &outline,
        Stroke::default()
            .with_color(rgba(shadow, 0.8))
            .with_width(r * 0.004),
    );
}

/// The case under the bezel: eight brushed facets with a polished chamfer
/// along their outer edge, and the shadow the watch casts.
fn draw_body(frame: &mut Frame, g: &Geom, case: Metal) {
    let outer = g.case * BODY;
    for i in 0..10 {
        let t = i as f32 / 10.0;
        frame.fill(
            &octagon(
                Point::new(g.c.x + g.case * 0.012, g.c.y + g.case * 0.030),
                outer * (1.0 + 0.04 * t),
            ),
            rgba(Color::BLACK, 0.06 * (1.0 - t)),
        );
    }
    frame.fill(&octagon(g.c, outer), metal_bands(g.c, outer, case, false));
    // The chamfer catches the lamp on the lit side and loses it on the
    // other; a polished one shows it brighter.
    let chamfer = g.case * 0.018;
    let lit = gradient::Linear::new(
        Point::new(g.c.x - outer * 0.7, g.c.y - outer * 0.7),
        Point::new(g.c.x + outer * 0.7, g.c.y + outer * 0.7),
    )
    .add_stop(
        0.0,
        rgba(case.glint(0.4 * case.polish), 0.45 + 0.30 * case.polish),
    )
    .add_stop(0.45, rgba(case.light, 0.10))
    .add_stop(0.55, rgba(case.dark, 0.10))
    .add_stop(1.0, rgba(case.dark, 0.55));
    frame.stroke(
        &octagon(g.c, outer - chamfer * 0.6),
        Stroke {
            style: Style::Gradient(lit.into()),
            width: chamfer,
            ..Stroke::default()
        },
    );
    feather(frame, &octagon(g.c, outer), case.dark);
}

/// Brushed octagon with a polished bevel and eight hexagonal screws whose
/// slots follow the circle.
fn draw_bezel(frame: &mut Frame, g: &Geom, case: Metal, traced: bool) {
    let outer = g.case * 0.995;
    let opening = g.dial * OPENING;
    // Ray-traced, only the screws are left to draw.
    if !traced {
        // The bezel stands proud of the case: it casts a little shadow.
        frame.with_save(|f| {
            f.translate(Vector::new(g.case * 0.006, g.case * 0.014));
            f.fill(&octagon(g.c, outer), rgba(Color::BLACK, 0.28));
        });
        frame.fill(&octagon(g.c, outer), metal_bands(g.c, outer, case, false));
        feather(frame, &octagon(g.c, outer), rgba(case.dark, 0.8));
        // Polished bevel around the brushed top. Blasted, it is still an
        // edge that catches the light, only duller.
        frame.stroke(
            &octagon(g.c, outer * 0.985),
            Stroke::default()
                .with_color(rgba(
                    case.glint(0.5 * case.polish),
                    0.38 + 0.22 * case.polish,
                ))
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
        // Vertical brushing, and what it does to a reflection: the lamp
        // is drawn out into a band across the grain.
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
        let top = outer * 0.965;
        let streak = gradient::Linear::new(
            Point::new(g.c.x, g.c.y - top),
            Point::new(g.c.x, g.c.y + top),
        )
        .add_stop(0.02, rgba(case.light, 0.0))
        .add_stop(0.16, rgba(case.glint(0.3), 0.34))
        .add_stop(0.34, rgba(case.light, 0.0))
        .add_stop(0.80, rgba(case.dark, 0.0))
        .add_stop(0.97, rgba(case.dark, 0.22));
        frame.fill(&octagon(g.c, top), streak);
        // Polished step down to the dial.
        frame.fill(
            &Path::circle(g.c, opening * 1.045),
            metal_bands(g.c, opening * 1.045, case, true),
        );
        feather(
            frame,
            &Path::circle(g.c, opening * 1.045),
            rgba(case.dark, 0.5),
        );
        frame.stroke(
            &Path::circle(g.c, opening * 1.004),
            Stroke::default()
                .with_color(rgba(case.dark, 0.9))
                .with_width((opening * 0.008).max(1.2)),
        );
        feather(
            frame,
            &Path::circle(g.c, opening * 1.004),
            rgba(case.dark, 0.7),
        );
    }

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

/// Lengths of the hour and minute hands and the inner edge of the minute
/// track, in radii of the dial's opening.
pub const HANDS: Hands = Hands {
    hour: 0.58,
    minute: 0.91,
    track: 0.925,
};

pub fn draw_moving(frame: &mut Frame, ctx: &Context) {
    let g = ctx.design.geom(frame.size());
    let r = g.dial * OPENING;
    let a = &ctx.angles;
    let metal = ctx.hand_color(WHITE_GOLD.mid);
    let lume = ctx.lume_inset(0.54);
    let (hour, minute) = (r * 0.068 * ctx.stout(), r * 0.056 * ctx.stout());

    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.012,
        a.hour as f32,
        metal,
        |f, c, lit| baton(f, r * HANDS.hour, r * 0.09, hour, c, lit.then_some(lume)),
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.018,
        a.minute as f32,
        metal,
        |f, c, lit| {
            baton(
                f,
                r * HANDS.minute,
                r * 0.10,
                minute,
                c,
                lit.then_some(lume),
            )
        },
    );
    with_shadow(
        frame,
        ctx.subsurface,
        g.c,
        r,
        0.024,
        a.second as f32,
        metal,
        |f, c, _| draw_seconds_hand(f, r, c, ctx.fine()),
    );
    draw_metal_cap(frame, g.c, r * 0.036, ctx.hand_metal(WHITE_GOLD));
    if !ctx.traced {
        draw_sapphire(frame, &Geom { dial: r, ..g });
    }
}

/// The case, the octagonal bezel and the dial's ground, for the
/// ray-traced renderer.
pub fn ground(ctx: &Context) -> Ground {
    let tint = ctx.dial_tint(BLUE_CENTER);
    Ground {
        case: ctx.case_metal(STEEL),
        edge: tint.of(BLUE_EDGE),
        centre: tint.of(BLUE_CENTER),
        shape: Shape::Octagon { opening: OPENING },
    }
}
