//! The click thread: one run at a time, started and stopped from any thread.
//! Progress goes to the UI at most ten times a second.

use crate::state::{lock, Shared};
use crate::{tray, views};
use clicker_core::cadence;
use clicker_core::engine::{self, Control, RunOutcome};
use clicker_core::failsafe::{FailsafeConfig, Failsafes, ZoneRect};
use clicker_core::plan::compile;
use clicker_core::rng::Rng;
use clicker_core::stats::Session;
use clicker_core::StopReason;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::Emitter;

const STATUS_PERIOD: Duration = Duration::from_millis(100);
const NO_POINT: usize = usize::MAX;

#[derive(Clone, Debug)]
pub enum Origin {
    Ui,
    Hotkey,
    Tray,
    StartZone(ZoneRect),
}

impl Origin {
    fn label(&self) -> &'static str {
        match self {
            Origin::Ui => "ui",
            Origin::Hotkey => "hotkey",
            Origin::Tray => "tray",
            Origin::StartZone(_) => "startZone",
        }
    }
}

/// Values the click thread updates after every cycle (atomics only).
#[derive(Default)]
struct Live {
    running: AtomicBool,
    clicks: AtomicU64,
    paused: AtomicBool,
    point: AtomicUsize,
}

#[derive(Default)]
pub struct Runner {
    live: Arc<Live>,
    stop: Arc<AtomicBool>,
    pending_reason: Mutex<Option<StopReason>>,
    thread: Mutex<Option<JoinHandle<()>>>,
    started: Mutex<Option<(Instant, &'static str, Option<String>)>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunState {
    pub running: bool,
    pub origin: Option<&'static str>,
    pub zone: Option<String>,
    pub clicks: u64,
    pub elapsed: f64,
    pub paused: bool,
    pub point: Option<usize>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Stopped {
    reason: StopReason,
    message: String,
    clicks: u64,
    elapsed: f64,
    cps: f64,
}

struct RunControl {
    live: Arc<Live>,
    stop: Arc<AtomicBool>,
}

impl Control for RunControl {
    fn stop_requested(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn report(&self, clicks: u64, paused: bool, point: Option<usize>) {
        self.live.clicks.store(clicks, Ordering::Relaxed);
        self.live.paused.store(paused, Ordering::Relaxed);
        self.live.point.store(point.unwrap_or(NO_POINT), Ordering::Relaxed);
    }
}

impl Runner {
    pub fn is_running(&self) -> bool {
        self.live.running.load(Ordering::SeqCst)
    }

    pub fn state(&self) -> RunState {
        let started = lock(&self.started).clone();
        let running = self.is_running();
        let point = self.live.point.load(Ordering::Relaxed);
        RunState {
            running,
            origin: started.as_ref().filter(|_| running).map(|s| s.1),
            zone: started.as_ref().filter(|_| running).and_then(|s| s.2.clone()),
            clicks: self.live.clicks.load(Ordering::Relaxed),
            elapsed: started.filter(|_| running).map_or(0.0, |s| s.0.elapsed().as_secs_f64()),
            paused: self.live.paused.load(Ordering::Relaxed),
            point: (point != NO_POINT).then_some(point),
        }
    }

    /// Asks the current run to end; `reason` replaces the plain "stopped by you".
    pub fn stop(&self, reason: Option<StopReason>) {
        if !self.is_running() {
            return;
        }
        if let Some(reason) = reason {
            *lock(&self.pending_reason) = Some(reason);
        }
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Stops and waits for the click thread to release every key (on quit).
    pub fn stop_and_wait(&self, reason: StopReason, timeout: Duration) {
        self.stop(Some(reason));
        let deadline = Instant::now() + timeout;
        while self.is_running() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

pub fn start(core: &Shared, origin: Origin) -> Result<(), String> {
    let runner = &core.runner;
    let mut slot = lock(&runner.thread);
    if runner.is_running() {
        return Ok(());
    }
    if let Some(previous) = slot.take() {
        let _ = previous.join();
    }
    let missing = clicker_platform::missing_permissions();
    if !missing.is_empty() {
        lock(&core.capabilities).missing_permissions = missing;
        let _ = core.handle.emit("permissions-missing", ());
        return Err("permissions".into());
    }
    let settings = core.store.settings();
    let plan = compile(&settings, clicker_platform::key_repeat()).map_err(|e| e.to_string())?;
    let mut config = FailsafeConfig::from_settings(&settings);
    let zone_name = match &origin {
        Origin::StartZone(zone) => {
            config.start_zone = Some(zone.clone());
            Some(zone.name.clone())
        }
        _ => None,
    };
    let monitors = core.screens.monitors();

    if settings.behavior.elevation_notice && lock(&core.capabilities).elevation {
        if let Some(app) = core.foreground.foreground().filter(|a| a.elevated) {
            let _ = core.handle.emit("elevation-needed", app.name);
        }
    }

    runner.stop.store(false, Ordering::SeqCst);
    *lock(&runner.pending_reason) = None;
    runner.live.clicks.store(0, Ordering::Relaxed);
    runner.live.paused.store(false, Ordering::Relaxed);
    runner.live.point.store(NO_POINT, Ordering::Relaxed);
    runner.live.running.store(true, Ordering::SeqCst);
    *lock(&runner.started) = Some((Instant::now(), origin.label(), zone_name));
    log::info!("run started ({}) at {:.3} cycles/s", origin.label(), cadence::cycles_per_second(&settings.cadence));

    let thread_core = core.clone();
    let requested_cps = cadence::cycles_per_second(&settings.cadence);
    let handle = std::thread::Builder::new()
        .name("clicker".into())
        .spawn(move || {
            let _priority = clicker_platform::ClickPriority::enter();
            let core = thread_core;
            let control = RunControl { live: core.runner.live.clone(), stop: core.runner.stop.clone() };
            let outcome = {
                let mut injector = lock(&core.injector);
                let mut timer = clicker_platform::new_timer();
                let mut guard =
                    Failsafes::new(config, monitors, &*core.cursor, &*core.foreground, core.task_switch.clone());
                engine::run(&plan, &mut **injector, timer.as_mut(), &mut guard, &control, &mut Rng::from_entropy())
            };
            finish(&core, outcome, requested_cps);
        })
        .map_err(|e| {
            runner.live.running.store(false, Ordering::SeqCst);
            e.to_string()
        })?;
    *slot = Some(handle);
    drop(slot);

    spawn_status_ticker(core.clone());
    let _ = core.handle.emit("run-state", core.runner.state());
    tray::refresh(core);
    views::sync_indicator(core);
    Ok(())
}

pub fn toggle(core: &Shared, origin: Origin) -> Result<(), String> {
    if core.runner.is_running() {
        core.runner.stop(None);
        Ok(())
    } else {
        start(core, origin)
    }
}

fn spawn_status_ticker(core: Shared) {
    let _ = std::thread::Builder::new().name("run-status".into()).spawn(move || {
        while core.runner.is_running() {
            std::thread::sleep(STATUS_PERIOD);
            if core.runner.is_running() {
                let _ = core.handle.emit("run-status", core.runner.state());
            }
        }
    });
}

fn finish(core: &Shared, outcome: RunOutcome, requested_cps: f64) {
    let runner = &core.runner;
    let reason = match lock(&runner.pending_reason).take() {
        Some(pending) if outcome.reason.is_user() => pending,
        _ => outcome.reason,
    };
    let elapsed = outcome.elapsed.as_secs_f64();
    runner.live.running.store(false, Ordering::SeqCst);
    *lock(&runner.started) = None;

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let kind = serde_json::to_value(&reason)
        .ok()
        .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_string))
        .unwrap_or_default();
    let session = Session {
        started: (now - elapsed) as i64,
        seconds: elapsed,
        clicks: outcome.clicks,
        requested_cps,
        stop_reason: kind,
    };
    let recorded = core.store.update_stats(|s| s.record(session, clicker_platform::utc_offset_secs()));
    log::info!("run ended after {:.2}s, {} clicks: {}", elapsed, outcome.clicks, reason.describe());

    let stopped = Stopped {
        message: reason.describe(),
        reason,
        clicks: outcome.clicks,
        elapsed,
        cps: if elapsed > 0.0 { outcome.clicks as f64 / elapsed } else { 0.0 },
    };
    let _ = core.handle.emit("run-stopped", stopped);
    let _ = core.handle.emit("run-state", runner.state());
    if recorded {
        let _ = core.handle.emit("stats-changed", ());
    }
    tray::refresh(core);
    views::sync_indicator(core);
}
