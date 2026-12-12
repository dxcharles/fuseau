//! Watch faces: selection, and the canvas program that draws them.
//!
//! Each face draws two layers: a static dial (cached, redrawn only when what
//! it shows changes: date, day/night, moon position) and the moving parts
//! (hands, tourbillon), redrawn every frame.

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry};
use iced::{Rectangle, Renderer, Theme};

use crate::complications::Calendar;
use crate::movement::Escapement;
use crate::movement::HandAngles;
use crate::time::Reading;
use std::time::Instant;

use super::common::{
    BLACK_STEEL, BLUED_LIGHT, BLUED_STEEL, PLATINUM, ROSE_GOLD, Tint, YELLOW_GOLD, draw_cap,
    draw_metal_cap, lerp,
};
use super::{
    aviateur, bauhaus, email, grand, guilloche, nuit, octogone, opaline, plongeur, quantieme,
};
use iced::{Color, Point};

pub use super::common::Metal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaceKind {
    /// White enamel, italic numerals, date, day/night.
    Email,
    /// Perpetual calendar, moon phase and one-minute tourbillon.
    Grande,
    /// Yellow gold dress watch: applied batons, dauphine hands, small seconds.
    Opaline,
    /// Outsize date, off-centre time dial, power reserve.
    Quantieme,
    /// Aventurine night-sky dial, white gold.
    Nuit,
    /// Large pilot's watch: black dial, luminous numerals, eight-day reserve.
    Aviateur,
    /// Engine-turned silver dial, Roman chapter ring, off-centre seconds.
    Guilloche,
    /// Functionalist steel watch: hairline numerals, slim blued hands.
    Bauhaus,
    /// Steel sports watch: octagonal bezel, embossed blue dial.
    Octogone,
    /// Diver's watch: timing bezel, luminous markers, sword hands.
    Plongeur,
}

impl FaceKind {
    pub const ALL: [FaceKind; 10] = [
        FaceKind::Email,
        FaceKind::Guilloche,
        FaceKind::Opaline,
        FaceKind::Quantieme,
        FaceKind::Nuit,
        FaceKind::Bauhaus,
        FaceKind::Octogone,
        FaceKind::Plongeur,
        FaceKind::Aviateur,
        FaceKind::Grande,
    ];

    /// The face's dial can be given another colour. Nuit's aventurine
    /// glass is the face.
    pub fn dial_colors(self) -> bool {
        self != FaceKind::Nuit
    }

    /// The face has a date window the user can show or hide.
    pub fn optional_date(self) -> bool {
        self == FaceKind::Guilloche
    }

    /// Stable id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            FaceKind::Email => "email",
            FaceKind::Grande => "grande",
            FaceKind::Opaline => "opaline",
            FaceKind::Quantieme => "quantieme",
            FaceKind::Nuit => "nuit",
            FaceKind::Aviateur => "aviateur",
            FaceKind::Guilloche => "guilloche",
            FaceKind::Bauhaus => "bauhaus",
            FaceKind::Octogone => "octogone",
            FaceKind::Plongeur => "plongeur",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            FaceKind::Email => "Émail",
            FaceKind::Grande => "Grande Complication",
            FaceKind::Opaline => "Opaline",
            FaceKind::Quantieme => "Quantième",
            FaceKind::Nuit => "Nuit",
            FaceKind::Aviateur => "Aviateur",
            FaceKind::Guilloche => "Guilloché",
            FaceKind::Bauhaus => "Bauhaus",
            FaceKind::Octogone => "Octogone",
            FaceKind::Plongeur => "Plongeur",
        }
    }

    /// Changes whenever this face's static dial must be redrawn.
    pub fn dial_key(self, reading: &Reading, moon_age: f64, southern: bool) -> u64 {
        let base = (reading.day_of_month() as u64) << 1 | reading.is_day() as u64;
        match self {
            FaceKind::Email
            | FaceKind::Opaline
            | FaceKind::Quantieme
            | FaceKind::Nuit
            | FaceKind::Aviateur
            | FaceKind::Guilloche
            | FaceKind::Bauhaus
            | FaceKind::Octogone
            | FaceKind::Plongeur => base,
            // The moon disc turns ~0.25° an hour: redraw hourly.
            FaceKind::Grande => {
                base | (reading.date.month() as u64) << 8
                    | (reading.date.weekday().to_monday_zero_offset() as u64) << 12
                    | ((moon_age * 24.0) as u64) << 16
                    | (southern as u64) << 32
            }
        }
    }
}

