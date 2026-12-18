//! The click loop.
//!
//! Timing model:
//! * Every cycle starts at an absolute deadline. Lateness (OS wake-up jitter)
//!   never accumulates: the next deadline is computed from the schedule, not
//!   from when we actually woke up.
//! * Randomized intervals are drawn from a log-normal distribution whose mean
//!   is exactly the requested interval (a clipped normal would slow the clicker
//!   down at high randomization), plus a gentle feedback term that pulls the
//!   schedule back to the ideal grid. Over any 10 s window the average speed
//!   stays within a fraction of a percent of the request.
//! * The loop does not allocate: a cycle is a fixed array of timed steps.
//! * Long waits are cut into short slices so stop requests and failsafes are
//!   noticed within [`POLL_SLICE`] even at one click per hour.

use crate::plan::{Press, RunPlan, Target, MIN_HOLD, MIN_RANDOM_INTERVAL, MIN_RELEASE_GAP};
use crate::platform::{InputInjector, Point, PreciseTimer};
use crate::rng::Rng;
use crate::stop::StopReason;
use std::time::{Duration, Instant};

/// Longest uninterrupted sleep.
pub const POLL_SLICE: Duration = Duration::from_millis(10);
/// Strength of the pull back to the ideal schedule (cycles to absorb an error).
const DRIFT_HORIZON: f64 = 4.0;
/// When the loop falls this far behind (system sleep, debugger), it restarts
/// the schedule instead of firing a burst of catch-up clicks.
const RESYNC_AFTER_CYCLES: f64 = 4.0;
const RESYNC_AFTER_MIN: f64 = 0.05;
/// Smooth travel between click points only when there is time for it.
const TRAVEL_MIN_WINDOW: f64 = 0.03;
const TRAVEL_MAX_WINDOW: f64 = 0.25;
const TRAVEL_MAX_STEPS: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Run,
    /// Skip clicks for now (pause zone); the schedule restarts on resume.
    Pause,
    Stop(StopReason),
}

/// Failsafes, zones and app filters, checked before every click and between
/// slices of every wait.
pub trait Guard {
    fn check(&mut self, now: Instant) -> Verdict;
}

/// A guard that never objects.
pub struct NoGuard;

impl Guard for NoGuard {
    fn check(&mut self, _now: Instant) -> Verdict {
        Verdict::Run
    }
}

/// Link to the rest of the app: stop requests in, progress out.
pub trait Control {
    fn stop_requested(&self) -> bool;
    /// Called after every cycle with cheap values only.
    fn report(&self, _clicks: u64, _paused: bool, _point: Option<usize>) {}
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunOutcome {
    pub reason: StopReason,
    pub clicks: u64,
    pub elapsed: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum StepKind {
    Down,
    Up,
    Tap,
    Move(Point),
}

#[derive(Clone, Copy, Debug)]
struct Step {
    at: f64,
    kind: StepKind,
}

/// One cycle's steps, ordered by time. Fixed capacity: no allocation.
struct Steps {
    items: [Step; 4 + TRAVEL_MAX_STEPS],
    len: usize,
}

impl Steps {
    fn new() -> Self {
        Self { items: [Step { at: 0.0, kind: StepKind::Tap }; 4 + TRAVEL_MAX_STEPS], len: 0 }
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    fn push(&mut self, at: f64, kind: StepKind) {
        if self.len < self.items.len() {
            self.items[self.len] = Step { at, kind };
            self.len += 1;
        }
    }
}

enum Wait {
    Reached,
    Paused,
    Stopped(StopReason),
}

struct PointCursor<'p> {
    targets: &'p [Target],
    index: usize,
    remaining: u32,
    stop_when_complete: bool,
}

impl<'p> PointCursor<'p> {
    fn current(&self) -> &Target {
        &self.targets[self.index]
    }

    /// Consumes one cycle. Returns `false` when the list is done and the run
    /// must end.
    fn advance(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining > 0 {
            return true;
        }
        self.index += 1;
        if self.index == self.targets.len() {
            if self.stop_when_complete {
                return false;
            }
            self.index = 0;
        }
        self.remaining = self.current().clicks;
        true
    }
}

struct Loop<'a> {
    plan: &'a RunPlan,
    io: &'a mut dyn InputInjector,
    timer: &'a mut dyn PreciseTimer,
    guard: &'a mut dyn Guard,
    control: &'a dyn Control,
    rng: &'a mut Rng,
    start: Instant,
    clicks: u64,
    held: bool,
    paused: bool,
}

impl Loop<'_> {
    fn deadline_reasons(&self, now: Instant) -> Option<StopReason> {
        if self.control.stop_requested() {
            return Some(StopReason::User);
        }
        match self.plan.time_limit {
            Some(limit) if now.duration_since(self.start) >= limit => {
                Some(StopReason::TimeLimit { seconds: limit.as_secs_f64() })
            }
            _ => None,
        }
    }

