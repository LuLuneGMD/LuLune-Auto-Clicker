//! Click speed arithmetic shared by the engine and the UI.

use crate::settings::{Cadence, RateMode, RateUnit, TimeUnit};

pub fn unit_seconds(unit: RateUnit) -> f64 {
    match unit {
        RateUnit::Second => 1.0,
        RateUnit::Minute => 60.0,
        RateUnit::Hour => 3_600.0,
        RateUnit::Day => 86_400.0,
    }
}

pub fn time_unit_seconds(unit: TimeUnit) -> f64 {
    match unit {
        TimeUnit::Second => 1.0,
        TimeUnit::Minute => 60.0,
        TimeUnit::Hour => 3_600.0,
    }
}

/// Seconds between two click cycles, never shorter than the active speed cap.
pub fn interval_secs(cadence: &Cadence) -> f64 {
    let raw = match cadence.mode {
        RateMode::Rate => unit_seconds(cadence.unit) / cadence.rate.max(f64::MIN_POSITIVE),
        RateMode::Interval => cadence.interval_ms as f64 / 1000.0,
    };
    let floor = 1.0 / cadence.max_rate();
    if raw.is_finite() {
        raw.max(floor)
    } else {
        floor
    }
}

/// Click cycles per second.
pub fn cycles_per_second(cadence: &Cadence) -> f64 {
    1.0 / interval_secs(cadence)
}

/// Converts the current speed into the other input mode, so switching
/// between "rate" and "interval" keeps the same speed.
pub fn equivalent_interval_ms(cadence: &Cadence) -> u64 {
    (interval_secs(cadence) * 1000.0).round().max(1.0) as u64
}

pub fn equivalent_rate(cadence: &Cadence, unit: RateUnit) -> f64 {
    let rate = unit_seconds(unit) / interval_secs(cadence);
    (rate * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(rate: f64, unit: RateUnit) -> Cadence {
        Cadence { mode: RateMode::Rate, rate, unit, ..Cadence::default() }
    }

    #[test]
    fn intervals_for_each_unit() {
        assert_eq!(interval_secs(&rate(25.0, RateUnit::Second)), 0.04);
        assert_eq!(interval_secs(&rate(30.0, RateUnit::Minute)), 2.0);
        assert_eq!(interval_secs(&rate(2.0, RateUnit::Hour)), 1800.0);
        assert_eq!(interval_secs(&rate(1.0, RateUnit::Day)), 86_400.0);
        let interval = Cadence { mode: RateMode::Interval, interval_ms: 250, ..Cadence::default() };
        assert_eq!(interval_secs(&interval), 0.25);
    }

    #[test]
    fn the_speed_cap_applies_in_both_modes() {
        assert_eq!(interval_secs(&rate(5_000.0, RateUnit::Second)), 1.0 / 500.0);
        let mut extended = rate(5_000.0, RateUnit::Second);
        extended.extended_limit = true;
        assert_eq!(interval_secs(&extended), 1.0 / 1000.0);
        let fast = Cadence { mode: RateMode::Interval, interval_ms: 0, ..Cadence::default() };
        assert_eq!(interval_secs(&fast), 1.0 / 500.0);
        assert!(interval_secs(&rate(0.0, RateUnit::Second)).is_finite());
    }

    #[test]
    fn switching_modes_keeps_the_speed() {
        let c = rate(25.0, RateUnit::Second);
        assert_eq!(equivalent_interval_ms(&c), 40);
        let i = Cadence { mode: RateMode::Interval, interval_ms: 1500, ..Cadence::default() };
        assert_eq!(equivalent_rate(&i, RateUnit::Minute), 40.0);
        assert!((cycles_per_second(&c) - 25.0).abs() < 1e-9);
    }
}