/// Shown in the face dropdowns.
impl std::fmt::Display for FaceKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The metal of the case and of the dial furniture made to match it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaseMetal {
    /// Each face in the metal it was designed in.
    Original,
    Platinum,
    Gold,
    RoseGold,
}

impl CaseMetal {
    pub const ALL: [CaseMetal; 4] = [
        CaseMetal::Original,
        CaseMetal::Platinum,
        CaseMetal::Gold,
        CaseMetal::RoseGold,
    ];

    /// Stable id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            CaseMetal::Original => "original",
            CaseMetal::Platinum => "platinum",
            CaseMetal::Gold => "gold",
            CaseMetal::RoseGold => "rose-gold",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            CaseMetal::Original => "Original",
            CaseMetal::Platinum => "Platinum",
            CaseMetal::Gold => "Gold",
            CaseMetal::RoseGold => "Rose Gold",
        }
    }

    /// None: leave each face its own metal.
    pub fn metal(self) -> Option<Metal> {
        match self {
            CaseMetal::Original => None,
            CaseMetal::Platinum => Some(PLATINUM),
            CaseMetal::Gold => Some(YELLOW_GOLD),
            CaseMetal::RoseGold => Some(ROSE_GOLD),
        }
    }
}

/// Shown in the case dropdown.
impl std::fmt::Display for CaseMetal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The finish of a watch's hands, or of the lettering printed on its dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Finish {
    /// As the face was designed.
    #[default]
    Original,
    Blued,
    Black,
    Gold,
    RoseGold,
}

impl Finish {
    pub const ALL: [Finish; 5] = [
        Finish::Original,
        Finish::Blued,
        Finish::Black,
        Finish::Gold,
        Finish::RoseGold,
    ];

    /// The finishes offered for lettering: blued print reads poorly.
    pub const LETTERING: [Finish; 4] = [
        Finish::Original,
        Finish::Black,
        Finish::Gold,
        Finish::RoseGold,
    ];

    /// Stable id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            Finish::Original => "original",
            Finish::Blued => "blued",
            Finish::Black => "black",
            Finish::Gold => "gold",
            Finish::RoseGold => "rose-gold",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Finish::Original => "Original",
            Finish::Blued => "Blued steel",
            Finish::Black => "Black",
            Finish::Gold => "Gold",
            Finish::RoseGold => "Rose gold",
        }
    }

    /// None: leave the face its own.
    pub fn metal(self) -> Option<Metal> {
        match self {
            Finish::Original => None,
            Finish::Blued => Some(BLUED_STEEL),
            Finish::Black => Some(BLACK_STEEL),
            Finish::Gold => Some(YELLOW_GOLD),
            Finish::RoseGold => Some(ROSE_GOLD),
        }
    }
}

/// The colour of a watch's dial, among those fine watches are made in:
/// white, silvered, a tone to match a gold or rose-gold case, or black.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DialColor {
    /// As the face was designed.
    #[default]
    Original,
    White,
    Silver,
    Champagne,
    Salmon,
    Black,
}

impl DialColor {
    pub const ALL: [DialColor; 6] = [
        DialColor::Original,
        DialColor::White,
        DialColor::Silver,
        DialColor::Champagne,
        DialColor::Salmon,
        DialColor::Black,
    ];

