//! Everything the app shares between threads, in one place.

use crate::fit::Home;
use crate::input::InputState;
use crate::runner::Runner;
use crate::store::Store;
use crate::tray::TrayState;
use clicker_core::failsafe::ZoneRect;
use clicker_core::platform::{CursorInfo, ForegroundProcess, HotkeyListener, ScreenInfo};
use clicker_platform::{Capabilities, SharedInjector};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::AppHandle;

pub struct Core {
    pub handle: AppHandle,
    pub store: Arc<Store>,
    pub injector: SharedInjector,
    pub cursor: Arc<dyn CursorInfo>,
    pub screens: Arc<dyn ScreenInfo>,
    pub foreground: Arc<dyn ForegroundProcess>,
    pub capabilities: Mutex<Capabilities>,
    pub listener: Mutex<Box<dyn HotkeyListener>>,
    /// Why global hotkeys are unavailable, if they are.
    pub listener_error: Mutex<Option<String>>,
    pub runner: Runner,
    pub input: InputState,
    /// Raised by the hotkey thread on Alt+Tab / Cmd+Tab, read by the run guard.
    pub task_switch: Arc<AtomicBool>,
    /// Enabled start zones, refreshed when settings change.
    pub start_zones: Mutex<Vec<ZoneRect>>,
    pub tray: TrayState,
    pub log_file: PathBuf,
    pub quitting: AtomicBool,
    /// The settings file did not exist: show the welcome screen.
    pub first_run: bool,
    /// Page asked for on the command line (`--page`).
    pub start_page: Option<String>,
    /// The settings file was unreadable and was replaced by defaults.
    pub recovered: bool,
    /// Start in the tray instead of showing the window.
    pub start_hidden: AtomicBool,
    pub ui_ready: AtomicBool,
    pub home: Home,
}

/// Locks a mutex, recovering the data if a panicking thread poisoned it.
pub fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub type Shared = Arc<Core>;