    /// Sleeps until `deadline`, checking stop requests and guards every slice.
    /// `allow_pause` is false while a button is held mid-click: the click is
    /// finished first.
    fn wait_until(&mut self, deadline: Instant, allow_pause: bool) -> Wait {
        loop {
            let now = self.timer.now();
            if let Some(reason) = self.deadline_reasons(now) {
                return Wait::Stopped(reason);
            }
            match self.guard.check(now) {
                Verdict::Stop(reason) => return Wait::Stopped(reason),
                Verdict::Pause if allow_pause => return Wait::Paused,
                _ => {}
            }
            if now >= deadline {
                return Wait::Reached;
            }
            let slice_end = now + POLL_SLICE;
            self.timer.sleep_until(deadline.min(slice_end));
        }
    }

    fn send(&mut self, kind: StepKind) -> Result<(), StopReason> {
        let action = self.plan.action;
        let result = match kind {
            StepKind::Down => self.io.set(action, true).map(|_| self.held = true),
            StepKind::Up => self.io.set(action, false).map(|_| self.held = false),
            StepKind::Tap => self.io.tap(action, 1),
            StepKind::Move(p) => self.io.move_to(p),
        };
        result.map_err(|e| StopReason::InputFailed { detail: e.0 })
    }

    fn release(&mut self) {
        if self.held {
            let _ = self.io.set(self.plan.action, false);
            self.held = false;
        }
        self.io.release_all();
    }

    fn set_paused(&mut self, paused: bool, point: Option<usize>) {
        if self.paused != paused {
            self.paused = paused;
            self.control.report(self.clicks, paused, point);
        }
    }

    /// Waits out a pause. Returns the time the clicker may resume at.
    fn sit_out_pause(&mut self, point: Option<usize>) -> Result<Instant, StopReason> {
        self.release();
        self.set_paused(true, point);
        loop {
            let now = self.timer.now();
            if let Some(reason) = self.deadline_reasons(now) {
                return Err(reason);
            }
            match self.guard.check(now) {
                Verdict::Stop(reason) => return Err(reason),
                Verdict::Pause => self.timer.sleep_until(now + POLL_SLICE),
                Verdict::Run => {
                    self.set_paused(false, point);
                    return Ok(now);
                }
            }
        }
    }

    fn draw_interval(&mut self, drift: f64) -> f64 {
        let plan = self.plan;
        if plan.jitter <= 0.0 {
            return plan.interval;
        }
        let correction = (-drift / DRIFT_HORIZON).clamp(-0.5 * plan.interval, 0.5 * plan.interval);
        let mean = plan.interval + correction;
        // Log-normal with the requested mean and coefficient of variation.
        let sigma2 = (1.0 + plan.jitter * plan.jitter).ln();
        let mu = mean.ln() - sigma2 / 2.0;
        (mu + sigma2.sqrt() * self.rng.standard_normal()).exp().max(MIN_RANDOM_INTERVAL)
    }

    fn jittered(&mut self, target: &Target) -> Point {
        if target.radius == 0 {
            return target.at;
        }
        let (dx, dy) = self.rng.in_disk(f64::from(target.radius));
        Point::new(target.at.x + dx.round() as i32, target.at.y + dy.round() as i32)
    }

