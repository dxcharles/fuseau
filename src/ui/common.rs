//! Drawing parts shared by every face: palette, geometry, case, markers,
//! hands, shadows.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use iced::alignment::Vertical;
use iced::widget::canvas::path::{Arc, Builder};
use iced::widget::canvas::{Fill, Frame, LineCap, LineJoin, Path, Stroke, Style, Text, gradient};
use iced::{Color, Font, Pixels, Point, Rectangle, Size, Vector};

// ---------------------------------------------------------------- palette

pub const INK: Color = rgb(0x1E, 0x1D, 0x24);
/// Steel heat-blued to cornflower: a saturated royal blue in the light…
pub const BLUED: Color = rgb(0x1E, 0x3A, 0xA6);
/// …flashing brighter where a polished surface faces it…
pub const BLUED_LIGHT: Color = rgb(0x5E, 0x8B, 0xF2);
/// …and falling to an inky violet-black where it turns away.
pub const BLUED_DARK: Color = rgb(0x0B, 0x12, 0x40);

/// Heat-blued steel, as a finish for hands.
pub const BLUED_STEEL: Metal = Metal {
    light: BLUED_LIGHT,
    mid: BLUED,
    dark: BLUED_DARK,
    bezel: BLUED,
    polish: 1.0,
};

/// Black-lacquered or oxidised steel.
pub const BLACK_STEEL: Metal = Metal {
    light: rgb(0x6A, 0x6C, 0x73),
    mid: rgb(0x1E, 0x1E, 0x22),
    dark: rgb(0x08, 0x08, 0x0A),
    bezel: rgb(0x1E, 0x1E, 0x22),
    polish: 1.0,
};

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

