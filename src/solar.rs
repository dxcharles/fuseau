//! Sunrise and sunset for a city's local civil day. No network or GPS.
//! The time zone determines the boundaries of the day, not the Sun's position.

use crate::geo::City;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use std::ops::Range;

#[derive(Debug, Clone, Copy)]
pub struct Site {
    latitude: f64,
    longitude: f64,
}

impl Site {
    pub fn from_city(city: &City) -> Option<Self> {
        // Zone-only search results and old entries without coordinates
        // use (0, 0). Either coordinate on its own can legitimately be zero.
        let (lat, lon) = (city.lat, city.lon);
        if (lat == 0.0 && lon == 0.0)
            || !(-90.0..=90.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
        {
            return None;
        }
        Some(Self {
            latitude: f64::from(lat).to_radians(),
            longitude: f64::from(lon).to_radians(),
        })
    }

    /// The standard upper-limb horizon includes 50 arcminutes for refraction and solar radius.
    fn sun_up(self, seconds: i64) -> bool {
        let Sun {
            days,
            sin_dec,
            offset,
        } = Sun::at(seconds);
        let noon_angle = std::f64::consts::TAU * days.fract() + self.longitude + offset;
        let sin_alt = self.latitude.sin() * sin_dec
            + self.latitude.cos() * (1.0 - sin_dec * sin_dec).sqrt() * noon_angle.cos();
        sin_alt >= (-50.0_f64 / 60.0).to_radians().sin()
    }
}

struct Sun {
    days: f64,
    sin_dec: f64,
    offset: f64,
}

impl Sun {
    /// US Naval Observatory, "Computing Approximate Solar Coordinates":
    /// https://aa.usno.navy.mil/faq/sun_approx
    fn at(seconds: i64) -> Self {
        let d = seconds as f64 / 86_400.0 - 10_957.5; // days since J2000 noon
        let anomaly = (357.529 + 0.98560028 * d).to_radians();
        let mean = (280.459 + 0.98564736 * d).to_radians();
        let ecliptic = mean + (1.915 * anomaly.sin() + 0.020 * (2.0 * anomaly).sin()).to_radians();
        let tilt = (23.439 - 0.00000036 * d).to_radians();
        let ascension = (tilt.cos() * ecliptic.sin()).atan2(ecliptic.cos());
        let sin_dec = tilt.sin() * ecliptic.sin();

        Self {
            days: d,
            sin_dec,
            offset: mean - ascension,
        }
    }
}

/// Apparent minus mean solar time, in minutes. Longitude cancels out.
/// Wrap the unbounded mean longitude against the principal right ascension
/// before converting at four minutes per degree.
pub fn equation_minutes(now: Timestamp) -> f32 {
    let a = Sun::at(now.as_second()).offset;
    (a.sin().atan2(a.cos()).to_degrees() * 4.0) as f32
}

/// Ranges and event times use wall-clock minutes on a 24-hour dial.
/// Day length measures actual elapsed time, including on a DST change.
#[derive(Debug, Clone, PartialEq)]
pub struct Daylight {
    pub spans: Vec<Range<f32>>,
    pub sunrise: Option<u16>,
    pub sunset: Option<u16>,
    pub minutes: u16,
}

impl Daylight {
    pub fn on(date: Date, tz: &TimeZone, site: Site) -> Option<Self> {
        let midnight = |day: Date| {
            tz.to_timestamp(day.at(0, 0, 0, 0))
                .ok()
                .map(|t| t.as_second())
        };
        let start = midnight(date)?;
        let end = midnight(date.tomorrow().ok()?)?;
        if end <= start {
            return None;
        }
        let mut daylight = Self {
            spans: Vec::new(),
            sunrise: None,
            sunset: None,
            minutes: 0,
        };
        let mut lit = site.sun_up(start);
        let mut opened = 0.0;
        let mut since = start;
        let mut duration = 0;
        // Scan the actual instants of this day, including both sides of
        // midnight in summer at high latitudes. Refine crossings to one
        // second, then use the zone offset in effect at each crossing.
        let mut a = start;
        while a < end - 1 {
            let b = (a + 60).min(end - 1);
            if site.sun_up(b) != lit {
                let (mut lo, mut hi) = (a, b);
                while hi - lo > 1 {
                    let mid = lo + (hi - lo) / 2;
                    if site.sun_up(mid) == lit {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let local = tz.to_datetime(Timestamp::from_second(hi).ok()?);
                let minute = local.hour() as f32 * 60.0
                    + local.minute() as f32
                    + local.second() as f32 / 60.0;
                let stamp = minute.round() as u16 % 1440;
                if lit {
                    daylight.sunset.get_or_insert(stamp);
                    daylight.spans.push(opened..minute);
                    duration += hi - since;
                } else {
                    daylight.sunrise.get_or_insert(stamp);
                    opened = minute;
                    since = hi;
                }
                lit = !lit;
            }
            a = b;
        }
        if lit {
            daylight.spans.push(opened..1440.0);
            duration += end - since;
        }
        daylight.minutes = ((duration + 30) / 60) as u16;
        Some(daylight)
    }

    pub fn clock(event: Option<u16>) -> String {
        event.map_or_else(|| "—".into(), |m| format!("{:02}:{:02}", m / 60, m % 60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn day(name: &str, zone: &str, date: Date) -> Daylight {
        let city = crate::settings::find_city(name, zone);
        Daylight::on(
            date,
            &city.time_zone().unwrap(),
            Site::from_city(&city).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn equation_tracks_both_extremes_and_wraps_at_the_equinox() {
        let at = |when: &str| equation_minutes(when.parse().unwrap());
        assert!((at("2026-02-11T12:00:00Z") + 14.2).abs() < 0.25);
        assert!((at("2026-11-03T12:00:00Z") - 16.45).abs() < 0.25);
        assert!((at("2026-10-05T17:08:44Z") - 11.66).abs() < 0.1);
        let mut previous = at("2025-12-31T12:00:00Z");
        let start: Timestamp = "2026-01-01T12:00:00Z".parse().unwrap();
        for day in 0..365 {
            let value =
                equation_minutes(Timestamp::from_second(start.as_second() + day * 86400).unwrap());
            assert!((-15.0..=17.0).contains(&value));
            assert!((value - previous).abs() < 0.55);
            previous = value;
        }
    }

    #[test]
    fn december_reference_times() {
        // Local civil times, timeanddate.com December 2026 tables.
        for (city, tz, rise, set) in [
            ("Chennai", "Asia/Kolkata", 385, 1067),
            ("Geneva", "Europe/Zurich", 494, 1011),
            ("Los Angeles", "America/Los_Angeles", 414, 1007),
        ] {
            let sun = day(city, tz, date(2026, 12, 20));
            assert!(sun.sunrise.unwrap().abs_diff(rise) <= 2, "{city} {sun:?}");
            assert!(sun.sunset.unwrap().abs_diff(set) <= 2, "{city} {sun:?}");
            assert_eq!(sun.spans.len(), 1);
            assert!(sun.minutes.abs_diff(set - rise) <= 2);
        }
    }

    #[test]
    fn daylight_saving_uses_the_offset_at_the_event() {
        let seattle = |date| day("Seattle", "America/Los_Angeles", date);
        for (month, d, change) in [(3, 8, 60), (11, 1, -60)] {
            let today = date(2026, month, d);
            let prev = seattle(today.yesterday().unwrap());
            let now = seattle(today);
            assert!(now.minutes.abs_diff(prev.minutes) < 5);
            for (after, before) in [(now.sunrise, prev.sunrise), (now.sunset, prev.sunset)] {
                assert!((after.unwrap() as i32 - before.unwrap() as i32 - change).abs() < 4);
            }
        }
    }

    #[test]
    fn polar_summer_winter_and_zone_only() {
        let tz = TimeZone::get("Europe/Oslo").unwrap();
        let mut city = City::zone("Europe/Oslo");
        assert!(Site::from_city(&city).is_none());
        city.lat = 69.65;
        city.lon = 18.96;
        let at = |month| {
            Daylight::on(date(2026, month, 21), &tz, Site::from_city(&city).unwrap()).unwrap()
        };
        // At the transition to the midnight sun the last interval
        // can continue into the next civil day, with no sunset today.
        let single = Daylight::on(date(2026, 5, 16), &tz, Site::from_city(&city).unwrap()).unwrap();
        assert!(single.sunrise.is_some() && single.sunset.is_none());
        assert_eq!(single.spans[0].end, 1440.0);
        // A short night after local midnight splits the gold arc at 00.
        let split = Daylight::on(date(2026, 5, 17), &tz, Site::from_city(&city).unwrap()).unwrap();
        assert_eq!(split.spans.len(), 2, "{split:?}");
        assert!(split.sunrise.unwrap() > split.sunset.unwrap());
        let summer = at(6);
        assert_eq!(summer.spans, vec![0.0..1440.0]);
        assert_eq!(
            (summer.sunrise, summer.sunset, summer.minutes),
            (None, None, 1440)
        );
        let winter = at(12);
        assert!(winter.spans.is_empty());
        assert_eq!(
            (winter.sunrise, winter.sunset, winter.minutes),
            (None, None, 0)
        );
    }
}
