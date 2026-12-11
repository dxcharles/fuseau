//! The mechanics behind complications: what each indicator shows at an
//! instant. Pure functions, no drawing.

use std::f64::consts::{PI, TAU};

use jiff::Timestamp;
use jiff::civil::{Date, Weekday};

use crate::movement::Escapement;

// ------------------------------------------------------------- moon phase

/// Mean synodic month (new moon to new moon), days.
pub const SYNODIC_MONTH: f64 = 29.530_588_853;

/// Meeus's mean new moon for lunation k = 0: 2000-01-06 ~14:19 UTC
/// (Unix seconds).
const MEAN_NEW_MOON_EPOCH: f64 = 947_168_374.0;

/// Correction from the mean to the true new moon for lunation `k`, days
/// (Meeus, *Astronomical Algorithms* ch. 49, largest terms).
fn new_moon_correction(k: f64) -> f64 {
    let m = (2.5534 + 29.105_356_7 * k).to_radians(); // sun's mean anomaly
    let mp = (201.5643 + 385.816_935_28 * k).to_radians(); // moon's
    let f = (160.7108 + 390.670_502_84 * k).to_radians(); // argument of latitude
    -0.40720 * mp.sin()
        + 0.17241 * m.sin()
        + 0.01608 * (2.0 * mp).sin()
        + 0.01039 * (2.0 * f).sin()
        + 0.00739 * (mp - m).sin()
        - 0.00514 * (mp + m).sin()
        + 0.00208 * (2.0 * m).sin()
}

/// Age of the moon in days since the last true new moon (0 ..< ~29.5).
///
/// Error is well under an hour, far finer than a moon-phase disc can show
/// (a good mechanical one drifts a day every 122 years).
pub fn moon_age_days(at: Timestamp) -> f64 {
    let d = (at.as_second() as f64 - MEAN_NEW_MOON_EPOCH) / 86_400.0;
    let new_moon = |k: f64| k * SYNODIC_MONTH + new_moon_correction(k);
    let mut k = (d / SYNODIC_MONTH).floor();
    // The true new moon can be up to ~14 h either side of the mean one.
    if d < new_moon(k) {
        k -= 1.0;
    } else if d >= new_moon(k + 1.0) {
        k += 1.0;
    }
    d - new_moon(k)
}

/// Fraction of the disc illuminated (0 new … 1 full).
#[allow(dead_code)] // for a future numeric moon readout
pub fn moon_illumination(age_days: f64) -> f64 {
    (1.0 - (TAU * age_days / SYNODIC_MONTH).cos()) / 2.0
}

/// Rotation of a classic two-moon disc, radians clockwise, such that a moon
/// sits at the top of the aperture at full moon and both moons hide behind
/// the "humps" at new moon. The disc turns half a revolution per lunation.
pub fn moon_disc_angle(age_days: f64) -> f64 {
    PI * age_days / SYNODIC_MONTH - PI / 2.0
}

// ------------------------------------------------------ perpetual calendar

/// What a perpetual calendar displays. It needs no correction at month
/// ends or in leap years (only, like every real one, in 2100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    /// 0 = Monday … 6 = Sunday.
    pub weekday: u8,
    /// 1..=31
    pub day: u8,
    /// 1..=12
    pub month: u8,
    pub days_in_month: u8,
    /// Position in the four-year cycle: 0 = leap year, 1..=3 years after.
    pub leap_cycle: u8,
}

impl Calendar {
    pub fn new(date: Date) -> Self {
        let weekday = match date.weekday() {
            Weekday::Monday => 0,
            Weekday::Tuesday => 1,
            Weekday::Wednesday => 2,
            Weekday::Thursday => 3,
            Weekday::Friday => 4,
            Weekday::Saturday => 5,
            Weekday::Sunday => 6,
        };
        let leap_cycle = if date.in_leap_year() {
            0
        } else {
            (date.year().rem_euclid(4)).max(1) as u8
        };
        Self {
            weekday,
            day: date.day() as u8,
            month: date.month() as u8,
            days_in_month: date.days_in_month() as u8,
            leap_cycle,
        }
    }
}