pub fn rgba(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn lerp(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// Case metal, lit from the top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metal {
    pub light: Color,
    pub mid: Color,
    pub dark: Color,
    /// Darker end of the flat bezel.
    pub bezel: Color,
    /// How strongly the case mirrors the light: 1 for a polished one, near
    /// 0 for a blasted one, which only shades from light to dark.
    pub polish: f32,
}

impl Metal {
    /// The selected sRGB colour is the midtone. Keep a coloured reflection
    /// even on dark coatings, and enough shadow to model a white case.
    pub fn tinted([r, g, b]: [u8; 3]) -> Self {
        let mid = rgb(r, g, b);
        let gleam = Color::from_rgb(
            (mid.r * 1.8).min(1.0),
            (mid.g * 1.8).min(1.0),
            (mid.b * 1.8).min(1.0),
        );
        Self {
            light: lerp(gleam, Color::WHITE, 0.24),
            mid,
            dark: lerp(mid, Color::BLACK, 0.6),
            bezel: lerp(mid, Color::BLACK, 0.32),
            polish: 1.0,
        }
    }

    /// A blackened case. Its dial furniture and hands stay in the metal
    /// the face was designed with: black ones would be lost on a dark dial.
    pub fn blackened(self) -> bool {
        luminance(self.mid) < 0.4
    }

    /// The metal blasted instead of polished, by `level` from 0 (as it
    /// is) to 1. It stops mirroring the light, but it is still a solid
    /// thing lit from one side: its bright and dark sides only soften.
    pub fn matted(self, level: f32) -> Metal {
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let even = 0.4 * level;
        Metal {
            light: lerp(self.light, self.mid, even),
            mid: self.mid,
            dark: lerp(self.dark, self.mid, even),
            bezel: lerp(self.bezel, self.mid, even),
            polish: self.polish * (1.0 - level),
        }
    }
}

impl Metal {
    /// What the metal mirrors of a lamp: the lamp's white, taken into the
    /// metal's own colour. Gold shows a gold highlight, never a white one.
    pub fn glint(self, whiteness: f32) -> Color {
        lerp(self.light, Color::WHITE, whiteness)
    }
}

pub const ROSE_GOLD: Metal = Metal {
    light: rgb(0xF8, 0xD9, 0xC0),
    mid: rgb(0xD6, 0x9D, 0x7A),
    dark: rgb(0x7E, 0x4E, 0x38),
    bezel: rgb(0xA0, 0x68, 0x4C),
    polish: 1.0,
};

/// Bead-blasted stainless steel.
pub const STEEL: Metal = Metal {
    light: rgb(0xE2, 0xE4, 0xE7),
    mid: rgb(0xA6, 0xAB, 0xB2),
    dark: rgb(0x47, 0x4B, 0x52),
    bezel: rgb(0x78, 0x7D, 0x85),
    polish: 1.0,
};

pub const WHITE_GOLD: Metal = Metal {
    light: rgb(0xF6, 0xF7, 0xF8),
    mid: rgb(0xBF, 0xC3, 0xC8),
    dark: rgb(0x5E, 0x62, 0x69),
    bezel: rgb(0x8C, 0x91, 0x98),
    polish: 1.0,
};

/// Cooler and a touch brighter than white gold.
pub const PLATINUM: Metal = Metal {
    light: rgb(0xFA, 0xFB, 0xFC),
    mid: rgb(0xC9, 0xCD, 0xD2),
    dark: rgb(0x66, 0x6B, 0x73),
    bezel: rgb(0x96, 0x9B, 0xA3),
    polish: 1.0,
};

/// Steel blackened with a carbon coating and polished: near black, with
/// hard grey reflections.
pub const BLACK_STEEL_POLISHED: Metal = Metal {
    light: rgb(0x9A, 0x9E, 0xA6),
    mid: rgb(0x30, 0x32, 0x37),
    dark: rgb(0x0C, 0x0C, 0x0E),
    bezel: rgb(0x1C, 0x1D, 0x20),
    polish: 1.0,
};

/// The same steel bead-blasted before coating: an even graphite grey
/// that scatters the light.
pub const BLACK_STEEL_MATTE: Metal = Metal {
    light: rgb(0x5A, 0x5D, 0x63),
    mid: rgb(0x40, 0x42, 0x47),
    dark: rgb(0x26, 0x27, 0x2B),
    bezel: rgb(0x33, 0x35, 0x39),
    polish: 0.06,
};

// --------------------------------------------------------------- geometry

/// Perceived lightness of a colour, 0 (black) to 1 (white).
pub fn luminance(c: Color) -> f32 {
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}

/// Recolours a dial: maps each of the tones a face was designed in onto
/// the colour the user chose, keeping how light or dark each tone is
/// against the dial's main one, so shading and texture survive.
#[derive(Debug, Clone, Copy)]
pub struct Tint {
    /// The chosen dial colour; None leaves the face as designed.
    target: Option<Color>,
    /// The chosen colour is brushed metal and takes a sunray sheen.
    sunray: bool,
    /// Lightness of the face's main dial tone.
    reference: f32,
}

impl Tint {
    pub const NONE: Tint = Tint {
        target: None,
        sunray: false,
        reference: 1.0,
    };

    pub fn new(target: Option<Color>, sunray: bool, reference: Color) -> Self {
        Self {
            target,
            sunray,
            reference: luminance(reference).max(0.02),
        }
    }

    /// Below this lightness a dial wants light lettering.
    const DARK: f32 = 0.45;

    /// A dial surface designed as `color`, in the chosen colour.
    pub fn of(&self, color: Color) -> Color {
        let Some(target) = self.target else {
            return color;
        };
        let mut k = luminance(color) / self.reference;
        // A black dial falls off steeply towards its edge, which no one
        // notices; the same falloff on a light colour would look burnt.
        if k < 1.0 && luminance(target) >= Self::DARK {
            k = 1.0 - (1.0 - k) * 0.25;
        }
        let out = if k <= 1.0 {
            Color {
                r: target.r * k,
                g: target.g * k,
                b: target.b * k,
                a: 1.0,
            }
        } else {
            lerp(target, Color::WHITE, ((k - 1.0) * 1.5).min(0.9))
        };
        Color { a: color.a, ..out }
    }

    /// Ink designed as `color`: unchanged, unless the chosen dial is dark
    /// where the designed one was light (or the reverse), when it swaps
    /// between dark ink and pale print to stay legible.
    pub fn ink(&self, color: Color) -> Color {
        let Some(target) = self.target else {
            return color;
        };
        let designed_for_dark = luminance(color) > 0.5;
        let dark = luminance(target) < Self::DARK;
        let ink = match (dark, designed_for_dark) {
            (true, false) => rgb(0xEE, 0xEC, 0xE4),
            (false, true) => INK,
            _ => color,
        };
        Color { a: color.a, ..ink }
    }

    /// Strength of a white highlight laid over the dial's texture, given
    /// the one designed. Fine engine-turned lines are far brighter against
    /// a coloured or black dial than against silver, and at that contrast
    /// they shimmer into moiré bands; this keeps them as faint against the
    /// chosen colour as they were designed to be.
    pub fn sheen(&self, alpha: f32) -> f32 {
        let Some(target) = self.target else {
            return alpha;
        };
        let headroom = (1.0 - luminance(target)).max(0.02);
        (alpha * (1.0 - self.reference).max(0.0) / headroom).min(alpha)
    }
}

/// Key dimensions of a watch drawn into a square of side `size`.
#[derive(Debug, Clone, Copy)]
pub struct Geom {
    pub c: Point,
    /// Outer case radius.
    pub case: f32,
    /// Visible dial radius.
    pub dial: f32,
    /// The user's choice of dial colour.
    pub tint: Tint,
}

impl Geom {
    pub fn new(size: Size) -> Self {
        let side = size.width.min(size.height);
        let case = side / 2.0 * 0.93; // leave room for the shadow
        Self {
            c: Point::new(size.width / 2.0, size.height / 2.0),
            case,
            dial: case * 0.86,
            tint: Tint::NONE,
        }
    }

    pub fn tinted(self, tint: Tint) -> Self {
        Self { tint, ..self }
    }

    /// Point at `radius` from the centre, `angle` radians clockwise from 12.
    pub fn polar(&self, radius: f32, angle: f32) -> Point {
        polar(self.c, radius, angle)
    }

    /// Point offset from the centre by fractions of the dial radius.
    pub fn at(&self, dx: f32, dy: f32) -> Point {
        Point::new(self.c.x + dx * self.dial, self.c.y + dy * self.dial)
    }
}

/// Point at `radius` from `center`, `angle` radians clockwise from 12.
pub fn polar(center: Point, radius: f32, angle: f32) -> Point {
    Point::new(
        center.x + radius * angle.sin(),
        center.y - radius * angle.cos(),
    )
}

/// Linear gradient across a disc of `radius` around `center`.
pub fn metal_fill(center: Point, radius: f32, stops: [Color; 3], flip: bool) -> Fill {
    let d = radius * FRAC_PI_4.cos();
    let (a, b) = (
        Point::new(center.x - d, center.y - d),
        Point::new(center.x + d, center.y + d),
    );
    let (start, end) = if flip { (b, a) } else { (a, b) };
    gradient::Linear::new(start, end)
        .add_stop(0.0, stops[0])
        .add_stop(0.5, stops[1])
        .add_stop(1.0, stops[2])
        .into()
}

/// A metal surface across a disc of `radius`, lit from the top left. A
/// polished one mirrors a room, not a single light: beside the bright
/// side lies a dark reflection, and the shaded side picks up light from
/// below. Blasted, the bands blur into one fall from light to dark.
pub fn metal_bands(center: Point, radius: f32, metal: Metal, flip: bool) -> Fill {
    let d = radius * FRAC_PI_4.cos();
    let (a, b) = (
        Point::new(center.x - d, center.y - d),
        Point::new(center.x + d, center.y + d),
    );
    let (start, end) = if flip { (b, a) } else { (a, b) };
    let p = metal.polish.clamp(0.0, 1.0);
    let Metal {
        light, mid, dark, ..
    } = metal;
    gradient::Linear::new(start, end)
        .add_stop(0.0, light)
        .add_stop(0.20, lerp(light, mid, 0.6))
        .add_stop(0.33, lerp(mid, dark, 0.42 * p))
        .add_stop(0.48, lerp(mid, light, 0.20 * p))
        .add_stop(0.72, lerp(mid, dark, 0.75))
        .add_stop(0.90, dark)
        .add_stop(1.0, lerp(dark, mid, 0.45 * p))
        .into()
}

/// Softens a hard edge. The renderer's own smoothing has four steps to a
/// pixel, which show on a dark case against a light window; two faint
/// strokes astride the edge spread it over a couple of pixels.
pub fn feather(frame: &mut Frame, edge: &Path, color: Color) {
    for (width, alpha) in [(2.6, 0.20), (1.4, 0.32)] {
        frame.stroke(
            edge,
            Stroke::default()
                .with_color(rgba(color, alpha * color.a))
                .with_width(width)
                .with_line_join(LineJoin::Round),
        );
    }
}

/// Radial falloff approximated by stacked discs (canvas has no radial
/// gradients).
pub fn radial_disc(frame: &mut Frame, center: Point, radius: f32, edge: Color, middle: Color) {
    const STEPS: usize = 40;
    for i in 0..STEPS {
        let t = i as f32 / (STEPS - 1) as f32;
        let rad = radius * (1.0 - t * 0.98);
        frame.fill(
            &Path::circle(center, rad),
            lerp(edge, middle, (t * 1.6).min(1.0)),
        );
    }
}

/// Sunray brushing on a metal dial: fine lines radiating from the centre
/// catch the light along one diameter and lose it along the other, so two
/// bright rays and two dark ones cross the dial. Only drawn when the user
/// chose a brushed-metal dial colour.
pub fn sunburst(frame: &mut Frame, center: Point, radius: f32, tint: &Tint) {
    if !tint.sunray {
        return;
    }
    // Each ray is a stack of ever wider wedges, so it fades from its axis.
    const STEPS: usize = 12;
    let mut ray = |axis: f32, color: Color, alpha: f32, spread: f32| {
        for k in 0..STEPS {
            let half = spread * (k + 1) as f32 / STEPS as f32;
            // Screen angles: 0 is right, so 12 o'clock is a quarter turn back.
            let (from, to) = (axis - half - FRAC_PI_2, axis + half - FRAC_PI_2);
            frame.fill(
                &Path::new(|b| {
                    b.move_to(center);
                    b.line_to(Point::new(
                        center.x + radius * from.cos(),
                        center.y + radius * from.sin(),
                    ));
                    b.arc(Arc {
                        center,
                        radius,
                        start_angle: from.into(),
                        end_angle: to.into(),
                    });
                    b.close();
                }),
                rgba(color, alpha / STEPS as f32),
            );
        }
    };
    // Lit from the top left: bright towards the light and away from it.
    for axis in [-FRAC_PI_4, 3.0 * FRAC_PI_4] {
        ray(axis, Color::WHITE, 0.34, 0.62);
    }
    for axis in [FRAC_PI_4, 5.0 * FRAC_PI_4] {
        ray(axis, Color::BLACK, 0.13, 0.70);
    }
}

/// Inner shadow where a recessed surface meets its rim.
pub fn inner_shadow(frame: &mut Frame, center: Point, radius: f32, depth: f32, alpha: f32) {
    for i in 0..8 {
        let t = i as f32 / 8.0;
        frame.stroke(
            &Path::circle(center, radius - depth * 0.75 * i as f32),
            Stroke::default()
                .with_color(rgba(Color::BLACK, alpha * (1.0 - t)))
                .with_width(depth),
        );
    }
}

// ------------------------------------------------------------- subsurface

/// The warm light that comes back out of enamel, lacquer or glass.
const SCATTERED_LIGHT: Color = rgb(0xFF, 0xE6, 0xCC);
/// …warmer still where it travelled furthest.
const SCATTERED_WARMTH: Color = rgb(0xF0, 0xA0, 0x80);
/// A shadow on such a dial is never black: light reaches it from beneath.
const SCATTERED_SHADE: Color = rgb(0x5C, 0x22, 0x10);

/// Subsurface scattering in a dial of radius `r` whose main tone is
/// `base`: light enters the surface, spreads beneath it and comes out
/// elsewhere, warmer. `level` runs from 0 (an opaque dial, nothing drawn)
/// to 1. The dial turns milky, glows towards the light at the top left,
/// and the shadow under the bezel fills with a warm bleed. Draw it over
/// the dial's ground and rim shadow, under the print.
pub fn subsurface(frame: &mut Frame, c: Point, r: f32, base: Color, level: f32) {
    let level = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if level <= 0.0 {
        return;
    }
    // The light comes back in the dial's own colour, paler and a little
    // warmer. A dark dial returns far less of it.
    let lum = luminance(base);
    // A light dial glows paler and warmer. A dark one has little to give
    // but its own colour, brighter: paling it would only turn it grey.
    let light = (lum * 1.6).min(1.0);
    let pale = lerp(lerp(base, Color::WHITE, 0.45), SCATTERED_LIGHT, 0.2);
    let vivid = Color {
        r: (base.r * 2.4).min(1.0),
        g: (base.g * 2.4).min(1.0),
        b: (base.b * 2.4).min(1.0),
        a: 1.0,
    };
    let glow = lerp(vivid, pale, light);
    let strength = level * (0.35 + 0.65 * lum);

    // One fill does the veil, the glow gathering towards the light and
    // the warmth away from it. Dozens of faint layers would each round on
    // an 8-bit surface, and together drift the dial's colour.
    let d = r * FRAC_PI_4.cos();
    let warm = lerp(glow, SCATTERED_WARMTH, 0.35 * light);
    let wash: Fill =
        gradient::Linear::new(Point::new(c.x - d, c.y - d), Point::new(c.x + d, c.y + d))
            .add_stop(0.0, rgba(glow, 0.94 * strength))
            .add_stop(0.25, rgba(glow, 0.70 * strength))
            .add_stop(0.55, rgba(glow, 0.38 * strength))
            .add_stop(0.8, rgba(lerp(glow, warm, 0.6), 0.34 * strength))
            .add_stop(1.0, rgba(warm, 0.50 * strength))
            .into();
    frame.fill(&Path::circle(c, r), wash);

    // Bleed under the bezel: the rim's shadow is lit from within. A few
    // rings that barely overlap, none too faint to register.
    const RINGS: usize = 7;
    let width = r * 0.026;
    for i in 0..RINGS {
        let t = i as f32 / RINGS as f32;
        let alpha = 0.60 * strength * (1.0 - t).powi(2);
        if alpha < 0.012 {
            break;
        }
        frame.stroke(
            &Path::circle(c, r - width * (i as f32 + 0.5)),
            Stroke::default()
                .with_color(rgba(glow, alpha))
                .with_width(width * 1.04),
        );
    }
}

// ---------------------------------------------------------------- markers

/// A four-pointed star, a classic minute marker.
pub fn star(center: Point, size: f32, rotation: f32) -> Path {
    Path::new(|b| {
        for i in 0..8 {
            let a = rotation + i as f32 * TAU / 8.0;
            let rad = if i % 2 == 0 { size } else { size * 0.28 };
            let p = polar(center, rad, a);
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
        b.close();
    })
}

/// A rhombus pointing at `center`, `len` long radially.
pub fn diamond(center: Point, radius: f32, angle: f32, len: f32, width: f32) -> Path {
    let tip_out = polar(center, radius + len / 2.0, angle);
    let tip_in = polar(center, radius - len / 2.0, angle);
    let mid = polar(center, radius, angle);
    let perp = Vector::new(angle.cos() * width / 2.0, angle.sin() * width / 2.0);
    Path::new(|b| {
        b.move_to(tip_out);
        b.line_to(mid + perp);
        b.line_to(tip_in);
        b.line_to(mid - perp);
        b.close();
    })
}

/// Centred text.
pub fn label(frame: &mut Frame, content: &str, at: Point, size: f32, font: Font, color: Color) {
    frame.fill_text(Text {
        content: content.into(),
        position: at,
        color,
        size: Pixels(size),
        font,
        align_x: iced::alignment::Horizontal::Center.into(),
        align_y: Vertical::Center,
        ..Text::default()
    });
}

// ------------------------------------------------------------------ hands

/// A face's main hands against its minute track. A minute hand's tip
/// rests at the track, and the hour hand is about two thirds as long, to
/// end at the feet of the hour markers.
pub struct Hands {
    pub hour: f32,
    pub minute: f32,
    /// Where the minute track begins. Only the proportions test reads it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub track: f32,
}

/// A "pomme" hand: tapered shaft, hollow moon ring, needle tip.
/// Drawn pointing up (−y) around the origin.
pub struct Pomme {
    pub length: f32,
    pub ring_at: f32,
    pub ring_radius: f32,
    pub ring_width: f32,
    pub base_width: f32,
    pub tip_width: f32,
    pub tail: f32,
    /// Radius of the boss over the pivot.
    pub hub: f32,
}

impl Pomme {
    /// `glint`: the polished flank catching the light; None for shadows.
    pub fn draw(&self, frame: &mut Frame, color: Color, glint: Option<(Color, f32)>) {
        let ring_lo = self.ring_at - self.ring_radius + self.ring_width * 0.3;
        let ring_hi = self.ring_at + self.ring_radius - self.ring_width * 0.3;
        let shaft = Path::new(|b| {
            b.move_to(Point::new(-self.base_width / 2.0, self.tail));
            b.line_to(Point::new(self.base_width / 2.0, self.tail));
            b.line_to(Point::new(self.tip_width / 2.0, -ring_lo));
            b.line_to(Point::new(-self.tip_width / 2.0, -ring_lo));
            b.close();
        });
        let needle = Path::new(|b| {
            b.move_to(Point::new(-self.tip_width / 2.0, -ring_hi));
            b.line_to(Point::new(self.tip_width / 2.0, -ring_hi));
            b.line_to(Point::new(0.0, -self.length));
            b.close();
        });
        frame.fill(&shaft, color);
        frame.fill(&needle, color);
        frame.stroke(
            &Path::circle(
                Point::new(0.0, -self.ring_at),
                self.ring_radius - self.ring_width / 2.0,
            ),
            Stroke::default()
                .with_color(color)
                .with_width(self.ring_width),
        );
        frame.fill(&Path::circle(Point::ORIGIN, self.hub), color);

        if let Some((glint, light)) = glint {
            // A narrow polished flank and the bevel around the open eye.
            let edge = self.ring_radius - 0.25 * self.ring_width;
            frame.stroke(
                &Path::circle(Point::new(0.0, -self.ring_at), edge),
                Stroke::default()
                    .with_color(rgba(glint, 0.25 + 0.55 * light))
                    .with_width(self.ring_width * 0.35),
            );

            frame.stroke(
                &Path::line(
                    Point::new(-self.base_width * 0.12, 0.0),
                    Point::new(-self.tip_width * 0.12, -ring_lo),
                ),
                Stroke::default()
                    .with_color(rgba(glint, 0.35 + 0.65 * light))
                    .with_width(self.tip_width * 0.53)
                    .with_line_cap(LineCap::Round),
            );
        }
    }

    /// Hour and minute hands proportioned for a dial of radius `r`.
    pub fn hour(r: f32, length: f32) -> Self {
        Self {
            length: r * length,
            ring_at: r * (length - 0.145),
            ring_radius: r * 0.052,
            ring_width: r * 0.017,
            base_width: r * 0.030,
            tip_width: r * 0.014,
            tail: r * 0.06,
            hub: r * 0.030 * 1.1,
        }
    }

    pub fn minute(r: f32, length: f32) -> Self {
        Self {
            length: r * length,
            ring_at: r * (length - 0.20),
            ring_radius: r * 0.040,
            ring_width: r * 0.013,
            base_width: r * 0.024,
            tip_width: r * 0.010,
            tail: r * 0.07,
            hub: r * 0.024 * 1.1,
        }
    }

    /// The same hand `k` times as wide. The ring grows a little with its
    /// band so that the eye stays open, and the boss only once the shaft
    /// would outgrow it.
    pub fn weighted(self, k: f32) -> Self {
        let ring_width = (self.ring_width * k).min(self.ring_radius * 0.6);
        let base_width = self.base_width * k;
        Self {
            ring_radius: self.ring_radius + (ring_width - self.ring_width) / 2.0,
            ring_width,
            base_width,
            tip_width: self.tip_width * k,
            hub: self.hub.max(base_width * 0.72),
            ..self
        }
    }

    /// A small hand for a subdial of radius `s`.
    pub fn sub(s: f32) -> Self {
        Self {
            // The tip rests in the middle of the seconds track.
            length: s * 0.86,
            ring_at: s * 0.55,
            ring_radius: s * 0.09,
            ring_width: s * 0.035,
            base_width: s * 0.07,
            tip_width: s * 0.035,
            tail: s * 0.12,
            hub: s * 0.07 * 1.1,
        }
    }
}

/// How much wider a tapered needle is at its base when its tip is `k`
/// times as wide: the tip gains the most, so the needle stays slender.
fn base_gain(k: f32) -> f32 {
    0.75 + 0.25 * k
}

/// The slim seconds hand with a hollow counterweight ring. Its tip is `k`
/// times as wide as designed.
pub fn draw_seconds_hand(frame: &mut Frame, r: f32, color: Color, k: f32) {
    let tip = r * 0.93;
    let tail = r * 0.20;
    let (base, point) = (r * 0.007 * base_gain(k), r * 0.0022 * k);
    let needle = Path::new(|b| {
        b.move_to(Point::new(-base, tail - r * 0.04));
        b.line_to(Point::new(base, tail - r * 0.04));
        b.line_to(Point::new(point, -tip));
        b.line_to(Point::new(-point, -tip));
        b.close();
    });
    frame.fill(&needle, color);
    frame.stroke(
        &Path::circle(Point::new(0.0, tail), r * 0.026),
        Stroke::default().with_color(color).with_width(r * 0.009),
    );
}

/// Draws a hand rotated by `angle` about `pivot`, with the shadow it casts
/// from `height` (in dial radii `r`) above the dial, lit from the top left.
/// Two passes approximate a soft penumbra.
///
/// `scatter` (0..1) is how far light travels beneath the dial's surface:
/// it fills the shadow in from its edges, leaving it paler, wider and
/// tinged with the warm light that comes back out.
#[allow(clippy::too_many_arguments)]
pub fn with_shadow(
    frame: &mut Frame,
    scatter: f32,
    pivot: Point,
    r: f32,
    height: f32,
    angle: f32,
    color: Color,
    draw: impl Fn(&mut Frame, Color, bool),
) {
    let shade = lerp(Color::BLACK, SCATTERED_SHADE, scatter * 0.7);
    let keep = 1.0 - 0.7 * scatter;
    let passes = [
        (2.3, 0.05 * scatter),
        (1.7, 0.05 * scatter),
        (1.35, 0.07 * keep),
        (1.0, 0.13 * keep),
    ];
    for (spread, alpha) in passes {
        if alpha <= 0.0 {
            continue;
        }
        let off = Vector::new(r * height * 0.55 * spread, r * height * spread);
        frame.with_save(|f| {
            f.translate(Vector::new(pivot.x, pivot.y) + off);
            f.rotate(angle);
            draw(f, rgba(shade, alpha), false);
        });
    }
    frame.with_save(|f| {
        f.translate(Vector::new(pivot.x, pivot.y));
        f.rotate(angle);
        draw(f, color, true);
    });
}

/// Domed blued cap with a specular glint.
pub fn draw_cap(frame: &mut Frame, at: Point, radius: f32) {
    frame.fill(&Path::circle(at, radius), BLUED);
    frame.fill(
        &Path::circle(
            Point::new(at.x - radius * 0.28, at.y - radius * 0.33),
            radius * 0.39,
        ),
        rgba(BLUED_LIGHT, 0.85),
    );
    frame.fill(
        &Path::circle(
            Point::new(at.x - radius * 0.33, at.y - radius * 0.39),
            radius * 0.14,
        ),
        rgba(Color::WHITE, 0.8),
    );
}

/// Studio approximation of the coated dome for the canvas renderer.
/// A curved softbox reflection fades well before the centre of the dial.
pub fn draw_sapphire(frame: &mut Frame, g: &Geom) {
    let r = g.dial;
    let cool = rgb(0xCA, 0xDA, 0xFF);
    let violet = rgb(0x91, 0x9C, 0xFC);
    let glare: Fill = across_light(
        g.c,
        r,
        &[
            (0.0, rgba(cool, 0.105)),
            (0.09, rgba(cool, 0.045)),
            (0.26, rgba(cool, 0.022)),
            (0.30, rgba(cool, 0.0)),
            (0.83, rgba(cool, 0.0)),
            (1.0, rgba(violet, 0.04)),
        ],
    )
    .into();
    frame.fill(&Path::circle(g.c, r), glare);
    for (width, alpha) in [(0.048, 0.032), (0.022, 0.062), (0.008, 0.16)] {
        ring(
            frame,
            g.c,
            r * (1.0 - width / 2.0),
            r * width,
            across_light(
                g.c,
                r,
                &[
                    (0.0, rgba(Color::WHITE, alpha)),
                    (0.36, rgba(violet, alpha * 0.6)),
                    (0.68, rgba(violet, alpha * 0.12)),
                    (1.0, rgba(cool, alpha * 0.9)),
                ],
            ),
        );
    }
}

// ------------------------------------------------------------------- gold

pub const YELLOW_GOLD: Metal = Metal {
    light: rgb(0xFB, 0xEB, 0xB8),
    mid: rgb(0xD9, 0xB2, 0x5E),
    dark: rgb(0x7C, 0x5A, 0x1E),
    bezel: rgb(0xA8, 0x82, 0x38),
    polish: 1.0,
};

/// How brightly a facet facing `normal` (radians clockwise from 12, in dial
/// coordinates) catches light from the top left: 0 (dark) to 1 (bright).
pub fn facet_light(normal: f32) -> f32 {
    // Light comes from −45° (top left).
    0.5 + 0.5 * (normal + FRAC_PI_4).cos()
}

/// Colours of the left and right facets of something pointing at `angle`.
pub fn facets(metal: Metal, angle: f32) -> (Color, Color) {
    use std::f32::consts::FRAC_PI_2;
    let shade = |n: f32| lerp(metal.dark, metal.light, facet_light(n));
    (shade(angle - FRAC_PI_2), shade(angle + FRAC_PI_2))
}

/// An applied (raised, faceted) baton index on the dial, `len` long
/// radially and centred at `radius`.
pub fn applied_baton(
    frame: &mut Frame,
    center: Point,
    radius: f32,
    angle: f32,
    len: f32,
    width: f32,
    metal: Metal,
) {
    let along = |rad: f32, side: f32| {
        polar(center, rad, angle) + Vector::new(angle.cos() * side, angle.sin() * side)
    };
    let (lo, hi, w) = (radius - len / 2.0, radius + len / 2.0, width / 2.0);
    // Shadow cast down-right.
    let off = Vector::new(width * 0.22, width * 0.35);
    let quad = |a: Point, b: Point, c: Point, d: Point| {
        Path::new(|p| {
            p.move_to(a);
            p.line_to(b);
            p.line_to(c);
            p.line_to(d);
            p.close();
        })
    };
    frame.fill(
        &quad(
            along(lo, -w) + off,
            along(hi, -w) + off,
            along(hi, w) + off,
            along(lo, w) + off,
        ),
        rgba(Color::BLACK, 0.22),
    );
    let (left, right) = facets(metal, angle);
    let ridge_lo = lo + w * 0.6;
    let ridge_hi = hi - w * 0.6;
    frame.fill(
        &quad(
            along(lo, -w),
            along(hi, -w),
            along(ridge_hi, 0.0),
            along(ridge_lo, 0.0),
        ),
        left,
    );
    frame.fill(
        &quad(
            along(lo, w),
            along(hi, w),
            along(ridge_hi, 0.0),
            along(ridge_lo, 0.0),
        ),
        right,
    );
    // End facets.
    let tri = |a: Point, b: Point, c: Point| {
        Path::new(|p| {
            p.move_to(a);
            p.line_to(b);
            p.line_to(c);
            p.close();
        })
    };
    frame.fill(
        &tri(along(hi, -w), along(hi, w), along(ridge_hi, 0.0)),
        lerp(metal.dark, metal.light, facet_light(angle)),
    );
    frame.fill(
        &tri(along(lo, -w), along(lo, w), along(ridge_lo, 0.0)),
        lerp(
            metal.dark,
            metal.light,
            facet_light(angle + std::f32::consts::PI),
        ),
    );
}

/// An applied round index: a small domed gold stud.
pub fn applied_dot(frame: &mut Frame, at: Point, radius: f32, metal: Metal) {
    frame.fill(
        &Path::circle(
            Point::new(at.x + radius * 0.25, at.y + radius * 0.4),
            radius,
        ),
        rgba(Color::BLACK, 0.25),
    );
    frame.fill(
        &Path::circle(at, radius),
        metal_fill(at, radius, [metal.light, metal.mid, metal.dark], false),
    );
    frame.fill(
        &Path::circle(at, radius * 0.62),
        metal_fill(
            at,
            radius * 0.62,
            [metal.light, metal.mid, metal.dark],
            true,
        ),
    );
    frame.fill(
        &Path::circle(
            Point::new(at.x - radius * 0.3, at.y - radius * 0.3),
            radius * 0.22,
        ),
        rgba(Color::WHITE, 0.7),
    );
}

/// Domed metal cap at the hand pivot.
pub fn draw_metal_cap(frame: &mut Frame, at: Point, radius: f32, metal: Metal) {
    frame.fill(
        &Path::circle(at, radius),
        metal_fill(at, radius, [metal.light, metal.mid, metal.dark], false),
    );
    frame.fill(
        &Path::circle(
            Point::new(at.x - radius * 0.3, at.y - radius * 0.35),
            radius * 0.25,
        ),
        rgba(Color::WHITE, 0.75),
    );
}

// ------------------------------------------------------- faceted hands

/// Colour of the hand's two facets: `None` draws a flat silhouette (used
/// for shadows).
pub type Facets = Option<(Color, Color)>;

fn fill_facets(frame: &mut Frame, left: Path, right: Path, color: Color, f: Facets) {
    let (l, r) = f.unwrap_or((color, color));
    frame.fill(&left, l);
    frame.fill(&right, r);
}

/// A dauphine hand: a long faceted blade, widest a quarter of the way out.
/// Drawn pointing up (−y) around the origin.
pub struct Dauphine {
    pub length: f32,
    pub width: f32,
    pub tail: f32,
}

impl Dauphine {
    pub fn draw(&self, frame: &mut Frame, color: Color, f: Facets) {
        let w = self.width / 2.0;
        let shoulder = -self.length * 0.22;
        let tip = Point::new(0.0, -self.length);
        let tail = Point::new(0.0, self.tail);
        let side = |s: f32| {
            Path::new(|b| {
                b.move_to(tail);
                b.line_to(Point::new(s * w * 0.55, self.tail * 0.3));
                b.line_to(Point::new(s * w, shoulder));
                b.line_to(tip);
                b.close();
            })
        };
        fill_facets(frame, side(-1.0), side(1.0), color, f);
    }
}

/// A leaf ("feuille") hand: slender, curved sides meeting in a point.
pub struct Leaf {
    pub length: f32,
    pub width: f32,
    pub tail: f32,
}

impl Leaf {
    pub fn draw(&self, frame: &mut Frame, color: Color, f: Facets) {
        let w = self.width / 2.0;
        let tip = Point::new(0.0, -self.length);
        let base = Point::new(0.0, self.tail);
        let side = |s: f32| {
            Path::new(|b| {
                b.move_to(base);
                b.quadratic_curve_to(
                    Point::new(s * w * 0.9, self.tail * 0.2),
                    Point::new(s * w, -self.length * 0.40),
                );
                b.quadratic_curve_to(Point::new(s * w * 0.9, -self.length * 0.78), tip);
                b.line_to(Point::new(0.0, -self.length * 0.40));
                b.close();
            })
        };
        fill_facets(frame, side(-1.0), side(1.0), color, f);
        frame.fill(
            &Path::circle(Point::ORIGIN, w * 0.9),
            f.map_or(color, |p| p.0),
        );
    }
}

/// A lance hand: a straight shaft ending in a long faceted lance head.
pub struct Lance {
    pub length: f32,
    pub shaft: f32,
    pub head: f32,
    pub head_len: f32,
    pub tail: f32,
    /// Radius of the boss over the pivot.
    pub hub: f32,
}

impl Lance {
    pub fn draw(&self, frame: &mut Frame, color: Color, f: Facets) {
        let (s, h) = (self.shaft / 2.0, self.head / 2.0);
        let base = -(self.length - self.head_len);
        let side = |k: f32| {
            Path::new(|b| {
                b.move_to(Point::new(0.0, self.tail));
                b.line_to(Point::new(k * s, self.tail));
                b.line_to(Point::new(k * s, base + self.head_len * 0.15));
                b.line_to(Point::new(k * h, base - self.head_len * 0.15));
                b.line_to(Point::new(0.0, -self.length));
                b.close();
            })
        };
        fill_facets(frame, side(-1.0), side(1.0), color, f);
        frame.fill(
            &Path::circle(Point::ORIGIN, self.hub.max(self.shaft * 0.62)),
            f.map_or(color, |p| p.0),
        );
    }
}

/// Hand in `metal`, rotated to `angle` about `pivot`, with its shadow.
#[allow(clippy::too_many_arguments)]
pub fn metal_hand(
    frame: &mut Frame,
    scatter: f32,
    pivot: Point,
    r: f32,
    height: f32,
    angle: f32,
    metal: Metal,
    draw: impl Fn(&mut Frame, Color, Facets),
) {
    let lit = facets(metal, angle);
    with_shadow(
        frame,
        scatter,
        pivot,
        r,
        height,
        angle,
        metal.mid,
        |f, c, real| draw(f, c, real.then_some(lit)),
    );
}

// ------------------------------------------------------------- subdials

/// Recessed subdial with circular "azurage" graining.
pub fn sunk_subdial(frame: &mut Frame, c: Point, s: f32, r: f32, base: Color, rim: Color) {
    frame.fill(&Path::circle(c, s), base);
    // Opposing satin highlights and paired cuts, kept above pixel pitch.
    let sheen = 0.035 + luminance(base) * 0.13;
    let satin: Fill = across_light(
        c,
        s,
        &[
            (0.0, rgba(Color::WHITE, sheen)),
            (0.3, rgba(Color::BLACK, 0.042)),
            (0.58, rgba(Color::WHITE, sheen * 0.66)),
            (1.0, rgba(Color::BLACK, 0.095)),
        ],
    )
    .into();
    frame.fill(&Path::circle(c, s), satin);
    let pitch = (r * 0.012).max(2.15);
    for k in 1..(s / pitch) as usize {
        let rad = k as f32 * pitch;
        for (offset, colour) in [
            (0.0, rgba(Color::BLACK, 0.095)),
            (0.32, rgba(Color::WHITE, sheen)),
        ] {
            frame.stroke(
                &Path::circle(c, rad + offset * pitch),
                Stroke::default()
                    .with_color(colour)
                    .with_width(pitch * 0.23),
            );
        }
    }
    recess_edge(frame, c, s, r, rim);
}

/// A gradient along the light, which falls from the top left: `stops` run
/// from the lit side of a circle of radius `s` about `c` to its far side.
fn across_light(c: Point, s: f32, stops: &[(f32, Color)]) -> gradient::Linear {
    let d = s * std::f32::consts::FRAC_1_SQRT_2;
    stops.iter().fold(
        gradient::Linear::new(Point::new(c.x - d, c.y - d), Point::new(c.x + d, c.y + d)),
        |g, &(at, color)| g.add_stop(at, color),
    )
}

pub(super) fn ring(frame: &mut Frame, c: Point, radius: f32, width: f32, paint: gradient::Linear) {
    frame.stroke(
        &Path::circle(c, radius),
        Stroke {
            style: Style::Gradient(paint.into()),
            width,
            ..Stroke::default()
        },
    );
}

/// The step down into a recess of radius `s`, outlined in `rim`. The wall
/// under the light is in shade and throws a shadow onto the floor below
/// it; the wall across from it faces the light and shows as a bright
/// line, where the outline all but disappears.
pub fn recess_edge(frame: &mut Frame, c: Point, s: f32, r: f32, rim: Color) {
    // A little light is lost all the way round, where floor meets wall.
    inner_shadow(frame, c, s, r * 0.004, 0.06);
    let w = r * 0.005;
    for i in 0..6 {
        let t = i as f32 / 6.0;
        let shade = rgba(Color::BLACK, 0.26 * (1.0 - t) * (1.0 - t));
        ring(
            frame,
            c,
            s - w * (0.5 + 0.8 * i as f32),
            w,
            across_light(
                c,
                s,
                &[
                    (0.0, shade),
                    (0.62, Color::TRANSPARENT),
                    (1.0, Color::TRANSPARENT),
                ],
            ),
        );
    }
    let glint = rgba(Color::WHITE, 0.55);
    ring(
        frame,
        c,
        s - r * 0.002,
        r * 0.004,
        across_light(
            c,
            s,
            &[
                (0.0, Color::TRANSPARENT),
                (0.5, Color::TRANSPARENT),
                (1.0, glint),
            ],
        ),
    );
    ring(
        frame,
        c,
        s,
        r * 0.004,
        across_light(
            c,
            s,
            &[(0.0, rim), (0.5, rim), (1.0, rgba(rim, rim.a * 0.3))],
        ),
    );
}

/// Sixty ticks around a small-seconds subdial, numerals every 15 s.
pub fn seconds_scale(frame: &mut Frame, c: Point, s: f32, ink: Color) {
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let major = i % 5 == 0;
        frame.stroke(
            &Path::line(
                polar(c, s * if major { 0.80 } else { 0.86 }, a),
                polar(c, s * 0.94, a),
            ),
            Stroke::default()
                .with_color(ink)
                .with_width(s * if major { 0.025 } else { 0.012 }),
        );
    }
    for n in (15..=60).step_by(15) {
        let a = n as f32 / 60.0 * TAU;
        label(
            frame,
            &n.to_string(),
            polar(c, s * 0.60, a),
            s * 0.24,
            crate::ui::fonts::DIAL_ROMAN,
            ink,
        );
    }
}

/// A plain tapered seconds needle for a subdial of radius `s`. Its tip is
/// `k` times as wide as designed.
pub fn draw_sub_seconds(frame: &mut Frame, s: f32, color: Color, k: f32) {
    let (base, point) = (s * 0.035 * base_gain(k), s * 0.012 * k);
    let needle = Path::new(|b| {
        b.move_to(Point::new(-base, s * 0.22));
        b.line_to(Point::new(base, s * 0.22));
        b.line_to(Point::new(point, -s * 0.90));
        b.line_to(Point::new(-point, -s * 0.90));
        b.close();
    });
    frame.fill(&needle, color);
    frame.fill(&Path::circle(Point::ORIGIN, s * 0.07), color);
}

// ------------------------------------------------------------ day/night

/// Round aperture showing a sun by day, a moon and stars by night. An
/// analog dial is ambiguous about AM/PM; on a world clock this matters.
pub fn day_night_aperture(frame: &mut Frame, c: Point, rad: f32, is_day: bool, rim: Color) {
    let (top, bottom) = if is_day {
        (rgb(0x8C, 0xC4, 0xEE), rgb(0xD8, 0xEC, 0xF8))
    } else {
        (rgb(0x0B, 0x13, 0x3A), rgb(0x24, 0x34, 0x72))
    };
    let sky: Fill = gradient::Linear::new(Point::new(c.x, c.y - rad), Point::new(c.x, c.y + rad))
        .add_stop(0.0, top)
        .add_stop(1.0, bottom)
        .into();
    // The applied ring stands proud of the dial and shades it.
    let rim_w = rad * 0.16;
    frame.stroke(
        &Path::circle(Point::new(c.x + rad * 0.05, c.y + rad * 0.07), rad),
        Stroke::default()
            .with_color(rgba(Color::BLACK, 0.22))
            .with_width(rim_w),
    );
    frame.fill(&Path::circle(c, rad), sky);

    if is_day {
        let sun = Point::new(c.x + rad * 0.15, c.y - rad * 0.1);
        frame.fill(
            &Path::circle(sun, rad * 0.55),
            rgba(rgb(0xFF, 0xE7, 0x9A), 0.45),
        );
        frame.fill(&Path::circle(sun, rad * 0.38), rgb(0xF1, 0xB8, 0x3C));
    } else {
        let moon = Point::new(c.x - rad * 0.1, c.y - rad * 0.05);
        frame.fill(&Path::circle(moon, rad * 0.42), rgb(0xF2, 0xDE, 0xA8));
        frame.fill(
            &Path::circle(
                Point::new(moon.x + rad * 0.2, moon.y - rad * 0.12),
                rad * 0.36,
            ),
            // The sky itself, so that only a crescent is left.
            sky,
        );
        for (dx, dy, s) in [(0.45, -0.35, 0.10), (0.30, 0.40, 0.07), (-0.55, 0.30, 0.06)] {
            frame.fill(
                &star(
                    Point::new(c.x + rad * dx, c.y + rad * dy),
                    rad * s * 1.6,
                    0.0,
                ),
                rgb(0xFF, 0xF4, 0xD0),
            );
        }
    }
    // The disc lies below the dial: the ring shades it under the light.
    let inner = rad - rim_w / 2.0;
    let w = rim_w * 0.4;
    for i in 0..6 {
        let t = i as f32 / 6.0;
        let shade = rgba(Color::BLACK, 0.50 * (1.0 - t) * (1.0 - t));
        ring(
            frame,
            c,
            inner - w * (0.5 + 0.8 * i as f32),
            w,
            across_light(
                c,
                inner,
                &[
                    (0.0, shade),
                    (0.7, Color::TRANSPARENT),
                    (1.0, Color::TRANSPARENT),
                ],
            ),
        );
    }
    // A polished ring: bright towards the light, dark away from it, and
    // the other way round on the wall of its opening.
    let (light, dark) = (lerp(rim, Color::WHITE, 0.45), lerp(rim, Color::BLACK, 0.35));
    let outer = rad + rim_w / 2.0;
    ring(
        frame,
        c,
        rad,
        rim_w,
        across_light(c, outer, &[(0.0, light), (0.5, rim), (1.0, dark)]),
    );
    ring(
        frame,
        c,
        inner + rim_w * 0.12,
        rim_w * 0.24,
        across_light(c, inner, &[(0.0, dark), (0.5, rim), (1.0, light)]),
    );
}

/// A framed window onto a date disc of colour `ground`. The figures are a
/// `DateDisc`.
pub fn date_window(
    frame: &mut Frame,
    center: Point,
    size: Size,
    frame_color: Color,
    ground: Color,
) {
    let tl = Point::new(center.x - size.width / 2.0, center.y - size.height / 2.0);
    let pad = size.height * 0.09;
    frame.fill_rectangle(
        Point::new(tl.x - pad, tl.y - pad),
        Size::new(size.width + 2.0 * pad, size.height + 2.0 * pad),
        frame_color,
    );
    frame.fill_rectangle(tl, size, ground);
}

/// The white of a printed date disc.
pub const DATE_DISC_WHITE: Color = rgb(0xFE, 0xFE, 0xFC);
/// A light disc beside gold: ivory.
const DATE_DISC_IVORY: Color = rgb(0xFA, 0xF1, 0xDF);
/// A light disc beside steel, platinum or white gold: silvered.
const DATE_DISC_SILVERED: Color = rgb(0xF1, 0xF3, 0xF2);
/// The even days of a roulette disc.
const ROULETTE_RED: Color = rgb(0xC0, 0x28, 0x2A);

/// How a date disc is printed: the colour it is made in and the colour of
/// its figures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DatePrint {
    pub ground: Color,
    pub ink: Color,
    /// The figures of even days, where they differ.
    pub even: Option<Color>,
}

