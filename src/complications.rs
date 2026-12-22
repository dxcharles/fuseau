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

/// Both retrograde pointers and the window discs share a midnight release.
/// The angles interpolate on the scale, so a return traverses the whole
/// arc in reverse instead of taking a shortcut through the windows.
#[derive(Debug, Clone, Copy)]
pub struct CalendarJump {
    pub from: Calendar,
    pub progress: f32,
}

impl CalendarJump {
    pub fn active(hour: u8, minute: u8, seconds: f64) -> bool {
        hour == 0 && minute == 0 && (0.0..0.38).contains(&seconds)
    }

    pub fn at(date: Date, hour: u8, minute: u8, seconds: f64) -> Option<Self> {
        if !Self::active(hour, minute, seconds) {
            return None;
        }
        let from = Calendar::new(date.checked_add(jiff::Span::new().days(-1)).ok()?);
        let t = seconds as f32;
        // Accelerate into the stop, rebound once, then settle. Limit the
        // recoil even for the long return from the 31st.
        let progress = if t < 0.23 {
            let u = t / 0.23;
            1.008 * u * u * (3.0 - 2.0 * u)
        } else {
            let v = (t - 0.23) / 0.15;
            1.0 + 0.008 * (1.0 - v).powi(2) * (std::f32::consts::TAU * v).cos()
        };
        Some(Self { from, progress })
    }
}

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
/// Teeth of the escape wheel: 20 at 28,800 vph. The 15 of slower
/// movements would have it turn a third faster than any does.
pub const ESCAPE_TEETH: u32 = 20;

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

// ------------------------------------------------------------ date change

/// Hours before midnight at which the date finger meets the disc.
const DATE_CREEP_HOURS: f64 = 1.75;

/// How far the finger pushes the disc, in date steps, before the jumper
/// rides over its tooth and snaps the disc the rest of the way.
const DATE_CREEP: f64 = 0.42;

/// Time the jumper takes to seat the disc at midnight, seconds.
const DATE_SNAP_SECONDS: f64 = 0.4;

/// Position of a semi-instantaneous date disc relative to today's date,
/// in date steps. Through the late evening the finger slowly pushes the
/// disc towards tomorrow (0 up to `DATE_CREEP`); at midnight the jumper
/// throws it onto the new date, where it arrives from behind (negative)
/// and settles with a slight bounce.
pub fn date_disc_offset(hour: u8, minute: u8, seconds: f64) -> f64 {
    let now = hour as f64 + minute as f64 / 60.0 + seconds / 3600.0;
    let to_midnight = 24.0 - now;
    if to_midnight < DATE_CREEP_HOURS {
        // The finger meets the tooth gently, then drives it steadily.
        let p = 1.0 - to_midnight / DATE_CREEP_HOURS;
        return DATE_CREEP * p.powf(1.5);
    }
    -(1.0 - DATE_CREEP) * jumper_travel_left(now * 3600.0)
}

/// Time between two steps of an outsize date catching up after a short
/// month, seconds: a press of the rapid corrector.
const DATE_STEP_SECONDS: f64 = 0.6;

/// One step of an outsize date: the date it leaves, the date it lands on,
/// and where it is between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DateStep {
    pub from: u8,
    pub to: u8,
    /// Position relative to `to`, in steps: -1 as the jumper lets go, 0
    /// once seated.
    pub offset: f64,
}

/// Steps an outsize date takes to reach `date` from the day before. Its
/// program wheel knows only months of 31 days, so after a shorter one it
/// has the missing days to step through before it reads the 1st.
fn outsize_date_steps(date: Date) -> (u8, u8) {
    let day = date.day() as u8;
    if day != 1 {
        return (day - 1, 1);
    }
    let last = date
        .checked_sub(jiff::Span::new().days(1))
        .map_or(31, |d| d.day() as u8);
    (last, 32 - last)
}

/// The step an instantaneous outsize date is on. A spring is charged
/// through the day and throws the discs a whole step at midnight, so they
/// never creep. Neither disc can skip a figure it carries: after a short
/// month the date is stepped on through the 29th, 30th and 31st, one
/// press of the corrector after another, until it reads the 1st.
pub fn outsize_date_step(date: Date, hour: u8, minute: u8, seconds: f64) -> DateStep {
    let (first, steps) = outsize_date_steps(date);
    let t = (hour as f64 * 60.0 + minute as f64) * 60.0 + seconds;
    let i = ((t / DATE_STEP_SECONDS) as u8).min(steps - 1);
    let day = |k: u8| (first - 1 + k) % 31 + 1;
    DateStep {
        from: day(i),
        to: day(i + 1),
        offset: -jumper_travel_left(t - i as f64 * DATE_STEP_SECONDS),
    }
}