    fn whole_run(&mut self) -> StopReason {
        let mut next_repeat: Option<Instant> = None;
        loop {
            if !self.held {
                if let Err(reason) = self.send(StepKind::Down) {
                    return reason;
                }
                self.clicks += 1;
                self.control.report(self.clicks, false, None);
                next_repeat = self.plan.key_repeat.map(|r| self.timer.now() + Duration::from_secs_f64(r.delay));
            }
            let deadline = next_repeat.unwrap_or_else(|| self.timer.now() + Duration::from_secs(3600));
            match self.wait_until(deadline, true) {
                Wait::Stopped(reason) => return reason,
                Wait::Paused => {
                    if let Err(reason) = self.sit_out_pause(None) {
                        return reason;
                    }
                }
                Wait::Reached => {
                    if let Some(repeat) = self.plan.key_repeat {
                        // Auto-repeat: another key-down while the key stays held.
                        if let Err(reason) = self.io.set(self.plan.action, true) {
                            return StopReason::InputFailed { detail: reason.0 };
                        }
                        self.clicks += 1;
                        self.control.report(self.clicks, false, None);
                        next_repeat = Some(deadline + Duration::from_secs_f64(repeat.period));
                    }
                }
            }
        }
    }

    /// Hold time for a click in a slot of `slot` seconds, capped so the
    /// release always comes before the next press. `None` means a tap.
    fn hold_in(&self, slot: f64) -> Option<f64> {
        match self.plan.press {
            Press::Hold(hold) => {
                let cap = slot - MIN_RELEASE_GAP.max(slot * 0.1);
                let hold = hold.min(cap);
                (hold >= MIN_HOLD).then_some(hold)
            }
            _ => None,
        }
    }

