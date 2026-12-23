//! User settings, persisted as RON in the platform config directory:
//! macOS `~/Library/Application Support/Fuseau`, Linux `~/.config/fuseau`,
//! Windows `%APPDATA%\Fuseau\config`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::geo::{self, City};

/// Keep the system frame available even on desktops that support integration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TitleBar {
    #[default]
    Automatic,
    Integrated,
    System,
}

impl std::fmt::Display for TitleBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Automatic => "Automatic",
            Self::Integrated => "Integrated",
            Self::System => "System",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchConfig {
    pub id: u64,
    pub city: City,
    /// User rename; None shows the city name.
    #[serde(default)]
    pub label: Option<String>,
    /// Face override; None uses the global face (M3).
    #[serde(default)]
    pub face: Option<String>,
    /// Case metal override; None uses the global case metal.
    #[serde(default)]
    pub case: Option<String>,
    /// Finish of the hands; None leaves them as the face was designed.
    #[serde(default)]
    pub hands: Option<String>,
    /// Finish of the dial lettering; None leaves it as designed.
    #[serde(default)]
    pub lettering: Option<String>,
    /// Dial colour; None leaves the dial as the face was designed.
    #[serde(default)]
    pub dial: Option<String>,
    /// Show the date window on faces where it is optional (Guilloché).
    #[serde(default)]
    pub date: bool,
    /// Print the date as a roulette disc, the even days in red, on faces
    /// that show it on a single disc.
    #[serde(default)]
    pub roulette: bool,
    /// How matte the case is, 0..=1; None uses the global level.
    #[serde(default)]
    pub matte: Option<f32>,
    /// How far light scatters beneath the dial, 0..=1; None uses the
    /// global level.
    #[serde(default)]
    pub subsurface: Option<f32>,
    /// How much thicker than designed the hands are, 0..=1; None uses the
    /// global level.
    #[serde(default)]
    pub hand_weight: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "version")]
    pub version: u32,
    /// The city the first watch is named after. None: name it after the
    /// system time zone.
    #[serde(default)]
    pub home: Option<City>,
    #[serde(default)]
    pub watches: Vec<WatchConfig>,
    /// How many of those watches come before the home watch in the grid:
    /// 0 puts it first.
    #[serde(default)]
    pub home_slot: usize,
    /// Face for every watch without its own override.
    #[serde(default = "default_face")]
    pub face: String,
    /// Face override for the home watch.
    #[serde(default)]
    pub home_face: Option<String>,
    #[serde(default)]
    pub size: WatchSize,
    /// Window colour theme id.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Case metal id for every watch without its own override; "original"
    /// leaves each face its own.
    #[serde(default = "default_case")]
    pub case: String,
    /// Case metal override for the home watch.
    #[serde(default)]
    pub home_case: Option<String>,
    /// Finish of the home watch's hands.
    #[serde(default)]
    pub home_hands: Option<String>,
    /// Finish of the home watch's dial lettering.
    #[serde(default)]
    pub home_lettering: Option<String>,
    /// Dial colour of the home watch.
    #[serde(default)]
    pub home_dial: Option<String>,
    /// Show the optional date window on the home watch.
    #[serde(default)]
    pub home_date: bool,
    /// Print the home watch's date as a roulette disc.
    #[serde(default)]
    pub home_roulette: bool,
    /// How solid the window background is: 1 opaque, lower lets the
    /// desktop show through around the watches.
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// How matte every case is: 0 leaves each metal as it comes, 1 is
    /// fully blasted.
    #[serde(default = "default_matte")]
    pub matte: f32,
    /// The home watch's own matte level.
    #[serde(default)]
    pub home_matte: Option<f32>,
    /// How far light scatters beneath every dial's surface: 0 leaves the
    /// dials opaque, 1 is the most translucent.
    #[serde(default)]
    pub subsurface: f32,
    /// The home watch's own subsurface level.
    #[serde(default)]
    pub home_subsurface: Option<f32>,
    /// How much thicker than designed every watch's hands are: 0 leaves
    /// them as designed, 1 is the boldest.
    #[serde(default)]
    pub hand_weight: f32,
    /// The home watch's own hand thickness.
    #[serde(default)]
    pub home_hand_weight: Option<f32>,
    /// Light the cases and dials by ray tracing, where there is a GPU.
    #[serde(default)]
    pub ray_traced: bool,
    /// Fit a winding crown on every case, including the software renderer.
    #[serde(default)]
    pub winding_crowns: bool,
    /// The room the ray-traced cases mirror: "studio" is computed, the
    /// others are photographed ones.
    #[serde(default = "default_room")]
    pub room: String,
    /// Extra diffusion shared by all ray-traced rooms, from 0 to 1.
    #[serde(default = "default_lighting_softness")]
    pub lighting_softness: f32,
    /// Hide the menu row until the pointer is at the top edge.
    #[serde(default)]
    pub auto_hide: bool,
    #[serde(default)]
    pub title_bar: TitleBar,
    /// Keep the settings for every watch and the window in the menu row.
    #[serde(default)]
    pub full_menu: bool,
    /// Show quick styling controls over a watch after the pointer rests.
    #[serde(default)]
    pub hover_menu: bool,
    /// Ask GitHub, at most once a day, whether a newer Fuseau is out.
    #[serde(default = "yes")]
    pub check_updates: bool,
    /// The most frames drawn in a second: one of `FRAME_RATES`.
    #[serde(default = "default_frame_rate")]
    pub frame_rate: u32,
    /// Size of everything in the window, as a percentage of what the
    /// system asks for: one of `SCALES`. Linux only.
    #[serde(default)]
    pub scale: Scale,
    /// The window's width and height when it last came to rest neither
    /// maximized nor minimized, in the system's logical pixels; None opens
    /// it at the default size.
    #[serde(default)]
    pub window: Option<(f32, f32)>,
    /// Where that window's top left corner was; None leaves the system to
    /// place it, as Wayland always does.
    #[serde(default)]
    pub window_corner: Option<Corner>,
    /// The window was maximized when it was last seen. It opens maximized,
    /// and goes back to the size and place above.
    #[serde(default)]
    pub window_maximized: bool,
    /// The monitors the window was last seen on. While they are the same,
    /// it opens where it was even if part of it is on none of them.
    /// Windows only.
    #[serde(default)]
    pub window_monitors: Vec<Monitor>,
}

