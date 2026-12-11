//! Offline city database and location search.
//!
//! Data: GeoNames `cities15000` (CC-BY 4.0, geonames.org), converted by
//! `tools/build_cities.py` into `assets/cities.tsv` and embedded in the binary.

use std::sync::OnceLock;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

const CITIES_TSV: &str = include_str!("../../assets/cities.tsv");

/// A place a watch can show. Stored in full in settings, so it keeps working
/// even if the bundled database changes (or the city came from an online
/// lookup).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub country_code: String,
    #[serde(default)]
    pub lat: f32,
    #[serde(default)]
    pub lon: f32,
    /// IANA time zone, e.g. "Asia/Kolkata".
    pub tz: String,
    #[serde(default)]
    pub population: u32,
}

impl City {
    /// A bare time-zone entry (from an IANA name or abbreviation search).
    pub fn zone(tz: &str) -> Self {
        let name = tz.rsplit('/').next().unwrap_or(tz).replace('_', " ");
        Self {
            name,
            region: String::new(),
            country: tz.to_string(),
            country_code: String::new(),
            lat: 0.0,
            lon: 0.0,
            tz: tz.to_string(),
            population: 0,
        }
    }

    /// "Tamil Nadu, India"
    pub fn subtitle(&self) -> String {
        match (self.region.is_empty(), self.country.is_empty()) {
            (false, false) if self.region != self.name => {
                format!("{}, {}", self.region, self.country)
            }
            (_, false) => self.country.clone(),
            (false, true) => self.region.clone(),
            (true, true) => String::new(),
        }
    }

    pub fn time_zone(&self) -> Option<TimeZone> {
        TimeZone::get(&self.tz).ok()
    }
}

struct Entry {
    city: City,
    /// Folded words of the name, ASCII name and aliases.
    name_words: Vec<String>,
    /// Folded full names (name, ASCII name, aliases).
    full_names: Vec<String>,
    /// Folded words of region and country, plus the country code.
    place_words: Vec<String>,
}

pub struct CityDb {
    entries: Vec<Entry>,
    /// (folded abbreviation, IANA name), e.g. ("ist", "Asia/Kolkata").
    abbreviations: Vec<(String, String)>,
    /// (folded IANA name with separators as spaces, IANA name).
    zones: Vec<(String, String)>,
}

/// The embedded database, parsed on first use (~30 ms).
pub fn db() -> &'static CityDb {
    static DB: OnceLock<CityDb> = OnceLock::new();
    DB.get_or_init(CityDb::load)
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub city: City,
    pub score: f32,
}

impl CityDb {
    fn load() -> Self {
        let entries = CITIES_TSV.lines().filter_map(parse_line).collect();

        let now = Timestamp::now();
        let mut abbreviations = Vec::new();
        let mut zones = Vec::new();
        for name in jiff::tz::db().available() {
            let name = name.as_str();
            zones.push((fold(&name.replace(['/', '_', '-'], " ")), name.to_string()));
            if let Ok(tz) = TimeZone::get(name) {
                let info = tz.to_offset_info(now);
                let abbr = info.abbreviation();
                // Numeric "abbreviations" such as "+0545" are not searchable.
                if abbr.chars().all(|c| c.is_ascii_alphabetic()) {
                    abbreviations.push((abbr.to_ascii_lowercase(), name.to_string()));
                }
            }
        }

        Self {
            entries,
            abbreviations,
            zones,
        }
    }

    /// Ranked matches for free text such as "par", "paris fr",
    /// "portland oregon", "Madras", "Europe/Paris" or "IST".
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let q = fold(query.trim());
        let tokens: Vec<&str> = q
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }

        let mut hits: Vec<Hit> = self
            .entries
            .iter()
            .filter_map(|e| score(e, &q, &tokens).map(|s| (e, s)))
            .map(|(e, s)| Hit {
                city: e.city.clone(),
                score: s + (e.city.population.max(1) as f32).ln() * 20.0,
            })
            .collect();

        // Time-zone names: "europe/paris", "kolkata", "utc".
        if q.len() >= 3 {
            let zq = q.replace(['/', '_', '-'], " ");
            let ztokens: Vec<&str> = zq.split_whitespace().collect();
            for (folded, iana) in &self.zones {
                if ztokens.iter().all(|t| folded.contains(t)) {
                    hits.push(Hit {
                        city: City::zone(iana),
                        score: if q.contains('/') { 1500.0 } else { 150.0 },
                    });
                }
            }
        }

        // Abbreviations: "pst", "ist", "cet".
        if tokens.len() == 1 && (2..=5).contains(&q.len()) {
            for (abbr, iana) in &self.abbreviations {
                if *abbr == q {
                    hits.push(Hit {
                        city: City::zone(iana),
                        score: 900.0,
                    });
                }
            }
        }

        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        // Same city reached through two routes (e.g. Kolkata the city and
        // Asia/Kolkata the zone): keep the better-ranked one.
        let mut seen = std::collections::HashSet::new();
        hits.retain(|h| {
            seen.insert((
                h.city.name.clone(),
                h.city.tz.clone(),
                h.city.region.clone(),
            ))
        });
        hits.truncate(limit);
        hits
    }
}