    fn clicking(&mut self) -> StopReason {
        let plan = self.plan;
        let mut points = plan.points.as_ref().map(|p| PointCursor {
            targets: &p.targets,
            index: 0,
            remaining: p.targets[0].clicks,
            stop_when_complete: p.stop_when_complete,
        });
        let mut steps = Steps::new();
        let mut travel = Steps::new();
        let mut cycle_start = self.timer.now();
        // Schedule bookkeeping, in seconds since the schedule origin: where the
        // cycles should start on average (`ideal`) and where they do (`actual`).
        let mut ideal = 0.0f64;
        let mut actual = 0.0f64;
        let mut interval = self.draw_interval(0.0);
        let mut last_pos: Option<Point> = None;

        'cycle: loop {
            let point_index = points.as_ref().map(|p| p.index);
            let next_start = cycle_start + Duration::from_secs_f64(interval);

            // -- build the cycle ------------------------------------------------
            steps.clear();
            if let Some(cursor) = &points {
                let target = *cursor.current();
                let at = self.jittered(&target);
                if last_pos != Some(at) {
                    steps.push(0.0, StepKind::Move(at));
                    last_pos = Some(at);
                }
            }
            let clicks_left = plan.click_limit.map(|limit| limit.saturating_sub(self.clicks));
            let presses = if plan.double && clicks_left != Some(1) { 2 } else { 1 };
            let slot = if presses == 2 { plan.double_gap.min(interval / 2.0) } else { interval };
            let hold = self.hold_in(slot);
            for n in 0..presses {
                let offset = n as f64 * slot;
                match hold {
                    Some(hold) => {
                        steps.push(offset, StepKind::Down);
                        steps.push(offset + hold, StepKind::Up);
                    }
                    None => steps.push(offset, StepKind::Tap),
                }
            }

            // -- run it ---------------------------------------------------------
            let mut press_time = cycle_start;
            let mut first_press: Option<Instant> = None;
            for i in 0..steps.len {
                let step = steps.items[i];
                let at = if step.kind == StepKind::Up {
                    // Keep the full hold even when the press itself was late.
                    press_time + Duration::from_secs_f64(step.at - steps.items[i - 1].at)
                } else {
                    cycle_start + Duration::from_secs_f64(step.at)
                };
                let mid_click = self.held;
                match self.wait_until(at, !mid_click) {
                    Wait::Reached => {}
                    Wait::Stopped(reason) => return reason,
                    Wait::Paused => match self.sit_out_pause(point_index) {
                        Ok(resume) => {
                            // Restart the schedule and redo this cycle.
                            cycle_start = resume;
                            ideal = 0.0;
                            actual = 0.0;
                            interval = self.draw_interval(0.0);
                            last_pos = None;
                            continue 'cycle;
                        }
                        Err(reason) => return reason,
                    },
                }
                if step.kind == StepKind::Down || step.kind == StepKind::Tap {
                    press_time = self.timer.now();
                    first_press.get_or_insert(press_time);
                }
                if let Err(reason) = self.send(step.kind) {
                    return reason;
                }
                // Counted when pressed: a stop during the hold still clicks.
                if matches!(step.kind, StepKind::Down | StepKind::Tap) {
                    self.clicks += 1;
                }
            }
            self.control.report(self.clicks, false, point_index);

            if let Some(limit) = plan.click_limit {
                if self.clicks >= limit {
                    return StopReason::ClickLimit { clicks: limit };
                }
            }
            if let Some(cursor) = &mut points {
                if !cursor.advance() {
                    return StopReason::PointsComplete;
                }
            }

            // -- schedule the next cycle -----------------------------------------
            ideal += plan.interval;
            actual += interval;
            // A cycle that fired far too late (the machine slept, a debugger
            // paused us) restarts the schedule from that late press rather
            // than firing a burst of catch-up clicks.
            let fired = first_press.unwrap_or(cycle_start);
            let late = fired.saturating_duration_since(cycle_start).as_secs_f64();
            if late > (RESYNC_AFTER_CYCLES * plan.interval).max(RESYNC_AFTER_MIN) {
                ideal = 0.0;
                actual = 0.0;
                let gap = self.draw_interval(0.0);
                cycle_start = fired + Duration::from_secs_f64(gap);
                interval = self.draw_interval(0.0);
            } else {
                cycle_start = next_start;
                interval = self.draw_interval(actual - ideal);
            }

            // -- smooth travel to the next point --------------------------------
            if let (Some(cursor), Some(from)) = (&points, last_pos) {
                let target = *cursor.current();
                let window_start = self.timer.now();
                let window = cycle_start.saturating_duration_since(window_start).as_secs_f64() - 0.002;
                if target.at != from && window >= TRAVEL_MIN_WINDOW {
                    let window = window.min(TRAVEL_MAX_WINDOW);
                    let count = ((window / 0.012) as usize).clamp(2, TRAVEL_MAX_STEPS);
                    travel.clear();
                    let (fx, fy) = (f64::from(from.x), f64::from(from.y));
                    let (tx, ty) = (f64::from(target.at.x), f64::from(target.at.y));
                    // Bend the path a little, like a hand would.
                    let bend = (self.rng.unit() - 0.5) * 0.25;
                    let (cx, cy) = ((fx + tx) / 2.0 - (ty - fy) * bend, (fy + ty) / 2.0 + (tx - fx) * bend);
                    for s in 1..count {
                        let t = s as f64 / count as f64;
                        let e = t * t * (3.0 - 2.0 * t);
                        let u = 1.0 - e;
                        let x = u * u * fx + 2.0 * u * e * cx + e * e * tx;
                        let y = u * u * fy + 2.0 * u * e * cy + e * e * ty;
                        travel.push(window * t, StepKind::Move(Point::new(x.round() as i32, y.round() as i32)));
                    }
                    for step in &travel.items[..travel.len] {
                        match self.wait_until(window_start + Duration::from_secs_f64(step.at), true) {
                            Wait::Reached => {}
                            Wait::Stopped(reason) => return reason,
                            Wait::Paused => break,
                        }
                        if let Err(reason) = self.send(step.kind) {
                            return reason;
                        }
                        if let StepKind::Move(p) = step.kind {
                            last_pos = Some(p);
                        }
                    }
                }
            }
        }
    }
}