pub const WEEKDAYS: [&str; 7] = ["LUN", "MAR", "MER", "JEU", "VEN", "SAM", "DIM"];
pub const MONTHS: [&str; 12] = [
    "JANV", "FÉVR", "MARS", "AVR", "MAI", "JUIN", "JUIL", "AOÛT", "SEPT", "OCT", "NOV", "DÉC",
];

// --------------------------------------------------------------- tourbillon

/// Positions of the parts of a one-minute tourbillon.
///
/// The whole escapement rides in a cage that turns once a minute, carried
/// by the fourth wheel, so the cage advances in beats like a seconds hand.
/// Inside, the balance oscillates at half the beat rate (28,800 vph = 4 Hz),
/// crossing its rest point at every beat, which is when the escape wheel
/// is released and advances half a tooth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tourbillon {
    /// Cage rotation, radians clockwise (one turn per minute).
    pub cage: f64,
    /// Balance rotation relative to the cage, radians.
    pub balance: f64,
    /// Escape-wheel rotation relative to the cage, radians.
    pub escape: f64,
    /// Pallet-fork swing relative to the cage, radians.
    pub pallet: f64,
}

/// Typical balance amplitude of a healthy movement: ~280°.
pub const BALANCE_AMPLITUDE: f64 = 280.0 * PI / 180.0;
pub const ESCAPE_TEETH: u32 = 15;

pub fn tourbillon(seconds: f64, esc: &Escapement) -> Tourbillon {
    let bps = esc.rate.beats_per_second();
    let cage = esc.seconds_angle(seconds);
    // Balance frequency is half the beat rate; it passes zero on each beat.
    let t = seconds - esc.phase / bps;
    let phase = TAU * (bps / 2.0) * t;
    let balance = BALANCE_AMPLITUDE * phase.sin();
    // Escape wheel: half a tooth per beat, i.e. 2·bps times the seconds rate.
    // (`cage` wraps at one turn; 2·bps is a whole number, so this stays
    // continuous.)
    let escape = (cage * 2.0 * bps * 15.0 / ESCAPE_TEETH as f64).rem_euclid(TAU);
    // The fork snaps between its banking pins as the balance passes zero.
    let pallet = 0.16 * (6.0 * phase.sin()).tanh();
    Tourbillon {
        cage,
        balance,
        escape,
        pallet,
    }
}

// ---------------------------------------------------------- power reserve

/// Running time of a fully wound mainspring, hours.
pub const RESERVE_HOURS: f64 = 72.0;

/// Hour the owner winds the watch fully each morning, local to the watch.
const WINDING_HOUR: f64 = 8.0;

/// Power reserve left (0..=1) on a hand-wound watch that is wound fully every
/// morning: it runs down through the day and night, then jumps back to full.
pub fn power_reserve(hour: u8, minute: u8, seconds: f64) -> f64 {
    let now = hour as f64 + minute as f64 / 60.0 + seconds / 3600.0;
    let since = (now - WINDING_HOUR).rem_euclid(24.0);
    1.0 - since / RESERVE_HOURS
}

/// Running time of an eight-day movement, hours.
pub const WEEK_RESERVE_HOURS: f64 = 192.0;

/// Power reserve left (0..=1) on an eight-day watch wound fully every
/// Monday morning: it never drops below one day's reserve.
pub fn weekly_power_reserve(weekday: u8, hour: u8, minute: u8, seconds: f64) -> f64 {
    let now = weekday as f64 * 24.0 + hour as f64 + minute as f64 / 60.0 + seconds / 3600.0;
    let since = (now - WINDING_HOUR).rem_euclid(7.0 * 24.0);
    1.0 - since / WEEK_RESERVE_HOURS
}

