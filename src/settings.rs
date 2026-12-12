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
    /// How solid the window background is: 1 opaque, lower lets the
    /// desktop show through around the watches.
    #[serde(default = "default_opacity")]
    pub opacity: f32,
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

/// Preferred home city for a system zone on first run. The tz database
/// names zones after one representative city; Seattle shares
/// America/Los_Angeles.
const DEFAULT_HOME: &[(&str, &str)] = &[("Seattle", "America/Los_Angeles")];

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
    pub fn first_run(system_tz: Option<&str>) -> Self {
        let home = system_tz.and_then(|tz| {
            DEFAULT_HOME
                .iter()
                .find(|(_, z)| *z == tz)
                .map(|(name, z)| find_city(name, z))
        });
        let watches = DEFAULT_CITIES
            .iter()
            .enumerate()
            .map(|(i, (name, tz))| WatchConfig {
                id: i as u64 + 1,
                city: find_city(name, tz),
                label: None,
                face: None,
                case: None,
            })
            .collect();
        Self {
            version: version(),
            home,
            watches,
            face: default_face(),
            home_face: None,
            size: WatchSize::default(),
            theme: default_theme(),
            case: default_case(),
            home_case: None,
            opacity: default_opacity(),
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

    /// Load saved settings, or first-run defaults. A file that fails to
    /// parse is kept as `settings.ron.bak` rather than overwritten silently.
    pub fn load(system_tz: Option<&str>) -> Self {
        let Some(path) = Self::path() else {
            return Self::first_run(system_tz);
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => match ron::from_str(&text) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("settings: {e}; keeping a backup and starting fresh");
                    let _ = std::fs::rename(&path, path.with_extension("ron.bak"));
                    Self::first_run(system_tz)
                }
            },
            Err(_) => Self::first_run(system_tz),
        }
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
    fn first_run_has_seattle_home_on_pacific_time() {
        let s = Settings::first_run(Some("America/Los_Angeles"));
        assert_eq!(s.home.as_ref().map(|c| c.name.as_str()), Some("Seattle"));
        assert_eq!(s.watches.len(), DEFAULT_CITIES.len());
        assert_eq!(s.watches[4].city.name, "Chennai");
        assert_eq!(s.watches[4].city.region, "Tamil Nadu");
    }

    #[test]
    fn first_run_elsewhere_has_no_home_override() {
        assert!(Settings::first_run(Some("Europe/Berlin")).home.is_none());
    }

    #[test]
    fn round_trips_through_ron() {
        let s = Settings::first_run(Some("America/Los_Angeles"));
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
    }
}
