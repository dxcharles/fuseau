//! User settings, persisted as RON in the platform config directory:
//! macOS `~/Library/Application Support/Fuseau`, Linux `~/.config/fuseau`,
//! Windows `%APPDATA%\Fuseau\config`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::geo::{self, City};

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
    /// How solid the window background is: 1 opaque, lower lets the
    /// desktop show through around the watches.
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// Hide the menu row until the pointer is at the top edge.
    #[serde(default)]
    pub auto_hide: bool,
    /// Keep the settings for every watch and the window in the menu row.
    #[serde(default)]
    pub full_menu: bool,
}

fn version() -> u32 {
    1
}

fn default_theme() -> String {
    "graphite".into()
}

fn default_opacity() -> f32 {
    1.0
}

/// Below this the labels are lost against whatever is behind the window.
pub const MIN_OPACITY: f32 = 0.2;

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
const DEFAULT_CITIES: &[(&str, &str)] = &[
    ("London", "Europe/London"),
    ("New York City", "America/New_York"),
    ("Tokyo", "Asia/Tokyo"),
    ("Beijing", "Asia/Shanghai"),
    ("Chennai", "Asia/Kolkata"),
    ("Kolkata", "Asia/Kolkata"),
    ("Kathmandu", "Asia/Kathmandu"),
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
            .map(|(i, (name, tz))| WatchConfig {
                id: i as u64 + 1,
                city: find_city(name, tz),
                label: None,
                face: None,
                case: None,
                hands: None,
                lettering: None,
                dial: None,
                date: false,
            })
            .collect();
        Self {
            version: version(),
            home: None,
            watches,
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
            opacity: default_opacity(),
            auto_hide: false,
            full_menu: false,
        }
    }

    pub fn next_id(&self) -> u64 {
        self.watches.iter().map(|w| w.id).max().unwrap_or(0) + 1
    }

    /// `FUSEAU_CONFIG_DIR` overrides the platform directory (previews, tests).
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
        let s = Settings::first_run();
        let text = ron::ser::to_string_pretty(&s, Default::default()).unwrap();
        let back: Settings = ron::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn older_files_missing_fields_still_load() {
        let s: Settings =
            ron::from_str(r#"(watches: [(id: 3, city: (name: "Oslo", tz: "Europe/Oslo"))])"#)
                .unwrap();
        assert_eq!(s.watches[0].city.name, "Oslo");
        assert_eq!(s.next_id(), 4);
        assert!(!s.auto_hide && !s.full_menu);
    }
}
