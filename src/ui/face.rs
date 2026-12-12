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

use super::common::{Metal, PLATINUM, ROSE_GOLD, YELLOW_GOLD};
use super::{
    aviateur, bauhaus, email, grand, guilloche, nuit, octogone, opaline, plongeur, quantieme,
};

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

/// Everything a face can show at one instant.
pub struct Context<'a> {
    /// The user's choice of case metal; None keeps the face's own.
    pub case: Option<Metal>,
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
        vec![dial, moving.into_geometry()]
    }
}
