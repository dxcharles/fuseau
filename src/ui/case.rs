//! Radial cross sections shared by the canvas and ray tracer. Dimensions
//! are fractions of the space between the crystal seat and the outer edge.
//! Each band ends at a radius and sweeps between two normal angles (radians).
use super::common::*;
use super::face::FaceKind;
use iced::widget::canvas::{Frame, Path, Stroke, gradient};
use iced::{Color, Point, Size};
use std::f32::consts::{FRAC_PI_4, TAU};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Surface {
    Mirror,
    Satin,
    Brushed,
    Recess,
    Reeded(u16),
}
use Surface::*;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Band(f32, f32, f32, Surface);

const SEAT: Band = Band(0.04, -1.16, -1.16, Recess);
const LIP: Band = Band(0.145, -0.85, -0.16, Mirror);
const EDGE: Band = Band(1., 0.72, 1.07, Mirror);

// A double rounded moulding with a narrow valley between the two beads.
const EMAIL: &[Band] = &[
    SEAT,
    LIP,
    Band(0.53, -0.17, 0.96, Mirror),
    Band(0.58, 1.17, 1.17, Recess),
    Band(0.94, -0.38, 0.93, Mirror),
    EDGE,
];
// Let the polished, gently rolled bezel frame the engraved dial.
// Only a sliver of the coin edge on the case side is visible head-on.
const GUILLOCHE: &[Band] = &[
    SEAT,
    LIP,
    Band(0.31, -0.14, 0.18, Mirror),
    Band(0.62, 0.18, 0.44, Satin),
    Band(0.74, 0.44, 0.83, Mirror),
    Band(0.79, 1.14, 1.14, Recess),
    Band(0.95, 0.54, 0.76, Reeded(168)),
    EDGE,
];
const OPALINE: &[Band] = &[
    SEAT,
    LIP,
    Band(0.8, -0.02, 0.41, Mirror),
    Band(0.9, 0.44, 0.97, Mirror),
    Band(0.94, 1.12, 1.12, Recess),
    EDGE,
];
const QUANTIEME: &[Band] = &[
    SEAT,
    LIP,
    Band(0.41, 0.10, 0.18, Satin),
    Band(0.53, 0.63, 0.75, Mirror),
    Band(0.60, 1.16, 1.16, Recess),
    Band(0.88, 0.18, 0.27, Brushed),
    EDGE,
];
const NUIT: &[Band] = &[
    SEAT,
    Band(0.62, -0.75, 0.01, Mirror),
    Band(0.82, 0.04, 0.14, Satin),
    Band(0.91, 0.24, 0.61, Mirror),
    EDGE,
];
const BAUHAUS: &[Band] = &[
    SEAT,
    Band(0.19, -0.60, -0.55, Mirror),
    Band(0.86, 0.075, 0.08, Brushed),
    Band(1., 0.75, 0.82, Mirror),
];
const GRANDE: &[Band] = &[
    SEAT,
    LIP,
    Band(0.54, -0.10, 1.02, Mirror),
    Band(0.60, 1.20, 1.20, Recess),
    Band(0.81, 0.045, 0.83, Mirror),
    Band(0.94, 0.19, 0.21, Brushed),
    EDGE,
];
const ASTRONOMIQUE: &[Band] = &[
    SEAT,
    LIP,
    Band(0.24, -0.15, 0.42, Mirror),
    Band(0.623, 0.52, 0.13, Satin),
    Band(0.698, 0.38, 0.97, Mirror),
    Band(0.766, 1.24, 1.24, Recess),
    Band(0.93, 0.15, 0.17, Brushed),
    EDGE,
];
// Narrow, uninterrupted pilot bezel. Keep the knurling on the crown.
const AVIATEUR: &[Band] = &[
    Band(0.075, -1.0, -1.0, Recess),
    Band(0.21, -0.76, -0.38, Satin),
    Band(0.58, 0.04, 0.09, Brushed),
    Band(0.80, 0.45, 0.72, Mirror),
    Band(0.86, 1.12, 1.12, Recess),
    Band(0.96, 0.26, 0.35, Brushed),
    EDGE,
];
// A slim retaining rim above the diver's grip. The broad lands
// between the scallops are independent of the 60 minute marks.
const PLONGEUR: &[Band] = &[
    SEAT,
    LIP,
    Band(0.30, 0.15, 0.25, Brushed),
    Band(0.42, 0.36, 0.65, Mirror),
    Band(0.48, 1.12, 1.12, Recess),
    Band(0.94, 0.46, 0.80, Reeded(40)),
    EDGE,
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Crown {
    Dress,
    Pilot,
    Guarded,
    Faceted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Design {
    pub(super) radius: f32,
    pub(super) opening: f32,
    bands: &'static [Band],
    crown: Option<Crown>,
}

impl FaceKind {
    pub fn design(self, crowns: bool) -> Design {
        let bands = match self {
            Self::Email => EMAIL,
            Self::Guilloche => GUILLOCHE,
            Self::Opaline => OPALINE,
            Self::Quantieme => QUANTIEME,
            Self::Nuit => NUIT,
            Self::Bauhaus => BAUHAUS,
            Self::Grande => GRANDE,
            Self::Astronomique => ASTRONOMIQUE,
            Self::Aviateur => AVIATEUR,
            Self::Plongeur => PLONGEUR,
            Self::Octogone => &[],
        };
        let opening = match self {
            Self::Guilloche => 0.906,
            Self::Plongeur => 0.925,
            Self::Bauhaus => 0.947,
            Self::Aviateur => 0.913,
            Self::Nuit => 0.917,
            Self::Opaline => 0.902,
            _ => 0.86,
        };
        let crown = match self {
            _ if !crowns => None,
            Self::Octogone => Some(Crown::Faceted),
            Self::Aviateur => Some(Crown::Pilot),
            Self::Plongeur => Some(Crown::Guarded),
            _ => Some(Crown::Dress),
        };
        let radius = match crown {
            Some(Crown::Pilot) => 0.82,
            Some(Crown::Guarded) => 0.885,
            Some(Crown::Dress) => 0.90,
            // The flat side of Octogone already leaves room for its crown.
            Some(Crown::Faceted) | None => 0.93,
        };
        Design {
            radius,
            opening,
            bands,
            crown,
        }
    }
}

// Matches the uniform array in traced.wgsl. No shader-side face IDs.
pub(super) const MAX_BANDS: usize = 8;
impl Design {
    pub(super) fn uniforms(self) -> [[f32; 4]; MAX_BANDS] {
        let mut data = [[1., 0., 0., 0.]; MAX_BANDS];
        for (i, &Band(end, a, b, finish)) in self.bands.iter().enumerate() {
            let code = match finish {
                Recess => -1.,
                Mirror => 0.,
                Satin => 1.,
                Brushed => 2.,
                Reeded(count) => count as f32,
            };
            data[i] = [end, a, b, code];
        }
        data
    }

    pub(super) fn geom(self, size: Size) -> Geom {
        let case = size.width.min(size.height) * 0.5 * self.radius;
        Geom {
            case,
            dial: case * self.opening,
            ..Geom::new(size)
        }
    }

    pub(super) fn draw_case(self, frame: &mut Frame, g: &Geom, metal: Metal) {
        for i in 0..10 {
            let t = i as f32 / 10.;
            frame.fill(
                &Path::circle(
                    Point::new(g.c.x + g.case * 0.012, g.c.y + g.case * 0.030),
                    g.case * (1.0 + 0.04 * t),
                ),
                rgba(Color::BLACK, 0.06 * (1.0 - t)),
            );
        }
        frame.fill(
            &Path::circle(g.c, g.case),
            metal_bands(g.c, g.case, metal, false),
        );
        let mut inner = g.dial;
        let mut shadow = false;
        for &Band(end, a, b, surface) in self.bands {
            let outer = g.dial + (g.case - g.dial) * end;
            let width = outer - inner;
            // Sample the changing reflection across a curved band. Keep
            // flat surfaces cheap even at editor size.
            let n = ((a - b).abs() * width).ceil().clamp(1., 12.) as usize;
            for i in 0..n {
                let t = (i as f32 + 0.5) / n as f32;
                let tilt = a + (b - a) * t * t * (3. - 2. * t);
                let r = inner + t * width;
                let paint = reflection(g.c, r, metal, tilt, surface);
                ring(frame, g.c, r, width / n as f32 + 0.38, paint);
            }
            if shadow && width > 1. {
                let w = width.min(g.case * 0.018);
                stroke_ring(
                    frame,
                    g.c,
                    inner + w * 0.23,
                    w * 0.46,
                    rgba(Color::BLACK, 0.23),
                );
                stroke_ring(
                    frame,
                    g.c,
                    inner + w * 0.62,
                    w * 0.32,
                    rgba(Color::BLACK, 0.09),
                );
            }
            match surface {
                Reeded(count) => reeds(frame, g, metal, inner, outer, count),
                Brushed | Satin => {
                    for i in 0..(width / 2.2) as usize {
                        let at = inner + i as f32 * 2.2 + 0.7;
                        stroke_ring(frame, g.c, at, 0.62, rgba(metal.light, 0.20));
                        stroke_ring(frame, g.c, at + 0.8, 0.62, rgba(metal.dark, 0.15));
                    }
                }
                _ => {}
            }
            shadow = surface == Recess;
            inner = outer;
        }
        stroke_ring(
            frame,
            g.c,
            g.case * 0.998,
            g.case * 0.004,
            rgba(metal.dark, 0.7),
        );
        feather(frame, &Path::circle(g.c, g.case), metal.dark);
    }
}

fn stroke_ring(frame: &mut Frame, c: Point, r: f32, w: f32, color: Color) {
    frame.stroke(
        &Path::circle(c, r),
        Stroke::default().with_width(w).with_color(color),
    );
}

// A strip light and the dark flag beside it. As the normal turns, the
// reflection crosses the strip. A matte finish softens the transitions.
fn reflection(c: Point, r: f32, m: Metal, tilt: f32, surface: Surface) -> gradient::Linear {
    let angle = FRAC_PI_4 + 0.53 * tilt;
    let (x, y) = (r * angle.cos(), r * angle.sin());
    let first = Point::new(c.x - x, c.y - y);
    let last = Point::new(c.x + x, c.y + y);
    let mut paint = if tilt < 0. {
        gradient::Linear::new(last, first)
    } else {
        gradient::Linear::new(first, last)
    };
    let gloss = m.polish
        * match surface {
            Mirror => 1.,
            Satin => 0.52,
            Brushed => 0.24,
            _ => 0.14,
        };
    let fall = (tilt.abs() / 1.15).clamp(0., 1.);
    let light = m.glint(0.50 * gloss);
    let base = lerp(m.mid, m.dark, fall * fall * 0.73);
    let shade = lerp(m.dark, Color::BLACK, 0.22);
    let peak = 0.08 + 0.29 * fall;
    for (pos, colour) in [
        (0., lerp(light, base, fall)),
        (peak * 0.78, base),
        (peak, light),
        (peak + 0.075, shade),
        (0.53, base),
        (0.74, shade),
        (0.86, lerp(base, light, 0.68)),
        (1., shade),
    ] {
        let muted = lerp(
            lerp(m.light, base, 0.24 + 0.6 * fall),
            lerp(base, shade, 0.67),
            pos,
        );
        let col = if surface == Recess {
            lerp(m.dark, Color::BLACK, 0.61)
        } else {
            lerp(muted, colour, gloss)
        };
        paint = paint.add_stop(pos, col);
    }
    paint
}

fn reeds(frame: &mut Frame, g: &Geom, metal: Metal, inner: f32, outer: f32, count: u16) {
    let step = TAU / f32::from(count);
    let pitch = inner * step;
    if pitch < 2.0 {
        return;
    }
    let strength = (0.26 + 0.54 * metal.polish)
        * ((pitch - 2.) / 2.).min(1.)
        * ((outer - inner) / 3.0).min(1.);
    for (sign, color) in [
        (-1., rgba(Color::BLACK, 0.57 * strength)),
        (1., rgba(metal.glint(0.3), 0.68 * strength)),
    ] {
        let path = Path::new(|b| {
            for i in 0..count {
                let a = f32::from(i) * step;
                let flank = sign * (a + FRAC_PI_4).cos().signum() * step * 0.16;
                b.move_to(g.polar(inner, a));
                b.line_to(g.polar(outer, a));
                b.line_to(g.polar(outer, a + flank * 1.16));
                b.line_to(g.polar(inner, a + flank * 0.38));
                b.close();
            }
        });
        frame.fill(&path, color);
    }
}

// The silhouette sits outside the crystal on both renderers. Fit the crown
// into the tile itself, so it cannot be clipped by a neighbour or a picker.
impl Design {
    pub(super) fn has_crown(self) -> bool {
        self.crown.is_some()
    }
    pub(super) fn draw_crown(self, frame: &mut Frame, metal: Metal) {
        let Some(kind) = self.crown else { return };
        let g = self.geom(frame.size());
        let r = g.case;
        let at = |x: f32, y: f32| Point::new(g.c.x + r * (1. + x), g.c.y + r * y);
        let (width, height, teeth) = match kind {
            Crown::Dress => (0.086, 0.096, 12),
            Crown::Guarded => (0.108, 0.111, 10),
            Crown::Pilot => return pilot_crown(frame, &g, metal),
            Crown::Faceted => return super::octogone::draw_crown(frame, &g, metal),
        };
        let bright = metal.glint(0.42 * metal.polish);
        let dark = lerp(metal.dark, Color::BLACK, 0.43);
        let paint = gradient::Linear::new(at(0., -height), at(0., height))
            .add_stop(0., metal.dark)
            .add_stop(0.13, metal.light)
            .add_stop(0.26, bright)
            .add_stop(0.44, metal.mid)
            .add_stop(0.75, dark)
            .add_stop(0.9, metal.mid)
            .add_stop(1., metal.dark);
        frame.fill_rectangle(
            at(-0.004, -height * 0.68),
            Size::new(r * width * 0.6, r * height * 1.36),
            paint,
        );
        if kind == Crown::Guarded {
            for dir in [-1., 1.] {
                let guard = Path::new(|b| {
                    b.move_to(at(-0.031, 0.242 * dir));
                    b.line_to(at(0.075, 0.17 * dir));
                    b.line_to(at(0.082, 0.119 * dir));
                    b.line_to(at(-0.009, 0.119 * dir));
                    b.close();
                });
                frame.fill(
                    &guard,
                    metal_fill(
                        at(0.03, 0.17 * dir),
                        r * 0.07,
                        [metal.light, metal.mid, metal.dark],
                        false,
                    ),
                );
                frame.stroke(
                    &guard,
                    Stroke::default()
                        .with_color(rgba(dark, 0.8))
                        .with_width(r * 0.005),
                );
            }
        }
        let ends = |v: f32| {
            let inset = v.abs().powi(10) * 0.32;
            (
                at(width * (0.15 + inset * 0.35), height * v),
                at(width * (1. - inset * 0.33), height * v),
            )
        };
        let outline = Path::new(|b| {
            b.move_to(ends(-1.).0);
            for j in 0..=32 {
                b.line_to(ends(j as f32 / 16. - 1.).1);
            }
            for j in (0..=32).rev() {
                b.line_to(ends(j as f32 / 16. - 1.).0);
            }
            b.close();
        });
        frame.fill(&outline, paint);
        let groove = height * r / teeth as f32;
        if groove > 0.45 {
            for i in 1..teeth {
                let y = -(std::f32::consts::PI * i as f32 / teeth as f32).cos();
                for (shift, color) in [(0., rgba(dark, 0.72)), (-0.72, rgba(bright, 0.5))] {
                    let (a, b) = ends((y + shift / teeth as f32).clamp(-1., 1.));
                    frame.stroke(
                        &Path::line(a, b),
                        Stroke::default()
                            .with_color(color)
                            .with_width(groove * 0.64),
                    );
                }
            }
        }
        frame.stroke(
            &outline,
            Stroke::default()
                .with_color(rgba(dark, 0.85))
                .with_width(r * 0.004),
        );
    }
}

/// A turned pilot crown. The grooves flare from the neck, bend over the
/// widest part of the cone and narrow again at the polished end cap.
fn pilot_crown(frame: &mut Frame, g: &Geom, m: Metal) {
    let r = g.case;
    let at = |x: f32, y: f32| Point::new(g.c.x + r * (1. + x), g.c.y + r * y);
    let shadow = lerp(m.dark, Color::BLACK, 0.48);
    let bright = m.glint(0.4 * m.polish);
    let collar = |h: f32| {
        gradient::Linear::new(at(0., -h), at(0., h))
            .add_stop(0., shadow)
            .add_stop(0.17, bright)
            .add_stop(0.38, m.mid)
            .add_stop(0.7, shadow)
            .add_stop(0.95, m.light)
            .add_stop(1., m.dark)
    };
    for (start, end, height) in [
        (-0.005, 0.044, 0.087),
        (0.014, 0.031, 0.099),
        (0.173, 0.197, 0.12),
    ] {
        frame.fill_rectangle(
            at(start, -height),
            Size::new(r * (end - start), 2. * height * r),
            collar(height),
        );
    }
    // Cross sections in case radii. The valley of each flute is set
    // slightly inside the crest, giving a toothed silhouette at the poles.
    let sections = [
        (0.036, 0.102),
        (0.125, 0.188),
        (0.141, 0.190),
        (0.187, 0.135),
    ];
    // A continuous backing prevents subpixel gaps between opposing facets
    // from showing through on a light or transparent window.
    frame.fill(
        &Path::new(|path| {
            path.move_to(at(sections[0].0, 0.));
            for &(x, h) in &sections {
                path.line_to(at(x, -h * 0.965));
            }
            for &(x, h) in sections.iter().rev() {
                path.line_to(at(x, h * 0.965));
            }
            path.close();
        }),
        collar(0.19),
    );
    let flutes = if r < 120. { 10 } else { 15 };
    let point = |i: usize, step: f32, depth: f32| {
        let (x, h) = sections[i];
        let y = -(std::f32::consts::PI * step / flutes as f32).cos();
        at(x, h * depth * y)
    };
    for i in 0..sections.len() - 1 {
        for k in 0..flutes {
            let t = k as f32;
            let p = point(i, t, 0.965);
            let q = point(i + 1, t, 0.965);
            let a = point(i, t + 0.44, 1.);
            let b = point(i + 1, t + 0.44, 1.);
            let c = point(i, t + 1., 0.965);
            let d = point(i + 1, t + 1., 0.965);
            let y = (t + 0.5) / flutes as f32;
            let strip = |v: f32| (1. - (y - v).abs() * 5.0).max(0.);
            let light = match i {
                0 => 0.35 + 0.60 * strip(0.27) + 0.14 * strip(0.79),
                1 => 0.42 + 0.55 * strip(0.35),
                _ => 0.16 + 0.37 * strip(0.18) + 0.24 * strip(0.87),
            };
            let ridge = lerp(m.mid, bright, light * (0.6 + 0.4 * m.polish));
            let valley = lerp(shadow, m.mid, light * 0.65 + 0.32 * (1. - m.polish));
            for (corners, color) in [([p, q, b, a], ridge), ([a, b, d, c], valley)] {
                frame.fill(
                    &Path::new(|path| {
                        path.move_to(corners[0]);
                        for corner in &corners[1..] {
                            path.line_to(*corner);
                        }
                        path.close();
                    }),
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_cover_the_bezel_and_fit_the_shader() {
        for face in FaceKind::ALL {
            let design = face.design(false);
            assert!(!design.has_crown());
            assert!(face.design(true).has_crown());
            if face == FaceKind::Octogone {
                assert_eq!(design.radius, face.design(true).radius);
                assert!(design.bands.is_empty());
                continue;
            }
            assert!(design.bands.len() <= MAX_BANDS);
            let mut previous = 0.;
            for &Band(end, _, _, _) in design.bands {
                assert!(end > previous, "{face}");
                previous = end;
            }
            assert_eq!(previous, 1., "{face}");
            assert_eq!(design.uniforms()[design.bands.len() - 1][0], 1.);
            let g = design.geom(Size::new(300., 300.));
            assert!((g.dial / g.case - design.opening).abs() < 0.00001);
        }
    }
}
