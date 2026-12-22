//! Watch faces: selection, and the canvas program that draws them.
//!
//! Each face draws two layers: a static dial (cached, redrawn only when what
//! it shows changes: date, day/night, moon position) and the moving parts
//! (hands, tourbillon). Hands at rest between beats and seated date discs
//! are kept from the previous frame; anything in motion is redrawn.

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry};
use iced::{Rectangle, Renderer, Theme};

use crate::complications::Calendar;
use crate::movement::Escapement;
use crate::movement::HandAngles;
use crate::time::Reading;
use std::cell::RefCell;
use std::time::Instant;

use super::common::{
    BLACK_STEEL, BLACK_STEEL_MATTE, BLACK_STEEL_POLISHED, BLUED_LIGHT, BLUED_STEEL, DateDisc,
    DatePrint, PLATINUM, ROSE_GOLD, Tint, YELLOW_GOLD, draw_cap, draw_metal_cap, lerp, luminance,
};
use super::{
    astronomique, aviateur, bauhaus, email, grand, guilloche, nuit, octogone, opaline, plongeur,
    quantieme,
};
use iced::{Color, Point};

pub use super::common::Metal;
pub use super::traced::Ground;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaceKind {
    /// White enamel, italic numerals, date, day/night.
    Email,
    /// Local daylight ring, silver moon and equation of time.
    Astronomique,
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
    pub const ALL: [FaceKind; 11] = [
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
        FaceKind::Astronomique,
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

    /// The face shows the date on one disc, which can be printed as a
    /// roulette. `date` says whether an optional window is shown. The
    /// Quantième's two discs each carry a figure of every kind of day.
    pub fn roulette_date(self, date: bool) -> bool {
        match self {
            FaceKind::Email | FaceKind::Octogone | FaceKind::Plongeur | FaceKind::Aviateur => true,
            FaceKind::Guilloche => date,
            _ => false,
        }
    }

    /// The case and the dial's ground, for the ray-traced renderer.
    pub fn ground(self, ctx: &Context) -> Ground {
        match self {
            FaceKind::Email => email::ground(ctx),
            FaceKind::Grande => grand::ground(ctx),
            FaceKind::Astronomique => astronomique::ground(ctx),
            FaceKind::Opaline => opaline::ground(ctx),
            FaceKind::Quantieme => quantieme::ground(ctx),
            FaceKind::Nuit => nuit::ground(ctx),
            FaceKind::Aviateur => aviateur::ground(ctx),
            FaceKind::Guilloche => guilloche::ground(ctx),
            FaceKind::Bauhaus => bauhaus::ground(ctx),
            FaceKind::Octogone => octogone::ground(ctx),
            FaceKind::Plongeur => plongeur::ground(ctx),
        }
    }

    /// Stable id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            FaceKind::Email => "email",
            FaceKind::Grande => "grande",
            FaceKind::Astronomique => "astronomique",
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
            FaceKind::Astronomique => "Astronomique",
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
            // Full local date for seasonal daylight, hourly phase for the moon.
            FaceKind::Astronomique => {
                ((reading.date.year() as u16 as u64) << 24)
                    | ((reading.date.day_of_year() as u64) << 12)
                    | ((southern as u64) << 11)
                    | (moon_age * 24.0) as u64
            }
            // The moon disc turns ~0.25° an hour: redraw hourly.
            FaceKind::Grande => {
                base | (reading.date.month() as u64) << 8
                    | (reading.date.weekday().to_monday_zero_offset() as u64) << 12
                    | ((moon_age * 24.0) as u64) << 16
                    | (southern as u64) << 32
                    | (crate::complications::CalendarJump::active(
                        reading.hour,
                        reading.minute,
                        reading.seconds,
                    ) as u64)
                        << 33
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

/// A custom colour as it is stored and typed: `#RRGGBB`.
pub fn hex_id([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// The colour `#RRGGBB` names, if it is exactly that.
pub fn parse_hex(id: &str) -> Option<[u8; 3]> {
    let hex = id.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

/// The metal of the case and of the dial furniture made to match it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaseMetal {
    /// Each face in the metal it was designed in.
    Original,
    Platinum,
    Gold,
    RoseGold,
    /// Blackened steel, polished.
    BlackSteel,
    /// Blackened steel, bead-blasted.
    MatteBlackSteel,
    MidnightBlue,
    Custom([u8; 3]),
}

impl CaseMetal {
    pub const ALL: [CaseMetal; 7] = [
        CaseMetal::Original,
        CaseMetal::Platinum,
        CaseMetal::Gold,
        CaseMetal::RoseGold,
        CaseMetal::BlackSteel,
        CaseMetal::MatteBlackSteel,
        CaseMetal::MidnightBlue,
    ];

    /// Stable id stored in settings.
    pub fn id(self) -> String {
        match self {
            CaseMetal::Original => "original",
            CaseMetal::Platinum => "platinum",
            CaseMetal::Gold => "gold",
            CaseMetal::RoseGold => "rose-gold",
            CaseMetal::BlackSteel => "black-steel",
            CaseMetal::MatteBlackSteel => "matte-black-steel",
            CaseMetal::MidnightBlue => "midnight-blue",
            CaseMetal::Custom(rgb) => return hex_id(rgb),
        }
        .into()
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if id.starts_with('#') {
            return parse_hex(id).map(Self::Custom);
        }
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            CaseMetal::Original => "Original",
            CaseMetal::Platinum => "Platinum",
            CaseMetal::Gold => "Gold",
            CaseMetal::RoseGold => "Rose Gold",
            CaseMetal::BlackSteel => "Black Steel",
            CaseMetal::MatteBlackSteel => "Matte Black Steel",
            CaseMetal::MidnightBlue => "Midnight Blue",
            CaseMetal::Custom(_) => "Custom color",
        }
    }

    /// None: leave each face its own metal.
    pub fn metal(self) -> Option<Metal> {
        match self {
            CaseMetal::Original => None,
            CaseMetal::Platinum => Some(PLATINUM),
            CaseMetal::Gold => Some(YELLOW_GOLD),
            CaseMetal::RoseGold => Some(ROSE_GOLD),
            CaseMetal::BlackSteel => Some(BLACK_STEEL_POLISHED),
            CaseMetal::MatteBlackSteel => Some(BLACK_STEEL_MATTE),
            CaseMetal::MidnightBlue => Some(Metal::tinted([0x19, 0x2E, 0x52])),
            CaseMetal::Custom(rgb) => Some(Metal::tinted(rgb)),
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
    /// Lacquered in any colour.
    Custom([u8; 3]),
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
    pub fn id(self) -> String {
        match self {
            Finish::Original => "original",
            Finish::Blued => "blued",
            Finish::Black => "black",
            Finish::Gold => "gold",
            Finish::RoseGold => "rose-gold",
            Finish::Custom(rgb) => return hex_id(rgb),
        }
        .into()
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if id.starts_with('#') {
            return parse_hex(id).map(Self::Custom);
        }
        Self::ALL.into_iter().find(|f| f.id() == id)
    }

    /// Dark enough to be lost on a dark dial.
    pub fn dark(self) -> bool {
        match self {
            Finish::Black | Finish::Blued => true,
            Finish::Custom(rgb) => luminance(Color::from_rgb8(rgb[0], rgb[1], rgb[2])) < 0.3,
            _ => false,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Finish::Original => "Original",
            Finish::Blued => "Blued steel",
            Finish::Black => "Black",
            Finish::Gold => "Gold",
            Finish::RoseGold => "Rose gold",
            Finish::Custom(_) => "Custom color",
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
            Finish::Custom(rgb) => Some(Metal::tinted(rgb)),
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
    Custom([u8; 3]),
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
    pub fn id(self) -> String {
        match self {
            DialColor::Original => "original",
            DialColor::White => "white",
            DialColor::Silver => "silver",
            DialColor::Champagne => "champagne",
            DialColor::Salmon => "salmon",
            DialColor::Black => "black",
            DialColor::Custom(rgb) => return hex_id(rgb),
        }
        .into()
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if id.starts_with('#') {
            return parse_hex(id).map(Self::Custom);
        }
        Self::ALL.into_iter().find(|d| d.id() == id)
    }

    /// Dark enough to want pale hands and lettering.
    pub fn dark(self) -> bool {
        self.color().is_some_and(|c| luminance(c) < 0.45)
    }

    pub fn name(self) -> &'static str {
        match self {
            DialColor::Original => "Original",
            DialColor::White => "White",
            DialColor::Silver => "Silver",
            DialColor::Champagne => "Champagne",
            DialColor::Salmon => "Salmon",
            DialColor::Black => "Black",
            DialColor::Custom(_) => "Custom color",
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
            DialColor::Custom([r, g, b]) => Some(rgb(r, g, b)),
        }
    }

    /// The dial is brushed metal, with a sunray sheen. White and black
    /// are lacquer or enamel, and have none; nor has a custom colour as
    /// pale or as dark as they are.
    pub fn sunray(self) -> bool {
        match self {
            DialColor::Original | DialColor::White | DialColor::Black => false,
            DialColor::Custom(rgb) => {
                (0.05..0.8).contains(&luminance(Color::from_rgb8(rgb[0], rgb[1], rgb[2])))
            }
            _ => true,
        }
    }
}

/// Everything a face can show at one instant.
#[derive(Clone)]
pub struct Context<'a> {
    pub design: super::case::Design,
    /// The user's choice of case metal; None keeps the face's own.
    pub case: Option<Metal>,
    /// The user's choice of finish for the hands.
    pub hands: Finish,
    /// The user's choice of finish for numerals, tracks and printed text.
    pub lettering: Finish,
    /// The user's choice of dial colour.
    pub dial: DialColor,
    /// How matte the case is, from 0 (as the metal comes) to 1 (blasted).
    pub matte: f32,
    /// How far light scatters beneath the dial's surface, 0..1.
    pub subsurface: f32,
    /// How much thicker than designed the hands are, from 0 (as designed)
    /// to 1 (the boldest).
    pub hand_weight: f32,
    /// The case and the dial's ground are ray-traced beneath this canvas:
    /// the face draws neither.
    pub traced: bool,
    pub lighting: super::traced::Lighting,
    /// Show the date window on faces where it is optional.
    pub date: bool,
    /// Print the date as a roulette disc, on faces with a single one.
    pub roulette: bool,
    pub now: jiff::Timestamp,
    pub reading: &'a Reading,
    pub angles: HandAngles,
    pub calendar: Calendar,
    /// Days since new moon.
    pub moon_age: f64,
    /// Southern-hemisphere city: the moon's lit side is mirrored.
    pub southern: bool,
    pub daylight: Option<&'a crate::solar::Daylight>,
    pub escapement: &'a Escapement,
}

impl Context<'_> {
    pub fn lighting(&self) -> super::traced::Lighting {
        if self.traced {
            self.lighting
        } else {
            super::traced::Lighting::default()
        }
    }

    /// The metal to draw the case in, given the one the face was designed in.
    pub fn case_metal(&self, designed: Metal) -> Metal {
        self.case.unwrap_or(designed).matted(self.matte)
    }

    /// The metal of applied indices, and of hands made to match the case,
    /// given the one the face was designed in. They follow the case,
    /// except a blackened one.
    pub fn furniture_metal(&self, designed: Metal) -> Metal {
        self.case.filter(|m| !m.blackened()).unwrap_or(designed)
    }

    /// How many times wider than designed a hand is drawn, where the
    /// boldest setting makes it `most` times as wide. Exactly 1 as
    /// designed.
    pub fn hand_gain(&self, most: f32) -> f32 {
        1.0 + (most - 1.0) * self.hand_weight
    }

    /// The gain of a tapered seconds needle at its tip. As designed the
    /// tip is under half a pixel on a small watch; a real one is up to
    /// three times as wide.
    pub fn fine(&self) -> f32 {
        self.hand_gain(3.0)
    }

    /// The colour of a seconds needle on a watch with hands in `metal`.
    /// As designed it is `thin`, a lighter or darker tone of the metal
    /// that keeps a hairline legible. A bolder needle shows that tone as
    /// a different colour from the other hands, so it takes theirs: fully
    /// from half the first 100% on.
    pub fn needle_color(&self, thin: Color, metal: Metal) -> Color {
        lerp(thin, metal.mid, (self.hand_weight * 2.0).min(1.0))
    }

    /// The gain of an hour or minute hand. They are broad already and
    /// gain less than a needle, to keep their shape.
    pub fn broad(&self) -> f32 {
        self.hand_gain(1.4)
    }

    /// The gain of the broadest hands: swords, propellers and batons that
    /// carry a luminous strip. They gain the least, to stay clear of the
    /// markers.
    pub fn stout(&self) -> f32 {
        self.hand_gain(1.25)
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

    /// The polished left flank of a pomme hand reflects a different
    /// strip of the room as the hand turns.
    pub fn pomme_glint(&self, angle: f64) -> (Color, f32) {
        (
            self.hand_glint(),
            self.lighting()
                .glint(angle as f32 - std::f32::consts::FRAC_PI_2),
        )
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

    /// The date disc of a dress watch, seen through a window in a dial of
    /// tone `dial` framed in or beside `metal`. It stays light whatever
    /// the dial, as the classic ones do, unless it is a roulette.
    pub fn light_date(&self, dial: Color, metal: Metal) -> DatePrint {
        if self.roulette {
            return DatePrint::ROULETTE;
        }
        let exact = matches!(self.lettering, Finish::Custom(_));
        DatePrint::light(dial, metal, self.lettering.metal(), exact)
    }

    /// The date disc of a sports watch, made to match a dial of tone
    /// `dial` printed in `print`, unless it is a roulette.
    pub fn matched_date(&self, dial: Color, print: Color) -> DatePrint {
        if self.roulette {
            return DatePrint::ROULETTE;
        }
        DatePrint::matched(dial, print)
    }

    /// The colour of lettering engraved on a dark part that is not the
    /// dial, such as a bezel's insert, given the one it was designed in.
    /// It takes the chosen finish, but does not follow the dial's colour.
    pub fn engraving(&self, designed: Color) -> Color {
        if let Some(exact) = self.exact_print(designed) {
            return exact;
        }
        self.lettering.metal().map_or(designed, |m| Color {
            a: designed.a,
            ..lerp(m.mid, m.light, 0.8)
        })
    }

    /// A custom lettering colour is printed as chosen, not adjusted to
    /// the dial as the metal finishes are.
    fn exact_print(&self, designed: Color) -> Option<Color> {
        match self.lettering {
            Finish::Custom([r, g, b]) => Some(Color {
                a: designed.a,
                ..Color::from_rgb8(r, g, b)
            }),
            _ => None,
        }
    }

    /// The colour of lettering, given the one the face was designed in.
    /// It follows the dial: pale on a dark one, dark on a light one. A
    /// chosen finish is lightened or deepened the same way, as gilt print
    /// would be to stay legible.
    pub fn print(&self, designed: Color) -> Color {
        let designed = self.dial_tint(designed).ink(designed);
        if let Some(exact) = self.exact_print(designed) {
            return exact;
        }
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

impl FaceKind {
    /// Whether something on this face moves between beats: the tourbillon,
    /// a date disc snapping over at midnight or a reserve hand being wound.
    pub fn animating(self, r: &Reading) -> bool {
        self == FaceKind::Grande || self.unsettled(r)
    }

    /// Whether the hands or discs are in motion apart from the beat.
    fn unsettled(self, r: &Reading) -> bool {
        use crate::complications as c;
        c::date_snapping(r.hour, r.minute, r.seconds)
            || match self {
                FaceKind::Aviateur => c::eight_day_winding(r.date, r.hour, r.minute, r.seconds),
                FaceKind::Quantieme => {
                    c::daily_winding(r.hour, r.minute, r.seconds)
                        || c::outsize_date_stepping(r.date, r.hour, r.minute, r.seconds)
                }
                _ => false,
            }
    }
}

/// Everything the moving layer of a resting watch depends on. Readings
/// that follow the time continuously are left out: they are redrawn on
/// each beat, eight times a second, when `reading.seconds` moves on.
#[derive(PartialEq)]
struct Pose {
    kind: FaceKind,
    design: super::case::Design,
    case: Option<Metal>,
    hands: Finish,
    lettering: Finish,
    dial: DialColor,
    matte: f32,
    subsurface: f32,
    hand_weight: f32,
    traced: bool,
    lighting: super::traced::Lighting,
    date: bool,
    /// `seconds` holds the beat the hand rests on.
    reading: Reading,
    southern: bool,
    daylight: Option<crate::solar::Daylight>,
}

impl Pose {
    /// None while anything is in motion, including the seconds hand as it
    /// settles after a beat.
    fn resting(kind: FaceKind, ctx: &Context) -> Option<Self> {
        let r = ctx.reading;
        if kind.unsettled(r) || ctx.escapement.rest_delay(r.seconds).is_zero() {
            return None;
        }
        Some(Self {
            kind,
            design: ctx.design,
            case: ctx.case,
            hands: ctx.hands,
            lettering: ctx.lettering,
            dial: ctx.dial,
            matte: ctx.matte,
            subsurface: ctx.subsurface,
            hand_weight: ctx.hand_weight,
            traced: ctx.traced,
            lighting: ctx.lighting,
            date: ctx.date,
            reading: Reading {
                seconds: ctx.escapement.beat(r.seconds),
                ..r.clone()
            },
            southern: ctx.southern,
            daylight: ctx.daylight.cloned(),
        })
    }
}

/// Geometry one canvas keeps between frames.
#[derive(Default)]
pub struct Kept {
    hands: canvas::Cache,
    pose: RefCell<Option<Pose>>,
    discs: RefCell<Vec<(DateDisc, canvas::Cache)>>,
}

/// Canvas program for one watch.
pub struct WatchFace<'a, Message> {
    pub tick: Option<Tick<Message>>,
    pub kind: FaceKind,
    pub dial: &'a canvas::Cache,
    pub ctx: Context<'a>,
}

impl<Message> canvas::Program<Message> for WatchFace<'_, Message> {
    type State = Kept;

    fn update(
        &self,
        _: &mut Kept,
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
        kept: &Kept,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        // iced can fall back to tiny-skia even after a GPU was detected.
        // Its shader primitive is a no-op, so draw the full vector ground.
        let fallback;
        let ctx = if self.ctx.traced && matches!(renderer, Renderer::Secondary(_)) {
            fallback = Context {
                traced: false,
                ..self.ctx.clone()
            };
            &fallback
        } else {
            &self.ctx
        };
        let dial = self.dial.draw(renderer, bounds.size(), |f| {
            match self.kind {
                FaceKind::Email => email::draw_dial(f, ctx),
                FaceKind::Grande => grand::draw_dial(f, ctx),
                FaceKind::Astronomique => astronomique::draw_dial(f, ctx),
                FaceKind::Opaline => opaline::draw_dial(f, ctx),
                FaceKind::Quantieme => quantieme::draw_dial(f, ctx),
                FaceKind::Nuit => nuit::draw_dial(f, ctx),
                FaceKind::Aviateur => aviateur::draw_dial(f, ctx),
                FaceKind::Guilloche => guilloche::draw_dial(f, ctx),
                FaceKind::Bauhaus => bauhaus::draw_dial(f, ctx),
                FaceKind::Octogone => octogone::draw_dial(f, ctx),
                FaceKind::Plongeur => plongeur::draw_dial(f, ctx),
            }
            if ctx.design.has_crown() {
                ctx.design.draw_crown(f, self.kind.ground(ctx).case);
            }
        });
        let hands = |f: &mut Frame| match self.kind {
            FaceKind::Email => email::draw_moving(f, ctx),
            FaceKind::Grande => grand::draw_moving(f, ctx),
            FaceKind::Astronomique => astronomique::draw_moving(f, ctx),
            FaceKind::Opaline => opaline::draw_moving(f, ctx),
            FaceKind::Quantieme => quantieme::draw_moving(f, ctx),
            FaceKind::Nuit => nuit::draw_moving(f, ctx),
            FaceKind::Aviateur => aviateur::draw_moving(f, ctx),
            FaceKind::Guilloche => guilloche::draw_moving(f, ctx),
            FaceKind::Bauhaus => bauhaus::draw_moving(f, ctx),
            FaceKind::Octogone => octogone::draw_moving(f, ctx),
            FaceKind::Plongeur => plongeur::draw_moving(f, ctx),
        };
        // Between beats nothing moves: reuse the tessellated hands.
        let moving = match Pose::resting(self.kind, ctx) {
            Some(pose) => {
                let mut held = kept.pose.borrow_mut();
                if held.as_ref() != Some(&pose) {
                    kept.hands.clear();
                    *held = Some(pose);
                }
                kept.hands.draw(renderer, bounds.size(), hands)
            }
            None => {
                kept.pose.take();
                let mut frame = Frame::new(renderer, bounds.size());
                hands(&mut frame);
                frame.into_geometry()
            }
        };
        // Date discs turn between the dial and the hands, each seen only
        // through its aperture.
        let size = bounds.size();
        let discs = match self.kind {
            FaceKind::Email => email::date_discs(size, ctx),
            FaceKind::Quantieme => quantieme::date_discs(size, ctx),
            FaceKind::Aviateur => aviateur::date_discs(size, ctx),
            FaceKind::Guilloche => guilloche::date_discs(size, ctx),
            FaceKind::Octogone => octogone::date_discs(size, ctx),
            FaceKind::Plongeur => plongeur::date_discs(size, ctx),
            FaceKind::Grande => grand::date_discs(size, ctx),
            FaceKind::Astronomique | FaceKind::Opaline | FaceKind::Nuit | FaceKind::Bauhaus => {
                Vec::new()
            }
        };
        let mut layers = vec![dial];
        // A seated disc changes once a day. Its figures are drawn as
        // shapes, so keep them rather than outline them every frame.
        let mut held = kept.discs.borrow_mut();
        held.truncate(discs.len());
        for (i, disc) in discs.into_iter().enumerate() {
            match held.get_mut(i) {
                Some((shown, cache)) if *shown != disc => {
                    cache.clear();
                    *shown = disc;
                }
                Some(_) => {}
                None => held.push((disc, canvas::Cache::new())),
            }
            let (disc, cache) = &held[i];
            layers.push(cache.draw_with_bounds(renderer, disc.aperture(), |f| disc.draw(f)));
        }
        if self.kind == FaceKind::Grande {
            let mut frame = Frame::new(renderer, size);
            grand::draw_running(&mut frame, ctx);
            layers.push(frame.into_geometry());
        }
        layers.push(moving);
        layers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hands are kept from one frame to the next only while they rest on
    /// the same beat and nothing else on the face is in motion.
    #[test]
    fn hands_rest_between_beats() {
        let esc = Escapement::default();
        let reading = |hour, seconds| Reading {
            hour,
            minute: 0,
            seconds,
            date: jiff::civil::date(2026, 5, 18),
            day_delta: 0,
            offset_seconds: 0,
        };
        let pose = |kind: FaceKind, r: &Reading| {
            let ctx = Context {
                design: kind.design(false),
                case: None,
                hands: Finish::default(),
                lettering: Finish::default(),
                dial: DialColor::default(),
                matte: 0.0,
                subsurface: 0.0,
                hand_weight: 0.0,
                traced: false,
                lighting: Default::default(),
                date: false,
                roulette: false,
                now: jiff::Timestamp::UNIX_EPOCH,
                reading: r,
                angles: crate::movement::hand_angles(r.hour, r.minute, r.seconds, &esc),
                calendar: Calendar::new(r.date),
                moon_age: 0.0,
                southern: false,
                daylight: None,
                escapement: &esc,
            };
            Pose::resting(kind, &ctx)
        };
        // Settled on a beat: the same pose until the next one.
        let rest = pose(FaceKind::Email, &reading(12, 30.05));
        assert!(rest.is_some());
        assert!(rest == pose(FaceKind::Email, &reading(12, 30.11)));
        assert!(rest != pose(FaceKind::Email, &reading(12, 30.18)));
        // Still recoiling from the beat.
        assert!(pose(FaceKind::Email, &reading(12, 30.13)).is_none());
        // A date disc snapping over, and a reserve hand being wound.
        assert!(pose(FaceKind::Email, &reading(0, 0.05)).is_none());
        assert!(pose(FaceKind::Quantieme, &reading(8, 0.05)).is_none());
        // The Grande's hands rest while its tourbillon turns.
        assert!(pose(FaceKind::Grande, &reading(12, 30.05)).is_some());
        assert!(FaceKind::Grande.animating(&reading(12, 30.05)));
        assert!(!FaceKind::Email.animating(&reading(12, 30.05)));
    }

    /// Only a date on one disc can alternate its colours: the Quantième's
    /// tens and units turn apart, and the Grande's date is a hand.
    #[test]
    fn a_roulette_needs_a_single_date_disc() {
        let offered: Vec<_> = FaceKind::ALL
            .into_iter()
            .filter(|face| face.roulette_date(true))
            .collect();
        assert_eq!(
            offered,
            [
                FaceKind::Email,
                FaceKind::Guilloche,
                FaceKind::Octogone,
                FaceKind::Plongeur,
                FaceKind::Aviateur
            ]
        );
        // Guilloché's window is optional.
        assert!(!FaceKind::Guilloche.roulette_date(false));
        assert!(FaceKind::Octogone.roulette_date(false));
    }

    #[test]
    fn case_ids_round_trip() {
        for case in CaseMetal::ALL
            .into_iter()
            .chain([CaseMetal::Custom([1, 127, 254])])
        {
            assert_eq!(CaseMetal::from_id(&case.id()), Some(case));
        }
        for invalid in ["#123", "#abcdef00", "#GG0000", "#+12345", "123456"] {
            assert_eq!(CaseMetal::from_id(invalid), None);
        }
    }

    /// Blasting a metal dulls it without changing its colour.
    /// A minute hand's tip rests at its track and never passes the far
    /// side of it. The hour hand is about two thirds as long.
    #[test]
    fn hands_are_in_watchmaking_proportion() {
        use crate::ui::{
            astronomique, aviateur, bauhaus, email, grand, guilloche, nuit, octogone, opaline,
            plongeur, quantieme,
        };
        for (name, h) in [
            ("email", email::HANDS),
            ("guilloche", guilloche::HANDS),
            ("grande", grand::HANDS),
            ("nuit", nuit::HANDS),
            ("opaline", opaline::HANDS),
            ("bauhaus", bauhaus::HANDS),
            ("octogone", octogone::HANDS),
            ("plongeur", plongeur::HANDS),
            ("aviateur", aviateur::HANDS),
            ("quantieme", quantieme::HANDS),
            ("astronomique", astronomique::HANDS),
        ] {
            let gap = h.track - h.minute;
            assert!(
                (-0.045..=0.03).contains(&gap),
                "{name}: minute tip {gap} from its track"
            );
            let ratio = h.hour / h.minute;
            assert!(
                (0.60..=0.70).contains(&ratio),
                "{name}: hour to minute {ratio}"
            );
        }
    }

    #[test]
    fn a_matte_metal_keeps_its_colour() {
        use super::super::common::luminance;
        let (polished, matte) = (YELLOW_GOLD, YELLOW_GOLD.matted(1.0));
        assert_eq!(YELLOW_GOLD.matted(0.0), polished);
        assert_eq!(matte.mid, polished.mid);
        assert!(matte.polish < 0.2);
        assert!(luminance(matte.light) < luminance(polished.light));
        assert!(luminance(matte.dark) > luminance(polished.dark));
    }

    /// Dark cases leave hands and indices in the designed metal.
    #[test]
    fn black_cases_keep_the_designed_furniture() {
        for case in CaseMetal::ALL {
            let black = matches!(
                case,
                CaseMetal::BlackSteel | CaseMetal::MatteBlackSteel | CaseMetal::MidnightBlue
            );
            if let Some(metal) = case.metal() {
                assert_eq!(metal.blackened(), black, "{case}");
            }
        }
    }

    #[test]
    fn custom_colours_round_trip_for_every_part() {
        assert_eq!(
            Finish::from_id("#1A2b3C"),
            Some(Finish::Custom([0x1A, 0x2B, 0x3C]))
        );
        assert_eq!(Finish::Custom([0x1A, 0x2B, 0x3C]).id(), "#1A2B3C");
        assert_eq!(
            DialColor::from_id("#004040"),
            Some(DialColor::Custom([0, 0x40, 0x40]))
        );
        assert_eq!(DialColor::Custom([0, 0x40, 0x40]).id(), "#004040");
        for bad in ["#12345", "#GGGGGG", "#1234567", "teal"] {
            assert_eq!(Finish::from_id(bad), None);
            assert_eq!(DialColor::from_id(bad), None);
        }
        assert_eq!(Finish::from_id("blued"), Some(Finish::Blued));
        assert_eq!(DialColor::from_id("salmon"), Some(DialColor::Salmon));
        // Dark ones are known as such, for the contrast warning.
        assert!(Finish::Custom([10, 10, 40]).dark() && !Finish::Custom([240, 200, 40]).dark());
        assert!(DialColor::Custom([0, 0x40, 0x40]).dark() && !DialColor::Custom([250; 3]).dark());
    }
}