impl DatePrint {
    /// A roulette disc: white, the odd days in black and the even days in
    /// red, as on date watches of the 1950s.
    pub const ROULETTE: DatePrint = DatePrint {
        ground: DATE_DISC_WHITE,
        ink: INK,
        even: Some(ROULETTE_RED),
    };

    /// A light disc, as a dress watch has even on a dark dial, in a tone
    /// taken from the watch. On a light `dial` it is a paler shade of it.
    /// On a dark one it is ivory beside a warm `metal` and silvered beside
    /// a cool one. `lettering` is the chosen finish, if any: the figures
    /// take a shade of it deep enough to read, or stay black.
    pub fn light(dial: Color, metal: Metal, lettering: Option<Metal>, exact: bool) -> Self {
        let ground = if luminance(dial) >= Tint::DARK {
            lerp(DATE_DISC_WHITE, dial, 0.45)
        } else if metal.mid.r > metal.mid.b + 0.08 {
            DATE_DISC_IVORY
        } else {
            DATE_DISC_SILVERED
        };
        let ink = match lettering {
            None => INK,
            // A colour picked to show on a dark dial is lost on the disc.
            Some(m) if exact && luminance(ground) - luminance(m.mid) < 0.3 => INK,
            Some(m) if exact => m.mid,
            Some(m) => lerp(lerp(m.mid, m.dark, 0.9), INK, 0.3),
        };
        Self {
            ground,
            ink,
            even: None,
        }
    }