    /// Stable id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            DialColor::Original => "original",
            DialColor::White => "white",
            DialColor::Silver => "silver",
            DialColor::Champagne => "champagne",
            DialColor::Salmon => "salmon",
            DialColor::Black => "black",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            DialColor::Original => "Original",
            DialColor::White => "White",
            DialColor::Silver => "Silver",
            DialColor::Champagne => "Champagne",
            DialColor::Salmon => "Salmon",
            DialColor::Black => "Black",
        }
    }

    /// None: leave the face its own.
    pub fn color(self) -> Option<Color> {
        let rgb = |r: u8, g: u8, b: u8| Color::from_rgb8(r, g, b);
        match self {
            DialColor::Original => None,
            DialColor::White => Some(rgb(0xFA, 0xF8, 0xF2)),
            DialColor::Silver => Some(rgb(0xDC, 0xDD, 0xD9)),
            DialColor::Champagne => Some(rgb(0xE4, 0xD3, 0xA8)),
            DialColor::Salmon => Some(rgb(0xE4, 0xB6, 0x9E)),
            DialColor::Black => Some(rgb(0x1A, 0x1B, 0x1E)),
        }
    }

    /// The dial is brushed metal, with a sunray sheen. White and black
    /// are lacquer or enamel, and have none.
    pub fn sunray(self) -> bool {
        !matches!(
            self,
            DialColor::Original | DialColor::White | DialColor::Black
        )
    }
}

/// Everything a face can show at one instant.
pub struct Context<'a> {
    /// The user's choice of case metal; None keeps the face's own.
    pub case: Option<Metal>,
    /// The user's choice of finish for the hands.
    pub hands: Finish,
    /// The user's choice of finish for numerals, tracks and printed text.
    pub lettering: Finish,
    /// The user's choice of dial colour.
    pub dial: DialColor,
    /// Show the date window on faces where it is optional.
    pub date: bool,
    pub reading: &'a Reading,
    pub angles: HandAngles,
    pub calendar: Calendar,
    /// Days since new moon.
    pub moon_age: f64,
    /// Southern-hemisphere city: the moon's lit side is mirrored.
    pub southern: bool,
    pub escapement: &'a Escapement,
}

impl Context<'_> {
    /// The metal to draw the case in, given the one the face was designed in.
    pub fn case_metal(&self, designed: Metal) -> Metal {
        self.case.unwrap_or(designed)
    }

    /// The metal of faceted hands, given the one the face was designed in.
    pub fn hand_metal(&self, designed: Metal) -> Metal {
        self.hands.metal().unwrap_or(designed)
    }

    /// The colour of flat hands, given the one the face was designed in.
    pub fn hand_color(&self, designed: Color) -> Color {
        self.hands.metal().map_or(designed, |m| m.mid)
    }

    /// The light caught by the polished flank of a flat hand. Flat hands
    /// are blued steel unless the user chose otherwise.
    pub fn hand_glint(&self) -> Color {
        self.hands.metal().map_or(BLUED_LIGHT, |m| m.light)
    }

    /// The cap over the pivot of hands designed in blued steel.
    pub fn hand_cap(&self, frame: &mut Frame, at: Point, radius: f32) {
        match self.hands.metal() {
            None => draw_cap(frame, at, radius),
            Some(metal) => draw_metal_cap(frame, at, radius, metal),
        }
    }

    /// How far a hand's luminous panel is inset from its edges (0..1),
    /// given the inset it was designed with. A chosen finish gets a slim
    /// panel, so the hand reads in that finish and not as lume.
    pub fn lume_inset(&self, designed: f32) -> f32 {
        match self.hands {
            Finish::Original => designed,
            _ => 0.5 + designed / 2.0,
        }
    }

    /// Recolours the dial, given the main tone the face was designed in.
    pub fn dial_tint(&self, designed: Color) -> Tint {
        Tint::new(self.dial.color(), self.dial.sunray(), designed)
    }

    /// The colour of lettering, given the one the face was designed in.
    /// It follows the dial: pale on a dark one, dark on a light one. A
    /// chosen finish is lightened or deepened the same way, as gilt print
    /// would be to stay legible.
    pub fn print(&self, designed: Color) -> Color {
        let designed = self.dial_tint(designed).ink(designed);
        let Some(m) = self.lettering.metal() else {
            return designed;
        };
        let on_dark = designed.r + designed.g + designed.b > 1.5;
        let tone = if on_dark {
            lerp(m.mid, m.light, 0.8)
        } else {
            lerp(m.mid, m.dark, 0.5)
        };
        Color {
            a: designed.a,
            ..tone
        }
    }
}

