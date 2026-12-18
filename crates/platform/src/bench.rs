//! Measures the real scheduler against the real OS timer without sending any
//! input: the injector only records press times. Used by the `measure`
//! example and by the app's developer tools.

use clicker_core::engine::{self, Control, NoGuard};
use clicker_core::plan::{compile, KeyRepeat};
use clicker_core::platform::{Action, InjectError, InputInjector, Point};
use clicker_core::rng::Rng;
use clicker_core::settings::Settings;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchResult {
    pub requested: f64,
    pub randomized: bool,
    pub measured: f64,
    /// (measured - requested) / requested, in percent.
    pub error_percent: f64,
    /// Lateness against the ideal grid (fixed timing only), microseconds.
    pub late_p50_us: Option<f64>,
    pub late_p99_us: Option<f64>,
    /// CPU used by the click thread, percent of one core.
    pub cpu_percent: f64,
    pub clicks: usize,
}

struct Recorder {
    presses: Vec<Instant>,
}

impl InputInjector for Recorder {
    fn set(&mut self, _action: Action, down: bool) -> Result<(), InjectError> {
        if down && self.presses.len() < self.presses.capacity() {
            self.presses.push(Instant::now());
        }
        Ok(())
    }

    fn tap(&mut self, _action: Action, count: u32) -> Result<(), InjectError> {
        let now = Instant::now();
        for _ in 0..count {
            if self.presses.len() < self.presses.capacity() {
                self.presses.push(now);
            }
        }
        Ok(())
    }

    fn move_to(&mut self, _point: Point) -> Result<(), InjectError> {
        Ok(())
    }
}

struct StopAt(Instant);

impl Control for StopAt {
    fn stop_requested(&self) -> bool {
        Instant::now() >= self.0
    }
}

/// Runs the engine at `rate` clicks per second for `seconds`.
pub fn measure(rate: f64, randomize_percent: Option<f64>, seconds: f64) -> BenchResult {
    let mut s = Settings::default();
    s.cadence.extended_limit = rate > clicker_core::settings::limits::RATE_STANDARD_MAX;
    s.cadence.rate = rate;
    s.timing.randomize_enabled = randomize_percent.is_some();
    s.timing.randomize_percent = randomize_percent.unwrap_or(0.0);
    s.timing.double_click = false;
    s.sanitize();
    let plan = compile(&s, KeyRepeat::default()).expect("a mouse plan always compiles");
    let capacity = (rate * seconds * 1.5) as usize + 64;
    // Allocated up front so recording never allocates inside the loop.
    let mut recorder = Recorder { presses: Vec::with_capacity(capacity) };
    let mut timer = crate::new_timer();
    let cpu0 = crate::thread_cpu_time();
    let started = Instant::now();
    let control = StopAt(started + Duration::from_secs_f64(seconds));
    engine::run(&plan, &mut recorder, timer.as_mut(), &mut NoGuard, &control, &mut Rng::from_entropy());
    let wall = started.elapsed().as_secs_f64().max(1e-9);
    let cpu_percent = (crate::thread_cpu_time().saturating_sub(cpu0)).as_secs_f64() / wall * 100.0;

    let presses = &recorder.presses;
    let (measured, late_p50_us, late_p99_us) = if presses.len() < 2 {
        (0.0, None, None)
    } else {
        let span = presses[presses.len() - 1].duration_since(presses[0]).as_secs_f64();
        let measured = (presses.len() - 1) as f64 / span;
        if randomize_percent.is_some() {
            (measured, None, None)
        } else {
            let interval = 1.0 / rate;
            let mut late: Vec<f64> = presses
                .iter()
                .enumerate()
                .map(|(i, t)| t.duration_since(presses[0]).as_secs_f64() - i as f64 * interval)
                .collect();
            late.sort_by(|a, b| a.total_cmp(b));
            (measured, Some(late[late.len() / 2] * 1e6), Some(late[late.len() * 99 / 100] * 1e6))
        }
    };
    BenchResult {
        requested: rate,
        randomized: randomize_percent.is_some(),
        measured,
        error_percent: if measured > 0.0 { (measured - rate) / rate * 100.0 } else { -100.0 },
        late_p50_us,
        late_p99_us,
        cpu_percent,
        clicks: presses.len(),
    }
}
