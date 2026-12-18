//! One implementation of the clicker's platform traits per operating system.
//!
//! * Windows: `SendInput`, low-level keyboard and mouse hooks, high-resolution
//!   waitable timers.
//! * macOS: `CGEventPost`, a listen-only `CGEventTap`, `mach_wait_until`, the
//!   Accessibility and Input Monitoring permissions.
//! * Linux X11: XTest injection, XInput2 raw events.
//! * Linux Wayland: a `uinput` virtual device and `evdev` listening, with the
//!   udev rule shipped in `packaging/linux`.
//!
//! Callers get a [`Platform`] with trait objects and a [`Capabilities`] report
//! that the UI shows when an OS cannot provide a feature.

use clicker_core::plan::KeyRepeat;
use clicker_core::platform::{CursorInfo, ForegroundProcess, HotkeyListener, InputInjector, PreciseTimer, ScreenInfo};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

pub mod bench;
pub mod paths;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

/// Marker placed on every event this app injects, so its own listener can
/// tell them apart from real input.
pub const OWN_INPUT_TAG: usize = 0x5243_4C4B; // "RCLK"

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    /// macOS: post events (System Settings › Privacy › Accessibility).
    Accessibility,
    /// macOS: observe the keyboard (System Settings › Privacy › Input Monitoring).
    InputMonitoring,
    /// Linux Wayland: read/write /dev/uinput and /dev/input/event*.
    InputDevices,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    /// "windows", "macos", "x11" or "wayland".
    pub backend: &'static str,
    pub os: &'static str,
    pub cursor_position: bool,
    pub foreground_app: bool,
    pub elevation: bool,
    pub hide_from_capture: bool,
    pub tinted_app_icon: bool,
    /// Permissions still missing; the UI shows a help screen for each.
    pub missing_permissions: Vec<Permission>,
    /// Short English notes on what this OS cannot do (translated in the UI by key).
    pub limitations: Vec<&'static str>,
}

pub type SharedInjector = Arc<Mutex<Box<dyn InputInjector>>>;

pub struct Platform {
    /// Shared by the engine thread (one run at a time) and the picker tools.
    pub injector: SharedInjector,
    pub listener: Box<dyn HotkeyListener>,
    pub cursor: Arc<dyn CursorInfo>,
    pub screens: Arc<dyn ScreenInfo>,
    pub foreground: Arc<dyn ForegroundProcess>,
    pub capabilities: Capabilities,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PlatformError(pub String);

impl Platform {
    pub fn new() -> Result<Platform, PlatformError> {
        os::create()
    }
}

/// A fresh high-precision timer for one engine run.
pub fn new_timer() -> Box<dyn PreciseTimer> {
    os::new_timer()
}

/// The OS keyboard auto-repeat delay and rate.
pub fn key_repeat() -> KeyRepeat {
    os::key_repeat()
}

/// Seconds east of UTC right now.
pub fn utc_offset_secs() -> i32 {
    os::utc_offset_secs()
}

/// Held by the click thread for as long as it needs to be on time.
pub use os::ClickPriority;

/// CPU time used by the calling thread so far.
pub fn thread_cpu_time() -> std::time::Duration {
    os::thread_cpu_time()
}

/// Names of the apps running in this session, sorted, for the app filter.
pub fn running_apps() -> Vec<String> {
    os::running_apps()
}

/// Re-checks permissions (they can be granted while the app runs).
pub fn missing_permissions() -> Vec<Permission> {
    os::missing_permissions()
}

/// Asks the OS to show its permission prompt or settings page.
pub fn request_permission(permission: Permission) {
    os::request_permission(permission)
}

pub mod autostart {
    //! Launch at login: Run key on Windows, LaunchAgent on macOS, XDG autostart
    //! entry on Linux.
    pub fn set(app_name: &str, enabled: bool) -> std::io::Result<()> {
        super::os::autostart_set(app_name, enabled)
    }

    pub fn get(app_name: &str) -> bool {
        super::os::autostart_get(app_name)
    }
}

/// macOS: replaces the Dock icon while the app runs (`None` restores the
/// bundle's icon). Must be called on the main thread. Elsewhere the window
/// icon plays that role, so this does nothing and returns false.
pub fn set_dock_icon_png(png: Option<&[u8]>) -> bool {
    #[cfg(target_os = "macos")]
    {
        os::set_dock_icon_png(png)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = png;
        false
    }
}

pub mod elevation {
    //! Windows UIPI: a non-elevated process cannot send input to an elevated
    //! window. Other systems have no equivalent, so these are no-ops there.
    pub fn is_elevated() -> bool {
        super::os::is_elevated()
    }

    /// Starts this executable again with admin rights. The caller exits.
    pub fn relaunch_elevated(args: &str) -> std::io::Result<()> {
        super::os::relaunch_elevated(args)
    }
}