#[cfg(test)]
mod tests {
    #[test]
    fn weekly_reserve_never_runs_out() {
        use super::weekly_power_reserve as w;
        assert!((w(0, 8, 0, 0.0) - 1.0).abs() < 1e-12); // Monday, just wound
        assert!((w(1, 8, 0, 0.0) - (1.0 - 24.0 / 192.0)).abs() < 1e-12);
        let low = w(0, 7, 59, 59.0); // a week later, just before winding
        assert!((low - 1.0 / 8.0).abs() < 1e-4, "{low}");
        assert!(w(6, 23, 0, 0.0) > low);
    }

    #[test]
    fn power_reserve_runs_down_then_rewinds() {
        use super::power_reserve;
        assert!((power_reserve(8, 0, 0.0) - 1.0).abs() < 1e-12);
        assert!((power_reserve(20, 0, 0.0) - (1.0 - 12.0 / 72.0)).abs() < 1e-12);
        assert!((power_reserve(7, 59, 59.0) - 2.0 / 3.0).abs() < 1e-4);
        assert!(power_reserve(7, 59, 59.0) < power_reserve(8, 0, 1.0));
    }

    use super::*;

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    fn near_new(age: f64) -> f64 {
        age.min(SYNODIC_MONTH - age)
    }

    #[test]
    fn known_new_moons() {
        for t in ["2024-01-11T11:57:00Z", "2025-03-29T10:58:00Z"] {
            let age = moon_age_days(ts(t));
            assert!(near_new(age) < 0.05, "{t}: age {age}");
        }
    }

    #[test]
    fn age_is_monotonic_within_a_lunation() {
        let mut prev = moon_age_days(ts("2024-01-12T00:00:00Z"));
        for h in 1..(24 * 27) {
            let t = ts("2024-01-12T00:00:00Z")
                .checked_add(jiff::SignedDuration::from_hours(h))
                .unwrap();
            let age = moon_age_days(t);
            assert!(age > prev, "hour {h}: {age} <= {prev}");
            prev = age;
        }
    }

    #[test]
    fn known_full_moons() {
        for t in ["2024-01-25T17:54:00Z", "2025-09-07T18:09:00Z"] {
            let age = moon_age_days(ts(t));
            // Orbital eccentricity puts full moon 13.9–15.6 days after new.
            assert!((13.9..15.6).contains(&age), "{t}: age {age}");
            assert!(moon_illumination(age) > 0.98);
        }
    }

    #[test]
    fn disc_shows_full_moon_at_top() {
        assert!(moon_disc_angle(SYNODIC_MONTH / 2.0).abs() < 1e-9);
        assert!((moon_disc_angle(0.0) + PI / 2.0).abs() < 1e-9);
    }

    #[test]
    fn calendar_handles_month_ends_and_leap_years() {
        let c = Calendar::new(jiff::civil::date(2028, 2, 29));
        assert_eq!(
            (c.day, c.month, c.days_in_month, c.leap_cycle),
            (29, 2, 29, 0)
        );
        assert_eq!(WEEKDAYS[c.weekday as usize], "MAR"); // a Tuesday
        let c = Calendar::new(jiff::civil::date(2027, 2, 28));
        assert_eq!((c.days_in_month, c.leap_cycle), (28, 3));
        let c = Calendar::new(jiff::civil::date(2026, 12, 11));
        assert_eq!((c.weekday, c.leap_cycle), (4, 2)); // Friday
    }

    #[test]
    fn tourbillon_cage_turns_once_a_minute() {
        let e = Escapement::default();
        let a = tourbillon(15.0 - 1e-6, &e).cage;
        assert!((a - PI / 2.0).abs() < 0.02, "a = {a}");
    }

    #[test]
    fn balance_crosses_zero_on_each_beat() {
        let e = Escapement::default();
        for k in 0..16 {
            let b = tourbillon(k as f64 / 8.0, &e).balance;
            assert!(b.abs() < 1e-6, "beat {k}: {b}");
        }
        // …and reaches full amplitude midway.
        let b = tourbillon(1.0 / 16.0, &e).balance;
        assert!((b - BALANCE_AMPLITUDE).abs() < 1e-6);
    }
}