    /// A disc made in the colour of the dial around it, which it lies a
    /// little below, and printed as the dial is: in `print`.
    pub fn matched(dial: Color, print: Color) -> Self {
        Self {
            ground: lerp(dial, Color::BLACK, 0.06),
            ink: print,
            even: None,
        }
    }

    /// The colour of one figure, or of a word, on the disc.
    pub fn figure(&self, text: &str) -> Color {
        match self.even {
            Some(even) if text.parse::<u32>().is_ok_and(|day| day % 2 == 0) => even,
            _ => self.ink,
        }
    }
}

/// The figures printed on a date disc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Figures {
    /// Set in the dial's roman face.
    Serif { size: f32 },
    /// Stroked sans figures `height` tall.
    Sans { height: f32, weight: f32 },
}

/// The path of a date disc's figures past its aperture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Travel {
    /// A disc so large that its rim passes the aperture in a straight
    /// line: the figures move this far for one date step.
    Slide(Vector),
    /// A small disc, whose figures visibly swing about its arbor: it
    /// turns `step` radians clockwise about `pivot` for one date step.
    Turn { pivot: Point, step: f32 },
}

/// A date disc as seen through its aperture in the dial. Drawn in a
/// layer of its own, clipped to the aperture, between dial and hands: the
/// disc turns under the dial, so its figures slide past the opening.
#[derive(Debug, Clone, PartialEq)]
pub struct DateDisc {
    /// The aperture.
    pub center: Point,
    pub size: Size,
    /// How the figures move for one date step.
    pub travel: Travel,
    pub print: DatePrint,
    pub figures: Figures,
    /// The figures before, in and after the aperture.
    pub texts: [String; 3],
    /// Position of the disc relative to the figure due, in steps.
    pub offset: f32,
    /// Depth of the shadow the dial casts on the disc (0..1).
    pub shade: f32,
}

