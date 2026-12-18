//! Turns settings into a [`RunPlan`]: every number the engine needs, computed
//! once before the run starts so the click loop only does arithmetic.

use crate::cadence;
use crate::keys::Key;
use crate::platform::{Action, Point};
use crate::settings::{DutyMode, InputKind, Settings};
use std::time::Duration;

/// Shortest release gap between two clicks: below this some games and input
/// stacks (polling-based ones) can miss the button-up.
pub const MIN_RELEASE_GAP: f64 = 0.001;
/// Below this hold time a click is sent as one press+release burst.
pub const MIN_HOLD: f64 = 0.000_25;
/// Longest pause between the two clicks of a double click; any longer and the
/// OS stops recognizing them as a double click.
pub const DOUBLE_CLICK_GAP_MAX: f64 = 0.06;
/// Smallest interval drawn by randomization.
pub const MIN_RANDOM_INTERVAL: f64 = 0.000_5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    /// Press and release in one OS call.
    Tap,
    /// Hold for this many seconds.
    Hold(f64),
    /// Hold for the whole run (duty mode "Hold").
    WholeRun,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyRepeat {
    pub delay: f64,
    pub period: f64,
}

impl Default for KeyRepeat {
    /// Typical desktop defaults (500 ms, ~30 repeats per second).
    fn default() -> Self {
        Self { delay: 0.5, period: 1.0 / 30.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub at: Point,
    pub clicks: u32,
    pub radius: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PointsPlan {
    pub targets: Vec<Target>,
    pub stop_when_complete: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunPlan {
    /// Mean seconds between cycle starts.
    pub interval: f64,
    pub action: Action,
    pub press: Press,
    /// Each cycle is a double click; `double_gap` is the second click's offset.
    pub double: bool,
    pub double_gap: f64,
    /// Coefficient of variation of the interval (0 = fixed timing).
    pub jitter: f64,
    pub click_limit: Option<u64>,
    pub time_limit: Option<Duration>,
    pub points: Option<PointsPlan>,
    /// Keyboard auto-repeat while a key is held for the whole run.
    pub key_repeat: Option<KeyRepeat>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    /// Keyboard mode without a key to press.
    #[error("choose a key to press first")]
    NoKey,
}

/// Hold time for one click inside a slot of `slot` seconds.
fn hold_for(slot: f64, duty_percent: f64) -> Press {
    let gap = MIN_RELEASE_GAP.max(slot * 0.1);
    let hold = (slot * duty_percent / 100.0).min(slot - gap);
    if hold < MIN_HOLD {
        Press::Tap
    } else {
        Press::Hold(hold)
    }
}

pub fn compile(settings: &Settings, key_repeat: KeyRepeat) -> Result<RunPlan, PlanError> {
    let interval = cadence::interval_secs(&settings.cadence);
    let timing = &settings.timing;

    let action = match settings.input.kind {
        InputKind::Mouse => Action::Mouse(settings.input.button),
        InputKind::Keyboard => {
            let key = Key::from_code(&settings.input.key).ok_or(PlanError::NoKey)?;
            Action::Key { key, shift: settings.input.uppercase && key.is_letter() }
        }
    };

    let whole_run = timing.duty_mode == DutyMode::Hold;
    let double = timing.double_click && !whole_run;
    let double_gap = (interval / 2.0).min(DOUBLE_CLICK_GAP_MAX);
    let slot = if double { double_gap } else { interval };
    let press = if whole_run {
        Press::WholeRun
    } else if timing.duty_enabled {
        hold_for(slot, timing.duty_percent)
    } else {
        Press::Tap
    };

    let jitter = if timing.randomize_enabled && !whole_run { timing.randomize_percent / 100.0 } else { 0.0 };

    let limits = &settings.limits;
    let click_limit = limits.clicks_enabled.then_some(limits.clicks);
    let time_limit = limits
        .time_enabled
        .then(|| Duration::from_secs_f64(limits.time * cadence::time_unit_seconds(limits.time_unit)));

    let points = (settings.points.enabled && !settings.points.list.is_empty() && !whole_run).then(|| PointsPlan {
        targets: settings
            .points
            .list
            .iter()
            .map(|p| Target { at: Point::new(p.x, p.y), clicks: p.clicks.max(1), radius: p.radius })
            .collect(),
        stop_when_complete: settings.points.stop_when_complete,
    });

    let key_repeat = match (whole_run, action) {
        (true, Action::Key { .. }) => Some(key_repeat),
        _ => None,
    };

    Ok(RunPlan { interval, action, press, double, double_gap, jitter, click_limit, time_limit, points, key_repeat })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{ClickPoint, MouseButton, RateMode};

    fn hold(p: &RunPlan) -> f64 {
        match p.press {
            Press::Hold(h) => h,
            other => panic!("expected a hold, got {other:?}"),
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    fn plan(edit: impl FnOnce(&mut Settings)) -> RunPlan {
        let mut s = Settings::default();
        edit(&mut s);
        s.sanitize();
        compile(&s, KeyRepeat::default()).unwrap()
    }

    #[test]
    fn defaults_hold_45_percent_of_a_40ms_cycle() {
        let p = plan(|_| {});
        assert_eq!(p.interval, 0.04);
        assert_eq!(p.action, Action::Mouse(MouseButton::Left));
        assert!(close(hold(&p), 0.018));
        assert!((p.jitter - 0.35).abs() < 1e-12);
        assert_eq!(p.click_limit, None);
        assert!(!p.double);
    }

    #[test]
    fn the_release_gap_caps_the_hold_at_high_duty() {
        let p = plan(|s| s.timing.duty_percent = 100.0);
        assert!(close(hold(&p), 0.036));
        let p = plan(|s| {
            s.cadence.rate = 500.0;
            s.timing.duty_percent = 100.0;
        });
        assert!(close(hold(&p), 0.001));
        let p = plan(|s| {
            s.cadence.extended_limit = true;
            s.cadence.rate = 1000.0;
        });
        assert_eq!(p.press, Press::Tap);
    }

    #[test]
    fn duty_off_taps_and_duty_hold_keeps_pressed() {
        assert_eq!(plan(|s| s.timing.duty_enabled = false).press, Press::Tap);
        let p = plan(|s| {
            s.timing.duty_mode = DutyMode::Hold;
            s.timing.double_click = true;
        });
        assert_eq!(p.press, Press::WholeRun);
        assert!(!p.double);
        assert_eq!(p.jitter, 0.0);
        assert_eq!(p.key_repeat, None, "mouse buttons do not auto-repeat");
    }

    #[test]
    fn keyboard_plans_need_a_key_and_shift_only_letters() {
        let mut s = Settings::default();
        s.input.kind = InputKind::Keyboard;
        assert_eq!(compile(&s, KeyRepeat::default()), Err(PlanError::NoKey));
        let p = plan(|s| {
            s.input.kind = InputKind::Keyboard;
            s.input.key = "KeyE".into();
            s.input.uppercase = true;
            s.timing.duty_mode = DutyMode::Hold;
        });
        assert_eq!(p.action, Action::Key { key: Key::KeyE, shift: true });
        assert_eq!(p.key_repeat, Some(KeyRepeat::default()));
        let p = plan(|s| {
            s.input.kind = InputKind::Keyboard;
            s.input.key = "Digit1".into();
            s.input.uppercase = true;
        });
        assert_eq!(p.action, Action::Key { key: Key::Digit1, shift: false });
    }

    #[test]
    fn double_click_uses_a_short_gap_and_scales_the_hold_to_it() {
        let p = plan(|s| {
            s.timing.double_click = true;
            s.cadence.mode = RateMode::Interval;
            s.cadence.interval_ms = 1000;
        });
        assert!(p.double);
        assert_eq!(p.double_gap, DOUBLE_CLICK_GAP_MAX);
        assert!(close(hold(&p), 0.06 * 0.45));
    }

    #[test]
    fn limits_and_points_are_carried_over() {
        let p = plan(|s| {
            s.limits.clicks_enabled = true;
            s.limits.clicks = 50;
            s.limits.time_enabled = true;
            s.limits.time = 2.0;
            s.limits.time_unit = crate::settings::TimeUnit::Minute;
            s.points.enabled = true;
            s.points.list.push(ClickPoint { x: 5, y: 6, clicks: 3, radius: 2, ..ClickPoint::default() });
        });
        assert_eq!(p.click_limit, Some(50));
        assert_eq!(p.time_limit, Some(Duration::from_secs(120)));
        let points = p.points.unwrap();
        assert_eq!(points.targets, vec![Target { at: Point::new(5, 6), clicks: 3, radius: 2 }]);
        assert_eq!(plan(|s| s.points.enabled = true).points, None, "an empty list clicks in place");
    }
}