/// A monitor's left, top, width and height on the desktop, in device
/// pixels, and its dots per inch: 96 at a scale of 100%.
pub type Monitor = (i32, i32, i32, i32, u32);

/// The window's top left corner, as the system reported it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Corner {
    /// In the system's logical pixels on the monitor the window was on.
    pub x: f32,
    pub y: f32,
    /// Device pixels to one of those logical pixels. Windows and X11 lay a
    /// desktop out in device pixels, so it takes both to find the place
    /// again among monitors of different scales.
    pub scale: f32,
}

/// The size of the window on first run, and its least size.
pub const DEFAULT_WINDOW: (f32, f32) = (1400.0, 900.0);
pub const MIN_WINDOW: (f32, f32) = (340.0, 360.0);

/// A size for the interface, in percent of the system's own scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Scale(pub u32);

/// The sizes on offer. X11 has no setting of its own for this: the
/// toolkit works a scale out from the size the monitor reports, and a
/// remote desktop or a television reports one that makes everything far
/// too large or too small.
pub const SCALES: [Scale; 8] = [
    Scale(50),
    Scale(67),
    Scale(75),
    Scale(90),
    Scale(100),
    Scale(125),
    Scale(150),
    Scale(200),
];

impl Default for Scale {
    fn default() -> Self {
        Self(100)
    }
}

impl std::fmt::Display for Scale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}%", self.0)
    }
}

/// The frame-rate caps on offer. Fewer frames cost less CPU and battery;
/// more show the tourbillon and each beat's recoil more smoothly.
pub const FRAME_RATES: [u32; 3] = [30, 60, 120];

fn default_frame_rate() -> u32 {
    60
}

fn version() -> u32 {
    1
}

fn default_theme() -> String {
    "graphite".into()
}

fn yes() -> bool {
    true
}

fn default_opacity() -> f32 {
    1.0
}

/// Below this the labels are lost against whatever is behind the window.
pub const MIN_OPACITY: f32 = 0.2;

/// The boldest hand thickness: 2 is shown as 200%. Past it the shapes
/// stop reading as hands: a seconds needle would be as wide as its
/// counterweight.
pub const MAX_HAND_WEIGHT: f32 = 2.0;

/// A mirror polish all over reads as too shiny; real cases mix polished
/// and satin surfaces.
fn default_matte() -> f32 {
    0.4
}

fn default_room() -> String {
    "studio".into()
}

fn default_lighting_softness() -> f32 {
    0.5
}

fn default_case() -> String {
    "original".into()
}