fn score(e: &Entry, q: &str, tokens: &[&str]) -> Option<f32> {
    let mut total = 0.0;
    let mut name_hit = false;

    // Whole query against the full names: the strongest signals.
    for full in &e.full_names {
        if full == q {
            total += 1000.0;
            name_hit = true;
            break;
        } else if full.starts_with(q) {
            total += 600.0;
            name_hit = true;
            break;
        }
    }

    for (i, t) in tokens.iter().enumerate() {
        let in_name = e.name_words.iter().any(|w| w.starts_with(t));
        let in_place = e
            .place_words
            .iter()
            .any(|w| w.starts_with(t) || (t.len() == 2 && w == t));
        if in_name && !(name_hit && i > 0 && in_place) {
            name_hit = true;
            total += if i == 0 { 300.0 } else { 120.0 };
        } else if in_place {
            total += 100.0;
        } else {
            return None;
        }
    }

    name_hit.then_some(total)
}

fn parse_line(line: &str) -> Option<Entry> {
    let f: Vec<&str> = line.split('\t').collect();
    if f.len() < 10 {
        return None;
    }
    let city = City {
        name: f[0].to_string(),
        region: f[2].to_string(),
        country: f[3].to_string(),
        country_code: f[4].to_string(),
        lat: f[5].parse().ok()?,
        lon: f[6].parse().ok()?,
        tz: f[7].to_string(),
        population: f[8].parse().unwrap_or(0),
    };

    let mut full_names = vec![fold(f[0])];
    if !f[1].is_empty() {
        full_names.push(fold(f[1]));
    }
    full_names.extend(f[9].split(',').filter(|a| !a.is_empty()).map(fold));
    full_names.dedup();

    let name_words = full_names.iter().flat_map(|n| words(n)).collect::<Vec<_>>();
    let mut place_words: Vec<String> = words(&fold(f[2]))
        .into_iter()
        .chain(words(&fold(f[3])))
        .collect();
    place_words.push(f[4].to_ascii_lowercase());

    Some(Entry {
        city,
        name_words,
        full_names,
        place_words,
    })
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Lowercase and strip common Latin diacritics: "São Paulo" → "sao paulo".
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' | 'ĉ' => 'c',
            'ď' | 'đ' => 'd',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ğ' | 'ģ' => 'g',
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
            'ķ' => 'k',
            'ł' | 'ľ' | 'ļ' => 'l',
            'ñ' | 'ń' | 'ň' | 'ņ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ŕ' | 'ř' => 'r',
            'ś' | 'š' | 'ş' | 'ș' => 's',
            'ť' | 'ţ' | 'ț' => 't',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            '’' | '\'' => ' ',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(q: &str) -> City {
        db().search(q, 5).into_iter().next().expect("no hit").city
    }

    #[test]
    fn database_loads_and_every_zone_resolves() {
        let db = db();
        assert!(db.entries.len() > 30_000);
        for e in &db.entries {
            assert!(e.city.time_zone().is_some(), "bad tz {}", e.city.tz);
        }
    }

    #[test]
    fn population_breaks_ties() {
        let paris = top("Paris");
        assert_eq!(paris.country_code, "FR");
    }

    #[test]
    fn region_and_country_narrow_results() {
        let p = top("portland maine");
        assert_eq!((p.name.as_str(), p.region.as_str()), ("Portland", "Maine"));
        let p = top("paris us");
        assert_eq!(p.country_code, "US");
    }

    #[test]
    fn prefixes_and_accents() {
        assert_eq!(top("seat").name, "Seattle");
        assert_eq!(top("sao paulo").name, "São Paulo");
        assert_eq!(top("zurich").tz, "Europe/Zurich");
    }

    #[test]
    fn former_names() {
        assert_eq!(top("Madras").name, "Chennai");
        assert_eq!(top("peking").name, "Beijing");
    }

    #[test]
    fn iana_names_and_abbreviations() {
        assert_eq!(top("Europe/Paris").tz, "Europe/Paris");
        let ist = db().search("IST", 20);
        assert!(ist.iter().any(|h| h.city.tz == "Asia/Kolkata"));
    }

    #[test]
    fn nonsense_finds_nothing() {
        assert!(db().search("qqxzv", 5).is_empty());
    }
}