impl DateDisc {
    pub fn aperture(&self) -> Rectangle {
        Rectangle::new(
            Point::new(
                self.center.x - self.size.width / 2.0,
                self.center.y - self.size.height / 2.0,
            ),
            self.size,
        )
    }

    /// The figures of the days before, of and after `date`.
    pub fn days(date: jiff::civil::Date) -> [String; 3] {
        [-1, 0, 1].map(|delta| {
            date.checked_add(jiff::Span::new().days(delta))
                .map_or(date.day(), |d| d.day())
                .to_string()
        })
    }

    pub fn draw(&self, frame: &mut Frame) {
        let Rectangle {
            x,
            y,
            width,
            height,
        } = self.aperture();
        let tl = Point::new(x, y);
        frame.fill_rectangle(tl, self.size, self.print.ground);
        for (text, delta) in self.texts.iter().zip([-1.0_f32, 0.0, 1.0]) {
            let steps = self.offset - delta;
            // At rest the neighbours are out of sight behind the dial.
            if steps.abs() >= 1.0 {
                continue;
            }
            let (at, turn) = match self.travel {
                Travel::Slide(v) => (self.center + v * steps, 0.0),
                Travel::Turn { pivot, step } => {
                    let turn = step * steps;
                    let (sin, cos) = turn.sin_cos();
                    let arm = self.center - pivot;
                    let swung = Vector::new(arm.x * cos - arm.y * sin, arm.x * sin + arm.y * cos);
                    (pivot + swung, turn)
                }
            };
            let color = self.print.figure(text);
            frame.with_save(|f| {
                f.translate(Vector::new(at.x, at.y));
                match self.figures {
                    Figures::Serif { size } => {
                        // Even at rest, a turn too slight to see makes the
                        // canvas draw the text as shapes, which layer and
                        // clip as shapes do: plain text would sit above
                        // the hands.
                        f.rotate(turn + 1e-4);
                        label(
                            f,
                            text,
                            Point::ORIGIN,
                            size,
                            crate::ui::fonts::DIAL_ROMAN,
                            color,
                        );
                    }
                    Figures::Sans { height, weight } => {
                        f.rotate(turn);
                        draw_number(f, text, Point::ORIGIN, height, weight, color);
                    }
                }
            });
        }
        // The disc lies below the dial, shaded under its top and left edges.
        let top: Fill = gradient::Linear::new(tl, Point::new(x, y + height * 0.42))
            .add_stop(0.0, rgba(Color::BLACK, self.shade))
            .add_stop(1.0, rgba(Color::BLACK, 0.0))
            .into();
        frame.fill_rectangle(tl, Size::new(width, height * 0.42), top);
        let left: Fill = gradient::Linear::new(tl, Point::new(x + width * 0.22, y))
            .add_stop(0.0, rgba(Color::BLACK, self.shade * 0.7))
            .add_stop(1.0, rgba(Color::BLACK, 0.0))
            .into();
        frame.fill_rectangle(tl, Size::new(width * 0.22, height), left);
    }
}