fn default_face() -> String {
    "email".into()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WatchSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl WatchSize {
    pub const ALL: [WatchSize; 3] = [WatchSize::Small, WatchSize::Medium, WatchSize::Large];

    pub fn pixels(self) -> f32 {
        match self {
            WatchSize::Small => 230.0,
            WatchSize::Medium => 300.0,
            WatchSize::Large => 440.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WatchSize::Small => "S",
            WatchSize::Medium => "M",
            WatchSize::Large => "L",
        }
    }
}

/// First-run world: the system zone plus a spread of major cities.
const DEFAULT_CITIES: &[(&str, &str, &str)] = &[
    ("London", "Europe/London", "guilloche"),
    ("New York City", "America/New_York", "octogone"),
    ("Tokyo", "Asia/Tokyo", "nuit"),
    ("Beijing", "Asia/Shanghai", "opaline"),
    ("Chennai", "Asia/Kolkata", "grande"),
    ("Kolkata", "Asia/Kolkata", "quantieme"),
    ("Kathmandu", "Asia/Kathmandu", "aviateur"),
];

/// Look a city up by exact name within a zone; fall back to a bare zone.
pub fn find_city(name: &str, tz: &str) -> City {
    geo::db()
        .search(name, 20)
        .into_iter()
        .map(|h| h.city)
        .find(|c| c.tz == tz && geo::fold(&c.name) == geo::fold(name))
        .unwrap_or_else(|| City {
            name: name.to_string(),
            ..City::zone(tz)
        })
}

impl Settings {
    pub fn first_run() -> Self {
        let watches = DEFAULT_CITIES
            .iter()
            .enumerate()
            .map(|(i, (name, tz, face))| WatchConfig {
                id: i as u64 + 1,
                city: find_city(name, tz),
                label: None,
                face: Some((*face).into()),
                case: None,
                hands: None,
                lettering: None,
                dial: None,
                date: false,
                roulette: false,
                matte: None,
                subsurface: None,
                hand_weight: None,
            })
            .collect();
        Self {
            version: version(),
            home: None,
            watches,
            home_slot: 0,
            face: default_face(),
            home_face: None,
            size: WatchSize::default(),
            theme: default_theme(),
            case: default_case(),
            home_case: None,
            home_hands: None,
            home_lettering: None,
            home_dial: None,
            home_date: false,
            home_roulette: false,
            opacity: default_opacity(),
            matte: default_matte(),
            subsurface: 0.0,
            home_matte: None,
            home_subsurface: None,
            hand_weight: 0.0,
            home_hand_weight: None,
            ray_traced: false,
            winding_crowns: false,
            room: default_room(),
            lighting_softness: default_lighting_softness(),
            auto_hide: false,
            title_bar: TitleBar::default(),
            full_menu: false,
            hover_menu: false,
            check_updates: true,
            frame_rate: default_frame_rate(),
            scale: Scale::default(),
            window: None,
            window_corner: None,
            window_maximized: false,
            window_monitors: Vec::new(),
        }
    }

    /// The size to open the window at: the one it had last, where the
    /// file holds a usable one.
    pub fn window_size(&self) -> (f32, f32) {
        match self.window {
            Some((w, h)) if w.is_finite() && h.is_finite() => (
                w.clamp(MIN_WINDOW.0, 16384.0),
                h.clamp(MIN_WINDOW.1, 16384.0),
            ),
            _ => DEFAULT_WINDOW,
        }
    }

    /// Where the window's corner was last, where the file holds a place a
    /// desktop could have.
    pub fn corner(&self) -> Option<Corner> {
        self.window_corner
            .filter(|c| c.x.abs() <= 1e6 && c.y.abs() <= 1e6 && (0.25..=16.0).contains(&c.scale))
    }

    /// The interface size on offer nearest the saved one.
    pub fn interface_scale(&self) -> Scale {
        SCALES
            .into_iter()
            .min_by_key(|scale| scale.0.abs_diff(self.scale.0))
            .unwrap_or_default()
    }

    /// What to multiply the system's scale by. Only Linux offers the
    /// setting: elsewhere the system's scale is the user's own choice, and
    /// the native title bars measure the window by it.
    pub fn scale_factor(&self) -> f32 {
        if cfg!(target_os = "linux") {
            self.interface_scale().0 as f32 / 100.
        } else {
            1.
        }
    }

    pub fn next_id(&self) -> u64 {
        self.watches.iter().map(|w| w.id).max().unwrap_or(0) + 1
    }

    /// Everything under the gear back as it first was: the look shared by
    /// all watches, and the window. The clocks stay: which cities, in what
    /// order, their names, and the look each was given on its own.
    pub fn reset_shared(&mut self) {
        self.replace_shared(Self::first_run());
    }

    /// Undo a reset without overwriting later edits to a watch.
    pub fn replace_shared(&mut self, fresh: Self) {
        *self = Self {
            home: self.home.take(),
            watches: std::mem::take(&mut self.watches),
            home_slot: self.home_slot,
            home_face: self.home_face.take(),
            home_case: self.home_case.take(),
            home_hands: self.home_hands.take(),
            home_lettering: self.home_lettering.take(),
            home_dial: self.home_dial.take(),
            home_date: self.home_date,
            home_roulette: self.home_roulette,
            home_matte: self.home_matte,
            home_subsurface: self.home_subsurface,
            home_hand_weight: self.home_hand_weight,
            window: self.window,
            window_corner: self.window_corner,
            window_maximized: self.window_maximized,
            window_monitors: std::mem::take(&mut self.window_monitors),
            ..fresh
        };
    }

    fn path() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("FUSEAU_CONFIG_DIR") {
            return Some(PathBuf::from(dir).join("settings.ron"));
        }
        directories::ProjectDirs::from("", "", "Fuseau")
            .map(|d| d.config_dir().join("settings.ron"))
    }

    /// Only a missing file means first run. On any other error the caller
    /// must keep the original intact, even after subsequent UI edits.
    pub fn load() -> std::io::Result<Self> {
        match Self::path() {
            Some(path) => Self::read(&path),
            None => Err(std::io::Error::other("No configuration directory")),
        }
    }

    fn read(path: &std::path::Path) -> std::io::Result<Self> {
        use std::io::{Error, ErrorKind};
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::first_run()),
            Err(e) => return Err(e),
        };
        let settings: Self =
            ron::from_str(&text).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
        if settings.version > version() {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "Settings from a newer Fuseau version",
            ));
        }
        Ok(settings)
    }

    /// Write atomically: temp file, then rename over the old one.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(std::io::Error::other)?;
        let tmp = path.with_extension("ron.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_follows_system_zone() {
        let s = Settings::first_run();
        assert_eq!(s.lighting_softness, 0.5);
        assert!(s.home.is_none());
        assert_eq!(s.watches.len(), DEFAULT_CITIES.len());
        assert_eq!(s.watches[4].city.name, "Chennai");
        assert_eq!(s.watches[4].city.region, "Tamil Nadu");
    }

    #[test]
    fn missing_invalid_and_future_files_are_distinct() {
        let dir = std::env::temp_dir().join(format!("fuseau-settings-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.ron");
        assert_eq!(Settings::read(&path).unwrap(), Settings::first_run());
        for bytes in [b"\xff\xfe".as_slice(), b"broken(", b"(version: 42)"] {
            std::fs::write(&path, bytes).unwrap();
            assert_eq!(
                Settings::read(&path).unwrap_err().kind(),
                std::io::ErrorKind::InvalidData
            );
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn round_trips_through_ron() {
        let mut s = Settings::first_run();
        s.winding_crowns = true;
        s.lighting_softness = 0.36;
        s.watches[1].roulette = true;
        let text = ron::ser::to_string_pretty(&s, Default::default()).unwrap();
        let back: Settings = ron::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn title_bar_preference_defaults_resets_and_restores() {
        let mut old: Settings = ron::from_str("()").unwrap();
        assert_eq!(old.title_bar, TitleBar::Automatic);
        old.title_bar = TitleBar::System;
        let mut restored: Settings = ron::from_str(&ron::to_string(&old).unwrap()).unwrap();
        assert_eq!(restored.title_bar, TitleBar::System);
        restored.reset_shared();
        assert_eq!(restored.title_bar, TitleBar::Automatic);
        restored.replace_shared(old);
        assert_eq!(restored.title_bar, TitleBar::System);
    }

    #[test]
    fn older_files_missing_fields_still_load() {
        let s: Settings =
            ron::from_str(r#"(watches: [(id: 3, city: (name: "Oslo", tz: "Europe/Oslo"))])"#)
                .unwrap();
        assert_eq!(s.watches[0].city.name, "Oslo");
        assert_eq!(s.next_id(), 4);
        assert_eq!(s.lighting_softness, 0.5);
        assert!(!s.auto_hide && !s.full_menu && !s.hover_menu && !s.winding_crowns);
        assert!(s.check_updates);
        assert_eq!(s.scale, Scale(100));
        assert!(!s.home_roulette && !s.watches[0].roulette);
        assert_eq!(
            (s.hand_weight, s.home_hand_weight, s.watches[0].hand_weight),
            (0.0, None, None)
        );
        assert_eq!(s.window_size(), DEFAULT_WINDOW);
        assert_eq!((s.corner(), s.window_maximized), (None, false));
        assert_eq!(s.home_slot, 0);
    }

    #[test]
    fn the_window_opens_at_its_last_usable_size_and_place() {
        let mut s = Settings::first_run();
        s.window = Some((900.0, 620.0));
        let corner = Corner {
            x: -1700.5,
            y: 240.0,
            scale: 1.25,
        };
        s.window_corner = Some(corner);
        s.window_maximized = true;
        let monitors = vec![(-2560, 0, 2560, 1440, 120), (0, 0, 3840, 2160, 96)];
        s.window_monitors = monitors.clone();
        let back: Settings = ron::from_str(&ron::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.window_size(), (900.0, 620.0));
        assert_eq!((back.corner(), back.window_maximized), (Some(corner), true));
        assert_eq!(back.window_monitors, monitors);
        // A file from 0.1.51 holds the size alone.
        let old: Settings = ron::from_str("(window: Some((900.0, 620.0)))").unwrap();
        assert_eq!(old.window_size(), (900.0, 620.0));
        assert_eq!((old.corner(), old.window_maximized), (None, false));
        assert!(old.window_monitors.is_empty());
        // A reset keeps them, like the clocks.
        s.reset_shared();
        assert_eq!(s.window_size(), (900.0, 620.0));
        assert_eq!((s.corner(), s.window_maximized), (Some(corner), true));
        assert_eq!(s.window_monitors, monitors);
        // A hand-edited file may hold anything.
        s.window = Some((12.0, 1e9));
        assert_eq!(s.window_size(), (MIN_WINDOW.0, 16384.0));
        s.window = Some((f32::NAN, 500.0));
        assert_eq!(s.window_size(), DEFAULT_WINDOW);
        let bad = [
            (f32::NAN, 240.0, 1.0),
            (10.0, f32::INFINITY, 1.0),
            (4e9, 240.0, 1.0),
            (10.0, 240.0, 0.0),
            (10.0, 240.0, f32::NAN),
        ];
        for (x, y, scale) in bad {
            s.window_corner = Some(Corner { x, y, scale });
            assert_eq!(s.corner(), None, "{x} {y} {scale}");
        }
    }

    #[test]
    fn the_interface_scale_is_one_on_offer() {
        let mut s = Settings::first_run();
        assert_eq!(s.interface_scale(), Scale(100));
        s.scale = Scale(140);
        assert_eq!(s.interface_scale(), Scale(150));
        let factor = if cfg!(target_os = "linux") { 1.5 } else { 1.0 };
        assert_eq!(s.scale_factor(), factor);
    }

    #[test]
    fn a_reset_keeps_the_clocks() {
        let mut s = Settings::first_run();
        s.watches.truncate(2);
        s.watches[0].case = Some("gold".into());
        s.watches[1].matte = Some(0.9);
        s.home = Some(find_city("Paris", "Europe/Paris"));
        s.home_dial = Some("salmon".into());
        s.home_roulette = true;
        s.watches[1].roulette = true;
        s.theme = "ivory".into();
        s.case = "platinum".into();
        s.size = WatchSize::Large;
        s.matte = 0.9;
        s.ray_traced = true;
        s.winding_crowns = true;
        s.room = "atrium".into();
        s.lighting_softness = 0.8;
        s.full_menu = true;
        let clocks = (s.home.clone(), s.watches.clone(), s.home_dial.clone());
        s.reset_shared();
        assert_eq!(
            (s.home.clone(), s.watches.clone(), s.home_dial.clone()),
            clocks
        );
        assert!(s.home_roulette);
        let fresh = Settings::first_run();
        assert!(!s.winding_crowns);
        assert_eq!(s.lighting_softness, 0.5);
        assert_eq!(
            (&s.theme, &s.case, &s.room),
            (&fresh.theme, &fresh.case, &fresh.room)
        );
        assert_eq!(
            (s.size, s.matte, s.ray_traced, s.full_menu),
            (fresh.size, fresh.matte, false, false)
        );
    }
}
