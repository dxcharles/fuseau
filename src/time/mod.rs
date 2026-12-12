//! Wall-clock time, smoothed for animation, and per-zone readings.

use std::time::{Duration, Instant};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

/// Maps the monotonic frame clock onto wall-clock time.
///
/// Reading the system clock every frame can jitter (coarse resolution, NTP
/// slewing). Instead we anchor once and advance with `Instant`, re-anchoring
/// when the wall clock jumps (NTP step, manual change, sleep/wake).
#[derive(Debug, Clone, Copy)]
pub struct SmoothClock {
    anchor_instant: Instant,
    anchor_time: Timestamp,
    last_check: Instant,
    /// Shift applied to the system clock (developer previews only).
    offset: SignedDuration,
}

const RESYNC_THRESHOLD: Duration = Duration::from_millis(500);
const CHECK_INTERVAL: Duration = Duration::from_secs(1);

impl SmoothClock {
    /// `FUSEAU_START=<RFC 3339 instant>` starts the clock at that moment
    /// (e.g. a full moon or a DST change) for previews; it then runs normally.
    pub fn new() -> Self {
        let offset = std::env::var("FUSEAU_START")
            .ok()
            .and_then(|s| s.parse::<Timestamp>().ok())
            .map(|start| start.duration_since(Timestamp::now()))
            .unwrap_or(SignedDuration::ZERO);
        Self::with_offset(offset)
    }

    fn with_offset(offset: SignedDuration) -> Self {
        let now = Instant::now();
        let clock = Self {
            anchor_instant: now,
            anchor_time: Timestamp::now(),
            last_check: now,
            offset,
        };
        Self {
            anchor_time: clock.system_now(),
            ..clock
        }
    }

    fn system_now(&self) -> Timestamp {
        Timestamp::now()
            .checked_add(self.offset)
            .unwrap_or_else(|_| Timestamp::now())
    }

    /// Wall-clock time at the frame instant `at`.
    pub fn now(&mut self, at: Instant) -> Timestamp {
        let predicted = self.predict(at);
        if at.saturating_duration_since(self.last_check) >= CHECK_INTERVAL {
            self.last_check = at;
            let actual = self.system_now();
            let drift = actual.duration_since(predicted).unsigned_abs();
            if drift > RESYNC_THRESHOLD {
                self.anchor_instant = at;
                self.anchor_time = actual;
                return actual;
            }
        }
        predicted
    }

    fn predict(&self, at: Instant) -> Timestamp {
        let elapsed = at.saturating_duration_since(self.anchor_instant);
        let elapsed = SignedDuration::try_from(elapsed).unwrap_or(SignedDuration::ZERO);
        self.anchor_time
            .checked_add(elapsed)
            .unwrap_or(self.anchor_time)
    }
}

/// A watch's reading of the current instant in its own time zone.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub hour: u8,
    pub minute: u8,
    /// Seconds within the minute, including the fraction.
    pub seconds: f64,
    pub date: Date,
    /// Calendar-day difference from the viewer's local date (-1, 0, +1…).
    pub day_delta: i32,
    /// UTC offset in seconds (DST aware).
    pub offset_seconds: i32,
}

impl Reading {
    pub fn new(at: Timestamp, tz: &TimeZone, local_date: Date) -> Self {
        let zdt = at.to_zoned_datetime(tz.clone());
        let date = zdt.date();
        Self {
            hour: zdt.hour() as u8,
            minute: zdt.minute() as u8,
            seconds: zdt.second() as f64 + zdt.subsec_nanosecond() as f64 * 1e-9,
            date,
            day_delta: day_delta(local_date, date),
            offset_seconds: zdt.offset().seconds(),
        }
    }

    /// Daytime between 06:00 and 18:00 local, for the day/night indicator.
    pub fn is_day(&self) -> bool {
        (6..18).contains(&self.hour)
    }

    pub fn day_of_month(&self) -> i8 {
        self.date.day()
    }

    /// "UTC+5:45", "UTC−3", "UTC".
    pub fn utc_label(&self) -> String {
        let s = self.offset_seconds;
        if s == 0 {
            return "UTC".into();
        }
        let sign = if s < 0 { '\u{2212}' } else { '+' };
        let (h, m) = (s.abs() / 3600, (s.abs() % 3600) / 60);
        if m == 0 {
            format!("UTC{sign}{h}")
        } else {
            format!("UTC{sign}{h}:{m:02}")
        }
    }
}

fn day_delta(local: Date, other: Date) -> i32 {
    // The date line can separate two calendar days in just 25 hours.
    (other - local).get_days()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn kathmandu_quarter_hour_offset() {
        let tz = TimeZone::get("Asia/Kathmandu").unwrap();
        let r = Reading::new(
            ts("2026-12-11T12:00:00Z"),
            &tz,
            jiff::civil::date(2026, 12, 11),
        );
        assert_eq!((r.hour, r.minute), (17, 45));
        assert_eq!(r.utc_label(), "UTC+5:45");
    }

    #[test]
    fn new_york_dst_transition() {
        let tz = TimeZone::get("America/New_York").unwrap();
        let local = jiff::civil::date(2027, 3, 14);
        // 06:59:59Z = 01:59:59 EST; one second later = 03:00:00 EDT.
        let before = Reading::new(ts("2027-03-14T06:59:59Z"), &tz, local);
        let after = Reading::new(ts("2027-03-14T07:00:00Z"), &tz, local);
        assert_eq!((before.hour, before.minute), (1, 59));
        assert_eq!((after.hour, after.minute), (3, 0));
        assert_eq!(before.utc_label(), "UTC\u{2212}5");
        assert_eq!(after.utc_label(), "UTC\u{2212}4");
    }

    #[test]
    fn day_delta_across_date_line() {
        let local = jiff::civil::date(2026, 12, 11);
        let at = ts("2026-12-11T20:00:00Z");
        let tokyo = Reading::new(at, &TimeZone::get("Asia/Tokyo").unwrap(), local);
        let honolulu = Reading::new(at, &TimeZone::get("Pacific/Honolulu").unwrap(), local);
        assert_eq!(tokyo.day_delta, 1);
        assert_eq!(honolulu.day_delta, 0);
        let early = ts("2026-12-11T05:00:00Z");
        let hnl = Reading::new(early, &TimeZone::get("Pacific/Honolulu").unwrap(), local);
        assert_eq!(hnl.day_delta, -1);
    }

    #[test]
    fn two_calendar_days_across_date_line() {
        let at = ts("2026-12-11T10:30:00Z");
        let west = TimeZone::get("Pacific/Pago_Pago").unwrap();
        let east = TimeZone::get("Pacific/Kiritimati").unwrap();
        let local = |tz: &TimeZone| at.to_zoned_datetime(tz.clone()).date();
        assert_eq!(Reading::new(at, &east, local(&west)).day_delta, 2);
        assert_eq!(Reading::new(at, &west, local(&east)).day_delta, -2);
    }

    #[test]
    fn smooth_clock_advances_monotonically() {
        let mut c = SmoothClock::new();
        let t0 = Instant::now();
        let a = c.now(t0);
        let b = c.now(t0 + Duration::from_millis(16));
        assert!(b > a);
    }
}