/// A date window in an applied frame of `metal`, its four polished bevels
/// sloping down to the aperture and lit from the top left, onto a disc of
/// colour `ground`. The figures are a `DateDisc`.
pub fn bevelled_date_window(
    frame: &mut Frame,
    center: Point,
    size: Size,
    metal: Metal,
    ground: Color,
) {
    let (hw, hh) = (size.width / 2.0, size.height / 2.0);
    let bevel = size.height * 0.20;
    let lip = bevel * 0.22;
    let corner = |sx: f32, sy: f32, grow: f32| {
        Point::new(center.x + sx * (hw + grow), center.y + sy * (hh + grow))
    };
    let rect = |grow: f32| {
        Path::new(|b| {
            b.move_to(corner(-1.0, -1.0, grow));
            b.line_to(corner(1.0, -1.0, grow));
            b.line_to(corner(1.0, 1.0, grow));
            b.line_to(corner(-1.0, 1.0, grow));
            b.close();
        })
    };

    // The shadow the raised frame casts on the dial.
    for (spread, alpha) in [(1.6, 0.07), (1.0, 0.14)] {
        let off = Vector::new(bevel * 0.22 * spread, bevel * 0.34 * spread);
        frame.with_save(|f| {
            f.translate(off);
            f.fill(&rect(bevel), rgba(Color::BLACK, alpha));
        });
    }

    // Flat polished lip around the outside, then the four bevels: each a
    // trapezoid from the lip's inner edge down to the aperture.
    frame.fill(&rect(bevel), lerp(metal.mid, metal.light, 0.45));
    let facet = |from: (f32, f32), to: (f32, f32), light: f32| {
        (
            Path::new(|b| {
                b.move_to(corner(from.0, from.1, bevel - lip));
                b.line_to(corner(to.0, to.1, bevel - lip));
                b.line_to(corner(to.0, to.1, 0.0));
                b.line_to(corner(from.0, from.1, 0.0));
                b.close();
            }),
            lerp(metal.dark, metal.light, light),
        )
    };
    // The bevels slope inwards, so those along the bottom and right face
    // the light and those under the top and left edges turn from it.
    for (path, color) in [
        facet((-1.0, -1.0), (1.0, -1.0), 0.22),
        facet((-1.0, -1.0), (-1.0, 1.0), 0.36),
        facet((1.0, -1.0), (1.0, 1.0), 0.80),
        facet((-1.0, 1.0), (1.0, 1.0), 0.97),
    ] {
        frame.fill(&path, color);
    }
    // Crisp edges: the outline, and the mitres where the bevels meet.
    let hairline = Stroke::default()
        .with_color(rgba(metal.dark, 0.55))
        .with_width(bevel * 0.07);
    frame.stroke(&rect(bevel), hairline);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        frame.stroke(
            &Path::line(corner(sx, sy, bevel - lip), corner(sx, sy, 0.0)),
            hairline,
        );
    }
    // The light catching the lip's top-left arris.
    frame.stroke(
        &Path::new(|b| {
            b.move_to(corner(-1.0, 1.0, bevel - lip * 0.5));
            b.line_to(corner(-1.0, -1.0, bevel - lip * 0.5));
            b.line_to(corner(1.0, -1.0, bevel - lip * 0.5));
        }),
        Stroke::default()
            .with_color(rgba(Color::WHITE, 0.55))
            .with_width(bevel * 0.08),
    );

    let tl = corner(-1.0, -1.0, 0.0);
    frame.fill_rectangle(tl, size, ground);
    frame.stroke(
        &rect(0.0),
        Stroke::default()
            .with_color(rgba(Color::BLACK, 0.45))
            .with_width(bevel * 0.06),
    );
}