/// True while an outsize date is stepping to `date`: its discs then move
/// between beats, so the dial needs every frame.
pub fn outsize_date_stepping(date: Date, hour: u8, minute: u8, seconds: f64) -> bool {
    let (_, steps) = outsize_date_steps(date);
    let t = (hour as f64 * 60.0 + minute as f64) * 60.0 + seconds;
    t < (steps - 1) as f64 * DATE_STEP_SECONDS + DATE_SNAP_SECONDS
}

/// Share of its throw a date disc still has to go, `t` seconds after
/// midnight: 1 as the jumper lets go, 0 once seated.
fn jumper_travel_left(t: f64) -> f64 {
    if t >= DATE_SNAP_SECONDS {
        return 0.0;
    }
    // An underdamped spring: there in about 0.1 s, one small bounce.
    let (zeta, omega) = (0.55_f64, 55.0_f64);
    let wd = omega * (1.0 - zeta * zeta).sqrt();
    let ring = (wd * t).cos() + zeta / (1.0 - zeta * zeta).sqrt() * (wd * t).sin();
    (-zeta * omega * t).exp() * ring
}

/// True while the date disc is snapping over: it then moves between beats,
/// so the dial needs every frame.
pub fn date_snapping(hour: u8, minute: u8, seconds: f64) -> bool {
    hour == 0 && minute == 0 && seconds < DATE_SNAP_SECONDS
}

// ---------------------------------------------------------- power reserve

/// Running time of a fully wound mainspring, hours.
pub const RESERVE_HOURS: f64 = 72.0;

/// Hour the owner winds the watch fully each morning, local to the watch.
const WINDING_HOUR: f64 = 8.0;

/// Time one stroke of the crown takes, seconds.
const STROKE_SECONDS: f64 = 0.8;

/// Strokes that top up a day's running of the daily-wound watch.
const DAILY_STROKES: f64 = 20.0;

/// Hours into the day's run, counted from the start of the morning winding.
fn daily_run_hours(hour: u8, minute: u8, seconds: f64) -> f64 {
    let now = hour as f64 + minute as f64 / 60.0 + seconds / 3600.0;
    (now - WINDING_HOUR).rem_euclid(24.0)
}

/// True while the owner is winding the daily-wound watch: the reserve hand
/// then moves between beats, so the dial needs every frame.
pub fn daily_winding(hour: u8, minute: u8, seconds: f64) -> bool {
    daily_run_hours(hour, minute, seconds) < DAILY_STROKES * STROKE_SECONDS / 3600.0
}

/// Power reserve left (0..=1) on a hand-wound watch that is topped up every
/// morning: it runs down through the day and night, then is wound back to
/// full at 08:00.
pub fn power_reserve(hour: u8, minute: u8, seconds: f64) -> f64 {
    let since = daily_run_hours(hour, minute, seconds);
    let winding = DAILY_STROKES * STROKE_SECONDS / 3600.0;
    if since < winding {
        let low = 1.0 - (24.0 - winding) / RESERVE_HOURS;
        low + (1.0 - low) * winding_progress(since / winding, DAILY_STROKES)
    } else {
        1.0 - (since - winding) / RESERVE_HOURS
    }
}

/// Running time of an eight-day movement, hours.
const EIGHT_DAY_HOURS: f64 = 192.0;

/// Strokes of the crown that wind the eight-day watch from empty.
const EIGHT_DAY_STROKES: f64 = 60.0;

/// A Monday on which the eight-day watch was wound. Every later winding
/// falls a whole number of eight-day runs after it.
const WINDING_EPOCH: Date = jiff::civil::date(2024, 1, 29);

/// Hours into the current eight-day run, counted from the start of winding.
fn eight_day_run_hours(date: Date, hour: u8, minute: u8, seconds: f64) -> f64 {
    let days = (date - WINDING_EPOCH).get_days() as f64;
    let now = days * 24.0 + hour as f64 + minute as f64 / 60.0 + seconds / 3600.0;
    (now - WINDING_HOUR).rem_euclid(EIGHT_DAY_HOURS)
}

/// True while the owner is winding the eight-day watch: the reserve hand
/// then moves between beats, so the dial needs every frame.
pub fn eight_day_winding(date: Date, hour: u8, minute: u8, seconds: f64) -> bool {
    eight_day_run_hours(date, hour, minute, seconds) < EIGHT_DAY_STROKES * STROKE_SECONDS / 3600.0
}

/// Power reserve left (0..=1) on an eight-day watch that runs all the way
/// down, then is wound fully by hand at 08:00 on the eighth morning.
pub fn eight_day_reserve(date: Date, hour: u8, minute: u8, seconds: f64) -> f64 {
    let since = eight_day_run_hours(date, hour, minute, seconds);
    let winding = EIGHT_DAY_STROKES * STROKE_SECONDS / 3600.0;
    if since < winding {
        winding_progress(since / winding, EIGHT_DAY_STROKES)
    } else {
        1.0 - (since - winding) / (EIGHT_DAY_HOURS - winding)
    }
}

