//! Global hotkeys and start zones.
//!
//! The OS listener calls our sink on its own thread (on Windows inside a
//! low-level hook, which must return within milliseconds), so the sink only
//! updates the dispatcher and posts commands to a worker thread.

use crate::runner::{self, Origin};
use crate::state::{lock, Shared};
use clicker_core::failsafe::start_zone_at;
use clicker_core::hotkey::{Commands, DispatchContext, Dispatcher};
use clicker_core::keys::Key;
use clicker_core::platform::{ListenerEvent, Rect};
use clicker_core::settings::HotkeySettings;
use clicker_core::StopReason;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tauri::Emitter;

const ZONE_POLL: Duration = Duration::from_millis(40);
const ZONE_IDLE_POLL: Duration = Duration::from_millis(300);

enum Work {
    Commands(Commands),
    Capture(Key, bool),
}

pub struct InputState {
    dispatcher: Mutex<Dispatcher>,
    /// The UI is recording a binding or the picker overlay is open.
    pub capturing: AtomicBool,
    /// Main window bounds in the platform's cursor coordinates.
    pub main_rect: Mutex<Option<Rect>>,
    worker: Mutex<Option<Sender<Work>>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Captured {
    key: &'static str,
    down: bool,
}

impl InputState {
    pub fn new(settings: &HotkeySettings) -> Self {
        Self {
            dispatcher: Mutex::new(Dispatcher::new(settings)),
            capturing: AtomicBool::new(false),
            main_rect: Mutex::new(None),
            worker: Mutex::new(None),
        }
    }

    pub fn configure(&self, settings: &HotkeySettings) {
        lock(&self.dispatcher).configure(settings);
    }

    pub fn master_enabled(&self) -> bool {
        lock(&self.dispatcher).master_enabled()
    }
}

/// Watches mouse buttons only while a binding uses one or is being recorded.
pub fn sync_mouse(core: &Shared) {
    let needed = core.input.capturing.load(Ordering::SeqCst) || lock(&core.input.dispatcher).needs_mouse();
    lock(&core.listener).watch_mouse(needed);
}

pub fn set_capturing(core: &Shared, capturing: bool) {
    core.input.capturing.store(capturing, Ordering::SeqCst);
    sync_mouse(core);
}

fn pointer_over_app(core: &Shared) -> bool {
    let Some(rect) = *lock(&core.input.main_rect) else { return false };
    core.cursor.cursor().is_some_and(|p| rect.contains(p))
}

/// Starts the worker and the OS listener. Errors are kept for the UI.
pub fn start(core: &Shared) {
    let (tx, rx) = mpsc::channel::<Work>();
    *lock(&core.input.worker) = Some(tx.clone());
    let worker_core = core.clone();
    std::thread::Builder::new()
        .name("hotkey-worker".into())
        .spawn(move || {
            for work in rx {
                handle(&worker_core, work);
            }
        })
        .expect("cannot start the hotkey worker");

    let sink_core = core.clone();
    let sink = Box::new(move |event: ListenerEvent| {
        let core = &sink_core;
        let commands = match event {
            ListenerEvent::Input(event) => {
                let capturing = core.input.capturing.load(Ordering::Relaxed);
                if capturing && !event.own && !event.synthetic {
                    let _ = tx.send(Work::Capture(event.key, event.down));
                }
                let ctx =
                    DispatchContext { capturing, pointer_over_app: event.key.is_mouse() && pointer_over_app(core) };
                lock(&core.input.dispatcher).handle(event, ctx)
            }
            ListenerEvent::Resync => lock(&core.input.dispatcher).resync(),
        };
        if commands.has(Commands::TASK_SWITCHER) {
            core.task_switch.store(true, Ordering::Relaxed);
        }
        if !commands.is_empty() {
            let _ = tx.send(Work::Commands(commands));
        }
    });
    sync_mouse(core);
    let result = lock(&core.listener).start(sink);
    match result {
        Ok(()) => *lock(&core.listener_error) = None,
        Err(e) => {
            log::warn!("global hotkeys unavailable: {e}");
            *lock(&core.listener_error) = Some(e.to_string());
        }
    }
}

/// Tries the OS listener again (after a permission was granted).
pub fn restart_listener(core: &Shared) {
    lock(&core.listener).stop();
    start(core);
}

fn handle(core: &Shared, work: Work) {
    match work {
        Work::Capture(key, down) => {
            let _ = core.handle.emit("capture-input", Captured { key: key.code(), down });
        }
        Work::Commands(c) => {
            if c.has(Commands::MASTER_OFF) {
                core.runner.stop(Some(StopReason::MasterSwitchOff));
                let _ = core.handle.emit("master-changed", false);
            }
            if c.has(Commands::MASTER_ON) {
                let _ = core.handle.emit("master-changed", true);
            }
            let result = if c.has(Commands::TOGGLE) {
                runner::toggle(core, Origin::Hotkey)
            } else if c.has(Commands::START) {
                runner::start(core, Origin::Hotkey)
            } else {
                Ok(())
            };
            if c.has(Commands::STOP) {
                core.runner.stop(None);
            }
            if let Err(e) = result {
                let _ = core.handle.emit("run-error", e);
            }
        }
    }
}

/// Refreshes the start zones after a settings change.
pub fn refresh_start_zones(core: &Shared) {
    let settings = core.store.settings();
    let zones = clicker_core::failsafe::FailsafeConfig::from_settings(&settings)
        .zones
        .into_iter()
        .filter(|z| z.action == clicker_core::settings::ZoneAction::Start)
        .collect();
    *lock(&core.start_zones) = zones;
}

/// Starts a run when the cursor enters a start zone (once per entry).
pub fn spawn_zone_watcher(core: Shared) {
    let _ = std::thread::Builder::new().name("start-zones".into()).spawn(move || {
        let mut inside: Option<String> = None;
        loop {
            if core.quitting.load(Ordering::Relaxed) {
                return;
            }
            let zones = lock(&core.start_zones).clone();
            if zones.is_empty() || !lock(&core.capabilities).cursor_position {
                inside = None;
                std::thread::sleep(ZONE_IDLE_POLL);
                continue;
            }
            std::thread::sleep(ZONE_POLL);
            let Some(p) = core.cursor.cursor() else { continue };
            let now = start_zone_at(p, &zones).cloned();
            let entered = match (&now, &inside) {
                (Some(_), None) => true,
                (Some(zone), Some(name)) => zone.name != *name,
                _ => false,
            };
            if let (true, Some(zone)) = (entered, &now) {
                if !core.runner.is_running() && core.input.master_enabled() {
                    if let Err(e) = runner::start(&core, Origin::StartZone(zone.clone())) {
                        let _ = core.handle.emit("run-error", e);
                    }
                }
            }
            inside = now.map(|z| z.name);
        }
    });
}