// ------------------------------------------------------------ sans figures
//
// The bundled fonts are serif; sports and instrument dials want plain sans
// figures, so these are drawn as geometric strokes.

/// Width of each figure, in figure heights.
const FIGURE_W: f32 = 0.58;
const FIGURE_GAP: f32 = 0.20;

fn advance(d: char) -> f32 {
    if d == '1' { 0.40 } else { FIGURE_W }
}

/// Draws `digits` centred on `center`, `h` tall, in strokes `weight` figure
/// heights wide.
pub fn draw_number(
    frame: &mut Frame,
    digits: &str,
    center: Point,
    h: f32,
    weight: f32,
    color: Color,
) {
    let total: f32 = digits.chars().map(advance).sum::<f32>()
        + FIGURE_GAP * (digits.chars().count() as f32 - 1.0);
    let mut x = center.x - total * h / 2.0;
    let top = center.y - h / 2.0;
    let stroke = Stroke::default()
        .with_color(color)
        .with_width(h * weight)
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round);
    for d in digits.chars() {
        let origin = Point::new(x, top);
        frame.stroke(&Path::new(|b| figure(b, d, origin, h)), stroke);
        x += (advance(d) + FIGURE_GAP) * h;
    }
}

/// One figure in a box `h` tall whose top left is `o`. Coordinates below
/// are fractions of the height; angles are screen degrees (0 = right,
/// 90 = down).
fn figure(b: &mut Builder, d: char, o: Point, h: f32) {
    let p = |x: f32, y: f32| Point::new(o.x + x * h, o.y + y * h);
    let arc =
        |b: &mut Builder, cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32, join: bool| {
            const STEPS: usize = 32;
            for k in 0..=STEPS {
                let t = (from + (to - from) * k as f32 / STEPS as f32).to_radians();
                let q = p(cx + rx * t.cos(), cy + ry * t.sin());
                if k == 0 && !join {
                    b.move_to(q);
                } else {
                    b.line_to(q);
                }
            }
        };
    let w = FIGURE_W;
    match d {
        '0' => arc(b, w / 2.0, 0.5, w / 2.0, 0.5, 0.0, 360.0, false),
        '1' => {
            b.move_to(p(0.06, 0.20));
            b.line_to(p(0.28, 0.0));
            b.line_to(p(0.28, 1.0));
        }
        '2' => {
            arc(b, w / 2.0, 0.28, 0.28, 0.27, 195.0, 400.0, false);
            b.line_to(p(0.0, 1.0));
            b.line_to(p(w, 1.0));
        }
        '3' => {
            arc(b, w / 2.0, 0.26, 0.25, 0.25, 205.0, 450.0, false);
            arc(b, w / 2.0, 0.745, w / 2.0, 0.255, -90.0, 155.0, true);
        }
        '4' => {
            b.move_to(p(0.44, 1.0));
            b.line_to(p(0.44, 0.0));
            b.line_to(p(0.0, 0.68));
            b.line_to(p(w, 0.68));
        }
        '5' => {
            b.move_to(p(0.54, 0.0));
            b.line_to(p(0.08, 0.0));
            b.line_to(p(0.05, 0.47));
            arc(b, w / 2.0, 0.68, w / 2.0, 0.32, 222.0, 512.0, true);
        }
        '6' => {
            arc(b, w / 2.0, 0.70, w / 2.0, 0.30, 0.0, 360.0, false);
            b.move_to(p(0.50, 0.02));
            b.quadratic_curve_to(p(0.03, 0.25), p(0.0, 0.70));
        }
        '7' => {
            b.move_to(p(0.0, 0.0));
            b.line_to(p(w, 0.0));
            b.line_to(p(0.18, 1.0));
        }
        '8' => {
            arc(b, w / 2.0, 0.25, 0.24, 0.24, 0.0, 360.0, false);
            arc(b, w / 2.0, 0.73, w / 2.0, 0.27, 0.0, 360.0, false);
        }
        '9' => {
            arc(b, w / 2.0, 0.30, w / 2.0, 0.30, 0.0, 360.0, false);
            b.move_to(p(w, 0.30));
            b.quadratic_curve_to(p(0.55, 0.75), p(0.08, 0.98));
        }
        _ => {}
    }
}