/// Share of a winding done (0..=1) a fraction `t` of the way through its
/// `count` strokes of the crown.
///
/// Each stroke turns the crown, then the fingers let go for a fresh grip:
/// the click drops back into the ratchet and gives up a little of the turn,
/// and the hand rests until the next stroke.
fn winding_progress(t: f64, count: f64) -> f64 {
    /// Share of a stroke spent turning the crown.
    const TURN: f64 = 0.55;
    /// Share of a stroke the click takes to seat.
    const SEAT: f64 = 0.15;
    /// Overshoot given back as the click seats, in strokes.
    const RECOIL: f64 = 0.12;
    let ease = |v: f64| v * v * (3.0 - 2.0 * v);
    let strokes = t.clamp(0.0, 1.0) * count;
    let done = strokes.floor();
    let u = strokes - done;
    let gained = if u < TURN {
        (1.0 + RECOIL) * ease(u / TURN)
    } else {
        1.0 + RECOIL * (1.0 - ease(((u - TURN) / SEAT).min(1.0)))
    };
    // Fully wound, the crown stops: no overshoot on the last stroke.
    ((done + gained) / count).min(1.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn calendar_returns_follow_the_previous_civil_date() {
        use super::{Calendar, CalendarJump};
        use jiff::civil::date;
        for (today, last) in [
            (date(2028, 3, 1), 29),
            (date(2027, 3, 1), 28),
            (date(2100, 3, 1), 28),
            (date(2026, 5, 1), 30),
            (date(2028, 1, 1), 31),
        ] {
            let at = |t| CalendarJump::at(today, 0, 0, t);
            let jump = at(0.0).unwrap();
            assert_eq!(jump.from.day, last);
            assert_eq!(jump.progress, 0.0);
            assert!((0.4..0.6).contains(&at(0.115).unwrap().progress));
            assert!(at(0.23).unwrap().progress > 1.0);
            assert!((at(0.379).unwrap().progress - 1.0).abs() < 0.00001);
            assert!(at(0.38).is_none());
            assert!(CalendarJump::at(today, 1, 0, 0.0).is_none());
            assert!(CalendarJump::at(today, 0, 1, 0.0).is_none());
        }
        let monday = date(2026, 12, 21);
        let previous = CalendarJump::at(monday, 0, 0, 0.0).unwrap().from;
        assert_eq!((previous.weekday, Calendar::new(monday).weekday), (6, 0));
        assert_eq!((previous.day, previous.month), (20, 12));
        assert_eq!(Calendar::new(date(2028, 1, 1)).leap_cycle, 0);
    }

    #[test]
    fn date_creeps_through_the_evening_then_snaps_at_midnight() {
        use super::{DATE_CREEP, date_disc_offset as d, date_snapping};
        assert_eq!(d(12, 0, 0.0), 0.0);
        assert_eq!(d(22, 14, 59.0), 0.0);
        // The finger pushes the disc slowly, ever further…
        let (a, b, c) = (d(22, 30, 0.0), d(23, 15, 0.0), d(23, 59, 59.9));
        assert!(0.0 < a && a < b && b < c, "{a} {b} {c}");
        assert!((c - DATE_CREEP).abs() < 1e-3, "{c}");
        // …and at midnight the same disc position reads from the new date.
        assert!((d(0, 0, 0.0) - (DATE_CREEP - 1.0)).abs() < 1e-9);
        // The jumper has it nearly home within a tenth of a second, with a
        // small bounce past, and at rest soon after.
        assert!(d(0, 0, 0.1).abs() < 0.08, "{}", d(0, 0, 0.1));
        assert!((0..40).any(|k| d(0, 0, k as f64 / 100.0) > 0.01));
        assert!(d(0, 0, 0.39).abs() < 1e-3);
        assert_eq!(d(0, 0, 0.4), 0.0);
        assert!(date_snapping(0, 0, 0.2));
        assert!(!date_snapping(0, 0, 0.5));
        assert!(!date_snapping(23, 59, 59.9));
    }

    #[test]
    fn outsize_date_jumps_and_steps_through_missing_days() {
        use super::{outsize_date_step as j, outsize_date_stepping as stepping};
        use jiff::civil::date;
        // Thrown a whole step at midnight, never creeping.
        let d = date(2026, 5, 18);
        let rest = j(d, 12, 0, 0.0);
        assert_eq!((rest.from, rest.to, rest.offset), (17, 18, 0.0));
        assert_eq!(j(d, 23, 59, 59.9), rest);
        let thrown = j(d, 0, 0, 0.0);
        assert_eq!((thrown.from, thrown.to), (17, 18));
        assert!((thrown.offset + 1.0).abs() < 1e-9);
        assert!(j(d, 0, 0, 0.1).offset.abs() < 0.15);
        assert!(stepping(d, 0, 0, 0.2) && !stepping(d, 0, 0, 0.5));
        // After 31 days: one step, straight to the 1st.
        let jan = j(date(2026, 1, 1), 0, 0, 0.0);
        assert_eq!((jan.from, jan.to), (31, 1));
        assert!(!stepping(date(2026, 1, 1), 0, 0, 0.5));
        // After February: 28 → 29 → 30 → 31 → 1, a step at a time.
        let m = date(2026, 3, 1);
        let seen: Vec<_> = (0..4)
            .map(|k| j(m, 0, 0, k as f64 * 0.6 + 0.01))
            .map(|s| (s.from, s.to))
            .collect();
        assert_eq!(seen, [(28, 29), (29, 30), (30, 31), (31, 1)]);
        assert!((j(m, 0, 0, 1.2).offset + 1.0).abs() < 1e-9);
        assert!(stepping(m, 0, 0, 2.0) && !stepping(m, 0, 0, 2.3));
        let rest = j(m, 9, 0, 0.0);
        assert_eq!((rest.from, rest.to, rest.offset), (31, 1, 0.0));
        // After a leap February, one step fewer.
        assert_eq!(j(date(2028, 3, 1), 0, 0, 0.01).from, 29);
    }

    #[test]
    fn eight_day_reserve_runs_out_then_is_wound() {
        use super::eight_day_reserve as w;
        use jiff::civil::date;
        // Monday 2026-05-18 08:00 is a winding morning.
        let d = date(2026, 5, 18);
        assert!(w(d, 8, 0, 0.0).abs() < 1e-9); // empty: winding starts
        assert!((w(d, 8, 0, 48.0) - 1.0).abs() < 1e-9); // 60 strokes later, full
        let day = w(date(2026, 5, 19), 8, 0, 48.0);
        assert!((day - 7.0 / 8.0).abs() < 1e-4, "{day}");
        let low = w(date(2026, 5, 26), 7, 59, 59.0); // eight days on
        assert!((0.0..1e-5).contains(&low), "{low}");
        assert!(w(date(2026, 5, 26), 8, 0, 48.0) > 0.999);
    }

    #[test]
    fn winding_advances_stroke_by_stroke() {
        use super::{EIGHT_DAY_STROKES, eight_day_winding, winding_progress};
        use jiff::civil::date;
        let p = |t| winding_progress(t, EIGHT_DAY_STROKES);
        let stroke = 1.0 / EIGHT_DAY_STROKES;
        let mut peak: f64 = 0.0;
        for k in 0..=6000 {
            let v = p(k as f64 / 6000.0);
            assert!((0.0..=1.0).contains(&v));
            // The click gives back at most a fraction of one stroke.
            assert!(v > peak - 0.2 * stroke, "step {k}: {v} after {peak}");
            peak = peak.max(v);
        }
        assert_eq!((p(0.0), p(1.0)), (0.0, 1.0));
        // Between strokes the hand rests exactly on the turn just made.
        assert!((p(10.9 * stroke) - 11.0 * stroke).abs() < 1e-12);
        // The crown overshoots, then the click seats.
        assert!(p(10.55 * stroke) > p(10.9 * stroke));
        let d = date(2026, 5, 18);
        assert!(eight_day_winding(d, 8, 0, 20.0));
        assert!(!eight_day_winding(d, 8, 0, 49.0));
        assert!(!eight_day_winding(d, 7, 59, 59.0));
    }

    #[test]
    fn power_reserve_runs_down_then_is_wound() {
        use super::{daily_winding, power_reserve};
        // Winding takes 16 s from 08:00, a day's running above empty.
        let low = power_reserve(8, 0, 0.0);
        assert!((low - 2.0 / 3.0).abs() < 1e-4, "{low}");
        assert!((power_reserve(7, 59, 59.9) - low).abs() < 1e-4);
        assert!((power_reserve(8, 0, 16.0) - 1.0).abs() < 1e-9);
        assert!((power_reserve(20, 0, 16.0) - (1.0 - 12.0 / 72.0)).abs() < 1e-9);
        // Halfway through, between strokes, the hand rests halfway up.
        let mid = power_reserve(8, 0, 7.9);
        assert!((mid - (low + (1.0 - low) / 2.0)).abs() < 1e-9, "{mid}");
        assert!(daily_winding(8, 0, 7.9));
        assert!(!daily_winding(8, 0, 17.0));
        assert!(!daily_winding(7, 59, 59.0));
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
