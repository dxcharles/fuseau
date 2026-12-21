//! Simulation of a mechanical watch movement.
//!
//! A lever escapement releases the gear train in discrete beats. The seconds
//! hand therefore advances in small steps (8 per second at 28,800 vph), and
//! each step is a fast, slightly under-damped motion as the escape wheel
//! drops onto the next pallet: a tiny overshoot, then it settles.
//! The minute and hour hands are geared down so far that their motion is
//! effectively continuous.

use std::f64::consts::TAU;

/// Common balance frequencies, in vibrations (beats) per hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // selectable in settings (M6)
pub enum BeatRate {
    /// 2.5 Hz — vintage pieces.
    Vph18000,
    /// 3 Hz — many classic hand-wound calibres.
    Vph21600,
    /// 4 Hz — the modern standard.
    Vph28800,
    /// 5 Hz — high-beat.
    Vph36000,
}

impl BeatRate {
    pub fn beats_per_second(self) -> f64 {
        match self {
            BeatRate::Vph18000 => 5.0,
            BeatRate::Vph21600 => 6.0,
            BeatRate::Vph28800 => 8.0,
            BeatRate::Vph36000 => 10.0,
        }
    }
}

/// Dynamics of a single escapement step.
#[derive(Debug, Clone, Copy)]
pub struct Escapement {
    pub rate: BeatRate,
    /// Offset of this watch's beat relative to the wall-clock second, in
    /// beats (0.0..1.0). Zero keeps every watch beating in sync.
    pub phase: f64,
    /// Damping ratio of the step response (< 1 overshoots).
    pub damping: f64,
    /// Natural angular frequency of the step response, rad/s.
    pub omega: f64,
}

impl Default for Escapement {
    fn default() -> Self {
        // ζ = 0.45 gives ~20 % overshoot; ω chosen so a step settles in ~20 ms.
        Self {
            rate: BeatRate::Vph28800,
            phase: 0.0,
            damping: 0.45,
            omega: 450.0,
        }
    }
}

impl Escapement {
    /// Which beat the seconds hand is on, counted from the top of the minute.
    pub fn beat(&self, seconds: f64) -> f64 {
        (seconds * self.rate.beats_per_second() - self.phase).floor()
    }

    pub fn rest_delay(&self, seconds: f64) -> std::time::Duration {
        let rate = self.rate.beats_per_second();
        let phase = (seconds * rate - self.phase).rem_euclid(1.0);
        if phase / rate < 0.030 {
            std::time::Duration::ZERO
        } else {
            std::time::Duration::from_secs_f64((1.0 - phase) / rate)
        }
    }

    /// Normalised step response: 0 at the moment the beat is released,
    /// approaching 1 (with overshoot) as the hand comes to rest.
    pub fn step_response(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        let z = self.damping;
        let wn = self.omega;
        let wd = wn * (1.0 - z * z).sqrt();
        let decay = (-z * wn * t).exp();
        1.0 - decay * ((wd * t).cos() + (z / (1.0 - z * z).sqrt()) * (wd * t).sin())
    }

    /// Seconds-hand angle in radians (0 = 12 o'clock, clockwise) for a time
    /// `seconds` in 0.0..60.0 within the current minute.
    pub fn seconds_angle(&self, seconds: f64) -> f64 {
        let bps = self.rate.beats_per_second();
        let beats = seconds * bps - self.phase;
        let n = beats.floor();
        let since_beat = (beats - n) / bps;
        let step = TAU / 60.0 / bps;
        // The hand leaves beat n-1 when beat n is released.
        let angle = (n - 1.0) * step + step * self.step_response(since_beat);
        angle.rem_euclid(TAU)
    }
}

/// Angles of the three hands, radians clockwise from 12 o'clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandAngles {
    pub hour: f64,
    pub minute: f64,
    pub second: f64,
}

/// Wall-clock reading of a watch: hour (0..24), minute, and seconds with
/// fraction.
pub fn hand_angles(hour: u8, minute: u8, seconds: f64, esc: &Escapement) -> HandAngles {
    let minutes = minute as f64 + seconds / 60.0;
    let hours = (hour % 12) as f64 + minutes / 60.0;
    HandAngles {
        hour: hours / 12.0 * TAU,
        minute: minutes / 60.0 * TAU,
        second: esc.seconds_angle(seconds),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    #[test]
    fn step_response_settles_to_one() {
        let e = Escapement::default();
        assert_eq!(e.step_response(0.0), 0.0);
        assert!((e.step_response(0.1) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn step_response_overshoots() {
        let e = Escapement::default();
        let peak = (1..100)
            .map(|i| e.step_response(i as f64 * 0.0005))
            .fold(0.0, f64::max);
        assert!(peak > 1.05 && peak < 1.35, "peak = {peak}");
    }

    #[test]
    fn sleeps_only_after_the_hand_settles() {
        let esc = Escapement::default();
        assert!(esc.rest_delay(0.015).is_zero());
        assert_eq!(esc.rest_delay(0.05).as_millis(), 75);
        assert!(esc.rest_delay(0.125).is_zero());
    }

    #[test]
    fn seconds_hand_rests_on_beats() {
        let e = Escapement::default();
        // Just before beat 9 at 4 Hz (t = 1.125 s) the hand rests on beat 8,
        // i.e. exactly one second.
        let a = e.seconds_angle(1.125 - 1e-6);
        assert!((a - TAU / 60.0).abs() < 1e-4, "a = {a}");
    }

    #[test]
    fn seconds_hand_moves_in_discrete_steps() {
        let e = Escapement::default();
        // Late in a beat interval the hand barely moves.
        let a1 = e.seconds_angle(10.10);
        let a2 = e.seconds_angle(10.12);
        assert!((a1 - a2).abs() < 1e-3);
        // Across a beat it advances one step (1/8 s = 0.75°).
        let b = e.seconds_angle(10.25 - 1e-6);
        let step = TAU / 60.0 / 8.0;
        assert!((b - a2 - step).abs() < 1e-3);
    }

    #[test]
    fn hour_and_minute_hands_are_continuous() {
        let e = Escapement::default();
        let h = hand_angles(15, 30, 0.0, &e);
        assert!((h.minute - TAU / 2.0).abs() < EPS);
        assert!((h.hour - 3.5 / 12.0 * TAU).abs() < EPS);
    }

    #[test]
    fn quarter_hour_offset_zones_place_hour_hand_correctly() {
        // 5:45 — e.g. a Kathmandu reading.
        let h = hand_angles(5, 45, 0.0, &Escapement::default());
        assert!((h.hour - 5.75 / 12.0 * TAU).abs() < EPS);
    }

    #[test]
    fn independent_phase_shifts_beat() {
        let synced = Escapement::default();
        let shifted = Escapement {
            phase: 0.5,
            ..synced
        };
        assert!((synced.seconds_angle(30.03) - shifted.seconds_angle(30.03)).abs() > 1e-4);
    }
}