// ------------------------------------------------------------ dial details

/// Centred text standing on the circle of `radius` around `center`: its top
/// points outwards, as on a chapter ring read from the centre of the dial.
#[allow(clippy::too_many_arguments)]
pub fn radial_label(
    frame: &mut Frame,
    content: &str,
    center: Point,
    radius: f32,
    angle: f32,
    size: f32,
    font: Font,
    color: Color,
) {
    let at = polar(center, radius, angle);
    frame.with_save(|f| {
        f.translate(Vector::new(at.x, at.y));
        f.rotate(angle);
        label(f, content, Point::ORIGIN, size, font, color);
    });
}

/// A ring of `count` small beads, the border between two dial finishes.
pub fn beads(frame: &mut Frame, center: Point, radius: f32, count: usize, size: f32, color: Color) {
    for i in 0..count {
        let a = i as f32 / count as f32 * TAU;
        frame.fill(&Path::circle(polar(center, radius, a), size), color);
    }
}

/// Parallel straight lines `pitch` apart covering the disc of `radius`
/// around `center`, each trimmed to the disc. `direction` is the angle of
/// the lines in radians clockwise from 12; `shift` moves the whole set
/// sideways, in pitches. The building block of engine-turned patterns.
#[allow(clippy::too_many_arguments)]
pub fn hatch(
    frame: &mut Frame,
    center: Point,
    radius: f32,
    direction: f32,
    pitch: f32,
    shift: f32,
    width: f32,
    color: Color,
) {
    let along = Vector::new(direction.sin(), -direction.cos());
    let across = Vector::new(along.y, -along.x);
    let n = (radius / pitch).ceil() as i32;
    let stroke = Stroke::default().with_color(color).with_width(width);
    for k in -n..=n {
        let d = (k as f32 + shift) * pitch;
        if d.abs() >= radius {
            continue;
        }
        let half = (radius * radius - d * d).sqrt();
        let mid = center + across * d;
        frame.stroke(&Path::line(mid - along * half, mid + along * half), stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALMON: Color = rgb(0xE4, 0xB6, 0x9E);
    const BLACK_DIAL: Color = rgb(0x1A, 0x1B, 0x1E);

    /// A dress watch keeps a light disc on any dial, in a tone of its own.
    #[test]
    fn a_light_date_disc_takes_its_tone_from_the_watch() {
        let on_salmon = DatePrint::light(SALMON, ROSE_GOLD, None, false);
        assert!(luminance(on_salmon.ground) > luminance(SALMON));
        assert!(on_salmon.ground.r > on_salmon.ground.b, "still warm");
        assert_eq!((on_salmon.ink, on_salmon.even), (INK, None));
        // On a dark dial: ivory beside gold, silvered beside steel.
        let gold = DatePrint::light(BLACK_DIAL, ROSE_GOLD, None, false).ground;
        let steel = DatePrint::light(BLACK_DIAL, STEEL, None, false).ground;
        assert!(luminance(gold) > 0.9 && luminance(steel) > 0.9);
        assert!(gold.r - gold.b > 0.05 && (steel.r - steel.b).abs() < 0.02);
    }

    /// Whatever the lettering, the figures read on the light disc.
    #[test]
    fn figures_stay_legible_on_a_light_date_disc() {
        let contrast = |print: DatePrint| luminance(print.ground) - luminance(print.ink);
        for metal in [YELLOW_GOLD, ROSE_GOLD, BLACK_STEEL] {
            let print = DatePrint::light(BLACK_DIAL, ROSE_GOLD, Some(metal), false);
            assert!(contrast(print) > 0.55, "{metal:?}");
        }
        // Gilt figures keep a little of their gold.
        let gilt = DatePrint::light(BLACK_DIAL, ROSE_GOLD, Some(YELLOW_GOLD), false).ink;
        assert!(gilt.r > gilt.b + 0.1);
        // A custom colour is printed as chosen, unless it would be lost.
        let navy = Metal::tinted([0x10, 0x20, 0x60]);
        let cream = Metal::tinted([0xF0, 0xE0, 0xA0]);
        assert_eq!(
            DatePrint::light(SALMON, ROSE_GOLD, Some(navy), true).ink,
            navy.mid
        );
        assert_eq!(
            DatePrint::light(BLACK_DIAL, ROSE_GOLD, Some(cream), true).ink,
            INK
        );
    }

    /// A sports watch has a disc of its dial's colour, printed like it.
    #[test]
    fn a_matched_date_disc_follows_the_dial() {
        let blue = rgb(0x1A, 0x34, 0x64);
        let print = DatePrint::matched(blue, Color::WHITE);
        assert!(luminance(print.ground) < luminance(blue));
        assert!(luminance(print.ground) > luminance(blue) * 0.9);
        assert_eq!((print.ink, print.even), (Color::WHITE, None));
    }

    #[test]
    fn a_roulette_disc_prints_even_days_in_red() {
        let disc = DatePrint::ROULETTE;
        assert_eq!(disc.ground, DATE_DISC_WHITE);
        for day in 1..=31u32 {
            let color = disc.figure(&day.to_string());
            if day % 2 == 0 {
                assert!(color.r > 0.7 && color.g < 0.2, "{day}");
            } else {
                assert_eq!(color, INK, "{day}");
            }
        }
        // Other discs print every day alike, and words are never days.
        assert_eq!(
            DatePrint::matched(BLACK_DIAL, Color::WHITE).figure("18"),
            Color::WHITE
        );
        assert_eq!(disc.figure("MAI"), INK);
    }
}