/// Runs a plan until something stops it. Always releases what it pressed.
pub fn run(
    plan: &RunPlan,
    io: &mut dyn InputInjector,
    timer: &mut dyn PreciseTimer,
    guard: &mut dyn Guard,
    control: &dyn Control,
    rng: &mut Rng,
) -> RunOutcome {
    let start = timer.now();
    let mut state = Loop { plan, io, timer, guard, control, rng, start, clicks: 0, held: false, paused: false };

    // Refuse to start inside a stop condition (e.g. cursor already in a corner).
    let reason = match state.guard.check(start) {
        Verdict::Stop(reason) => reason,
        _ => {
            if plan.press == Press::WholeRun {
                state.whole_run()
            } else {
                state.clicking()
            }
        }
    };
    state.release();
    let elapsed = state.timer.now().duration_since(start);
    RunOutcome { reason, clicks: state.clicks, elapsed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{compile, KeyRepeat, PointsPlan};
    use crate::platform::{Action, InjectError, VirtualTimer};
    use crate::settings::{MouseButton, Settings};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    #[derive(Clone, Debug, PartialEq)]
    enum Ev {
        Down(f64),
        Up(f64),
        Tap(f64),
        Move(f64, i32, i32),
    }

    /// Records what the engine sends, stamped with virtual time.
    struct Recorder {
        clock: Rc<RefCell<VirtualTimer>>,
        log: Rc<RefCell<Vec<Ev>>>,
        fail_after: Option<usize>,
    }

    impl Recorder {
        fn t(&self) -> f64 {
            self.clock.borrow().elapsed().as_secs_f64()
        }
    }

    impl InputInjector for Recorder {
        fn set(&mut self, _action: Action, down: bool) -> Result<(), InjectError> {
            if let Some(n) = self.fail_after {
                if self.log.borrow().len() >= n {
                    return Err(InjectError("blocked".into()));
                }
            }
            let t = self.t();
            self.log.borrow_mut().push(if down { Ev::Down(t) } else { Ev::Up(t) });
            Ok(())
        }
        fn tap(&mut self, _action: Action, count: u32) -> Result<(), InjectError> {
            let t = self.t();
            for _ in 0..count {
                self.log.borrow_mut().push(Ev::Tap(t));
            }
            Ok(())
        }
        fn move_to(&mut self, p: Point) -> Result<(), InjectError> {
            let t = self.t();
            self.log.borrow_mut().push(Ev::Move(t, p.x, p.y));
            Ok(())
        }
    }

    /// Shares the virtual clock with the recorder and optionally oversleeps to
    /// mimic a sloppy OS timer.
    struct SharedTimer {
        clock: Rc<RefCell<VirtualTimer>>,
        oversleep: Duration,
    }

    // The engine requires `Send` timers/injectors; tests are single-threaded.
    unsafe impl Send for SharedTimer {}
    unsafe impl Send for Recorder {}

    impl PreciseTimer for SharedTimer {
        fn now(&self) -> Instant {
            self.clock.borrow().now()
        }
        fn sleep_until(&mut self, deadline: Instant) {
            let mut clock = self.clock.borrow_mut();
            clock.sleep_until(deadline);
            clock.advance(self.oversleep);
        }
    }

    struct StopAt {
        clock: Rc<RefCell<VirtualTimer>>,
        at: Duration,
        reports: Cell<u64>,
    }

    impl Control for StopAt {
        fn stop_requested(&self) -> bool {
            self.clock.borrow().elapsed() >= self.at
        }
        fn report(&self, _clicks: u64, _paused: bool, _point: Option<usize>) {
            self.reports.set(self.reports.get() + 1);
        }
    }

    struct Harness {
        clock: Rc<RefCell<VirtualTimer>>,
        log: Rc<RefCell<Vec<Ev>>>,
    }

    impl Harness {
        fn new() -> Self {
            Self { clock: Rc::new(RefCell::new(VirtualTimer::new())), log: Rc::new(RefCell::new(Vec::new())) }
        }

        fn run_with(&self, plan: &RunPlan, guard: &mut dyn Guard, stop_at: f64, oversleep: Duration) -> RunOutcome {
            let mut io = Recorder { clock: self.clock.clone(), log: self.log.clone(), fail_after: None };
            let mut timer = SharedTimer { clock: self.clock.clone(), oversleep };
            let control =
                StopAt { clock: self.clock.clone(), at: Duration::from_secs_f64(stop_at), reports: Cell::new(0) };
            let mut rng = Rng::seeded(1);
            run(plan, &mut io, &mut timer, guard, &control, &mut rng)
        }

        fn run(&self, plan: &RunPlan, stop_at: f64) -> RunOutcome {
            self.run_with(plan, &mut NoGuard, stop_at, Duration::ZERO)
        }

        fn presses(&self) -> Vec<f64> {
            self.log
                .borrow()
                .iter()
                .filter_map(|e| match e {
                    Ev::Down(t) | Ev::Tap(t) => Some(*t),
                    _ => None,
                })
                .collect()
        }
    }

    fn plan(edit: impl FnOnce(&mut Settings)) -> RunPlan {
        let mut s = Settings::default();
        s.timing.randomize_enabled = false;
        edit(&mut s);
        s.sanitize();
        compile(&s, KeyRepeat::default()).unwrap()
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn fixed_rate_hits_every_deadline_and_holds_for_the_duty() {
        let h = Harness::new();
        let out = h.run(&plan(|_| {}), 1.0);
        assert_eq!(out.reason, StopReason::User);
        let presses = h.presses();
        assert_eq!(presses.len(), 25);
        for (i, t) in presses.iter().enumerate() {
            assert!(approx(*t, i as f64 * 0.04), "press {i} at {t}");
        }
        let log = h.log.borrow();
        assert!(matches!(log[1], Ev::Up(t) if approx(t, 0.018)));
        assert_eq!(out.clicks, 25);
    }

    #[test]
    fn late_wake_ups_do_not_accumulate_drift() {
        let h = Harness::new();
        // Every sleep overshoots by 0.7 ms (a coarse OS timer).
        h.run_with(&plan(|s| s.cadence.rate = 100.0), &mut NoGuard, 10.0, Duration::from_micros(700));
        let presses = h.presses();
        let span = presses.last().unwrap() - presses[0];
        let cps = (presses.len() - 1) as f64 / span;
        assert!((cps - 100.0).abs() / 100.0 < 0.001, "cps {cps}");
        assert!(presses.len() >= 999 && presses.len() <= 1001, "{}", presses.len());
    }

    #[test]
    fn randomized_speed_keeps_the_requested_average() {
        for (rate, pct) in [(10.0, 35.0), (25.0, 35.0), (100.0, 35.0), (25.0, 200.0), (500.0, 50.0)] {
            let h = Harness::new();
            let p = plan(|s| {
                s.cadence.rate = rate;
                s.timing.randomize_enabled = true;
                s.timing.randomize_percent = pct;
            });
            h.run(&p, 10.0);
            let presses = h.presses();
            let span = presses.last().unwrap() - presses[0];
            let cps = (presses.len() - 1) as f64 / span;
            let error = (cps - rate).abs() / rate;
            assert!(error < 0.02, "rate {rate} at {pct}%: measured {cps}");
            // The intervals really vary.
            let gaps: Vec<f64> = presses.windows(2).map(|w| w[1] - w[0]).collect();
            let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
            let sd = (gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64).sqrt();
            assert!(sd / mean > pct / 100.0 * 0.5, "rate {rate} at {pct}%: cv {}", sd / mean);
        }
    }

    #[test]
    fn click_limit_stops_exactly_and_double_clicks_count_twice() {
        let h = Harness::new();
        let out = h.run(
            &plan(|s| {
                s.limits.clicks_enabled = true;
                s.limits.clicks = 7;
            }),
            60.0,
        );
        assert_eq!(out.reason, StopReason::ClickLimit { clicks: 7 });
        assert_eq!(h.presses().len(), 7);

        let h = Harness::new();
        let out = h.run(
            &plan(|s| {
                s.limits.clicks_enabled = true;
                s.limits.clicks = 5;
                s.timing.double_click = true;
            }),
            60.0,
        );
        assert_eq!(out.clicks, 5);
        let presses = h.presses();
        assert_eq!(presses.len(), 5);
        assert!(approx(presses[1] - presses[0], 0.02), "second click of the pair");
    }

    #[test]
    fn time_limit_stops_the_run() {
        let h = Harness::new();
        let out = h.run(
            &plan(|s| {
                s.limits.time_enabled = true;
                s.limits.time = 2.0;
            }),
            60.0,
        );
        assert_eq!(out.reason, StopReason::TimeLimit { seconds: 2.0 });
        assert!(out.elapsed >= Duration::from_secs(2) && out.elapsed < Duration::from_millis(2020));
        assert_eq!(h.presses().len(), 50);
    }

    #[test]
    fn stop_requests_are_seen_quickly_even_with_hour_long_intervals() {
        let h = Harness::new();
        let out = h.run(
            &plan(|s| {
                s.cadence.rate = 1.0;
                s.cadence.unit = crate::settings::RateUnit::Hour;
            }),
            0.5,
        );
        assert_eq!(out.reason, StopReason::User);
        assert!(out.elapsed < Duration::from_millis(511), "{:?}", out.elapsed);
        assert_eq!(h.presses().len(), 1);
    }

    #[test]
    fn a_click_cut_short_by_the_stop_is_counted_and_released() {
        let h = Harness::new();
        // 25 per second held 45 %: pressed at 40 ms, stopped at 45, due up at 58.
        let out = h.run(&plan(|_| {}), 0.045);
        let ups = h.log.borrow().iter().filter(|e| matches!(e, Ev::Up(_))).count();
        assert_eq!((h.presses().len(), ups, out.clicks), (2, 2, 2));
    }

    #[test]
    fn whole_run_hold_presses_once_and_releases_on_stop() {
        let h = Harness::new();
        let out = h.run(&plan(|s| s.timing.duty_mode = crate::settings::DutyMode::Hold), 1.0);
        assert_eq!(out.clicks, 1);
        let log = h.log.borrow();
        assert_eq!(log.len(), 2);
        assert!(matches!(log[0], Ev::Down(t) if t == 0.0));
        assert!(matches!(log[1], Ev::Up(t) if t >= 1.0));
    }

    #[test]
    fn whole_run_keyboard_hold_emulates_auto_repeat() {
        let h = Harness::new();
        let p = plan(|s| {
            s.input.kind = crate::settings::InputKind::Keyboard;
            s.input.key = "KeyW".into();
            s.timing.duty_mode = crate::settings::DutyMode::Hold;
        });
        let out = h.run(&p, 1.0);
        // Press at 0, repeats from 0.5 s every 1/30 s until 1.0 s.
        assert_eq!(out.clicks, 1 + 16);
        let downs = h.presses();
        assert!(approx(downs[1], 0.5));
        assert!(approx(downs[2] - downs[1], 1.0 / 30.0));
    }

    #[test]
    fn zero_length_clicks_use_taps() {
        let h = Harness::new();
        h.run(&plan(|s| s.timing.duty_enabled = false), 0.1);
        assert!(h.log.borrow().iter().all(|e| matches!(e, Ev::Tap(_))));
        assert_eq!(h.presses().len(), 3);
    }

    struct Scripted {
        clock: Rc<RefCell<VirtualTimer>>,
        pause: (f64, f64),
        stop_at: Option<f64>,
    }

    impl Guard for Scripted {
        fn check(&mut self, _now: Instant) -> Verdict {
            let t = self.clock.borrow().elapsed().as_secs_f64();
            if let Some(stop) = self.stop_at {
                if t >= stop {
                    return Verdict::Stop(StopReason::Corner);
                }
            }
            if t >= self.pause.0 && t < self.pause.1 {
                Verdict::Pause
            } else {
                Verdict::Run
            }
        }
    }

    #[test]
    fn pause_skips_clicks_and_restarts_the_schedule_without_a_burst() {
        let h = Harness::new();
        let mut guard = Scripted { clock: h.clock.clone(), pause: (0.1, 0.5), stop_at: None };
        h.run_with(&plan(|_| {}), &mut guard, 1.0, Duration::ZERO);
        let presses = h.presses();
        assert!(presses.iter().all(|t| *t < 0.1 || *t >= 0.5));
        let after: Vec<_> = presses.iter().filter(|t| **t >= 0.5).collect();
        assert!(after.windows(2).all(|w| approx(w[1] - w[0], 0.04)));
        // Never pauses mid-click: every press has its release.
        let log = h.log.borrow();
        let downs = log.iter().filter(|e| matches!(e, Ev::Down(_))).count();
        let ups = log.iter().filter(|e| matches!(e, Ev::Up(_))).count();
        assert_eq!(downs, ups);
    }

    #[test]
    fn guards_stop_the_run_and_refuse_to_start_inside_a_stop_condition() {
        let h = Harness::new();
        let mut guard = Scripted { clock: h.clock.clone(), pause: (9.0, 9.0), stop_at: Some(0.3) };
        let out = h.run_with(&plan(|_| {}), &mut guard, 5.0, Duration::ZERO);
        assert_eq!(out.reason, StopReason::Corner);
        assert!(out.elapsed.as_secs_f64() < 0.32);

        let h = Harness::new();
        let mut guard = Scripted { clock: h.clock.clone(), pause: (9.0, 9.0), stop_at: Some(0.0) };
        let out = h.run_with(&plan(|_| {}), &mut guard, 5.0, Duration::ZERO);
        assert_eq!(out.reason, StopReason::Corner);
        assert!(h.log.borrow().is_empty());
    }

    #[test]
    fn click_points_visit_each_target_in_order_and_can_stop_when_complete() {
        let h = Harness::new();
        let mut p = plan(|s| s.cadence.rate = 100.0);
        p.points = Some(PointsPlan {
            targets: vec![
                Target { at: Point::new(10, 10), clicks: 2, radius: 0 },
                Target { at: Point::new(500, 300), clicks: 1, radius: 0 },
            ],
            stop_when_complete: true,
        });
        let out = h.run(&p, 10.0);
        assert_eq!(out.reason, StopReason::PointsComplete);
        assert_eq!(out.clicks, 3);
        let log = h.log.borrow();
        let moves: Vec<_> =
            log.iter().filter_map(|e| if let Ev::Move(_, x, y) = e { Some((*x, *y)) } else { None }).collect();
        assert_eq!(moves.first(), Some(&(10, 10)));
        assert_eq!(moves.last(), Some(&(500, 300)));
    }

    #[test]
    fn slow_point_runs_travel_smoothly_between_targets() {
        let h = Harness::new();
        let mut p = plan(|s| s.cadence.rate = 5.0);
        p.points = Some(PointsPlan {
            targets: vec![
                Target { at: Point::new(0, 0), clicks: 1, radius: 0 },
                Target { at: Point::new(400, 0), clicks: 1, radius: 0 },
            ],
            stop_when_complete: true,
        });
        h.run(&p, 10.0);
        let log = h.log.borrow();
        let moves: Vec<_> =
            log.iter().filter_map(|e| if let Ev::Move(t, x, _) = e { Some((*t, *x)) } else { None }).collect();
        assert!(moves.len() > 5, "{moves:?}");
        assert!(moves.windows(2).all(|w| w[1].1 >= w[0].1), "monotonic travel: {moves:?}");
        assert_eq!(moves.last().unwrap().1, 400);
        // The second click still lands on schedule.
        let presses = h.presses();
        assert!(approx(presses[1], 0.2));
    }

    #[test]
    fn radius_spreads_clicks_inside_the_circle() {
        let h = Harness::new();
        let mut p = plan(|s| s.cadence.rate = 100.0);
        p.points = Some(PointsPlan {
            targets: vec![Target { at: Point::new(100, 100), clicks: 50, radius: 8 }],
            stop_when_complete: true,
        });
        h.run(&p, 10.0);
        let log = h.log.borrow();
        let moves: Vec<_> =
            log.iter().filter_map(|e| if let Ev::Move(_, x, y) = e { Some((*x, *y)) } else { None }).collect();
        assert!(moves.len() > 20);
        assert!(moves.iter().all(|(x, y)| ((x - 100).pow(2) + (y - 100).pow(2)) <= 81));
    }

    #[test]
    fn injection_failures_end_the_run_and_release_held_input() {
        let h = Harness::new();
        let mut io = Recorder { clock: h.clock.clone(), log: h.log.clone(), fail_after: Some(3) };
        let mut timer = SharedTimer { clock: h.clock.clone(), oversleep: Duration::ZERO };
        let control = StopAt { clock: h.clock.clone(), at: Duration::from_secs(5), reports: Cell::new(0) };
        let out = run(&plan(|_| {}), &mut io, &mut timer, &mut NoGuard, &control, &mut Rng::seeded(3));
        assert_eq!(out.reason, StopReason::InputFailed { detail: "blocked".into() });
    }

    #[test]
    fn falling_far_behind_resynchronizes_instead_of_bursting() {
        struct Freeze {
            clock: Rc<RefCell<VirtualTimer>>,
            done: bool,
        }
        impl Guard for Freeze {
            fn check(&mut self, _now: Instant) -> Verdict {
                let mut clock = self.clock.borrow_mut();
                if !self.done && clock.elapsed() >= Duration::from_millis(100) {
                    self.done = true;
                    clock.advance(Duration::from_secs(2)); // the machine slept
                }
                Verdict::Run
            }
        }
        let h = Harness::new();
        let mut guard = Freeze { clock: h.clock.clone(), done: false };
        h.run_with(&plan(|_| {}), &mut guard, 3.0, Duration::ZERO);
        let presses = h.presses();
        let gaps: Vec<f64> = presses.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|g| *g > 0.039), "no catch-up burst: {gaps:?}");
    }

    #[test]
    fn mouse_button_is_taken_from_the_plan() {
        let p = plan(|s| s.input.button = MouseButton::Right);
        assert_eq!(p.action, Action::Mouse(MouseButton::Right));
    }
}