pub type Tick<Message> = (Instant, fn(Instant) -> Message);

/// Canvas program for one watch.
pub struct WatchFace<'a, Message> {
    pub tick: Option<Tick<Message>>,
    pub kind: FaceKind,
    pub dial: &'a canvas::Cache,
    pub ctx: Context<'a>,
}

impl<Message> canvas::Program<Message> for WatchFace<'_, Message> {
    type State = ();

    fn update(
        &self,
        _: &mut (),
        event: &iced::Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<iced::widget::Action<Message>> {
        let (next, tick) = self.tick?;
        let iced::Event::Window(iced::window::Event::RedrawRequested(at)) = event else {
            return None;
        };
        // iced may re-deliver the same event after updating the view.
        // Never advance twice for one frame.
        use iced::widget::Action;
        Some(match at.cmp(&next) {
            std::cmp::Ordering::Less => Action::request_redraw_at(next),
            std::cmp::Ordering::Equal => Action::request_redraw(),
            std::cmp::Ordering::Greater => Action::publish(tick(*at)),
        })
    }

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let dial = self
            .dial
            .draw(renderer, bounds.size(), |f| match self.kind {
                FaceKind::Email => email::draw_dial(f, &self.ctx),
                FaceKind::Grande => grand::draw_dial(f, &self.ctx),
                FaceKind::Opaline => opaline::draw_dial(f, &self.ctx),
                FaceKind::Quantieme => quantieme::draw_dial(f, &self.ctx),
                FaceKind::Nuit => nuit::draw_dial(f, &self.ctx),
                FaceKind::Aviateur => aviateur::draw_dial(f, &self.ctx),
                FaceKind::Guilloche => guilloche::draw_dial(f, &self.ctx),
                FaceKind::Bauhaus => bauhaus::draw_dial(f, &self.ctx),
                FaceKind::Octogone => octogone::draw_dial(f, &self.ctx),
                FaceKind::Plongeur => plongeur::draw_dial(f, &self.ctx),
            });
        let mut moving = Frame::new(renderer, bounds.size());
        match self.kind {
            FaceKind::Email => email::draw_moving(&mut moving, &self.ctx),
            FaceKind::Grande => grand::draw_moving(&mut moving, &self.ctx),
            FaceKind::Opaline => opaline::draw_moving(&mut moving, &self.ctx),
            FaceKind::Quantieme => quantieme::draw_moving(&mut moving, &self.ctx),
            FaceKind::Nuit => nuit::draw_moving(&mut moving, &self.ctx),
            FaceKind::Aviateur => aviateur::draw_moving(&mut moving, &self.ctx),
            FaceKind::Guilloche => guilloche::draw_moving(&mut moving, &self.ctx),
            FaceKind::Bauhaus => bauhaus::draw_moving(&mut moving, &self.ctx),
            FaceKind::Octogone => octogone::draw_moving(&mut moving, &self.ctx),
            FaceKind::Plongeur => plongeur::draw_moving(&mut moving, &self.ctx),
        }
        // Date discs turn between the dial and the hands, each seen only
        // through its aperture.
        let size = bounds.size();
        let discs = match self.kind {
            FaceKind::Email => email::date_discs(size, &self.ctx),
            FaceKind::Quantieme => quantieme::date_discs(size, &self.ctx),
            FaceKind::Aviateur => aviateur::date_discs(size, &self.ctx),
            FaceKind::Guilloche => guilloche::date_discs(size, &self.ctx),
            FaceKind::Octogone => octogone::date_discs(size, &self.ctx),
            FaceKind::Plongeur => plongeur::date_discs(size, &self.ctx),
            FaceKind::Grande | FaceKind::Opaline | FaceKind::Nuit | FaceKind::Bauhaus => Vec::new(),
        };
        let mut layers = vec![dial];
        for disc in discs {
            let mut frame = Frame::with_bounds(renderer, disc.aperture());
            disc.draw(&mut frame);
            layers.push(frame.into_geometry());
        }
        layers.push(moving.into_geometry());
        layers
    }
}
