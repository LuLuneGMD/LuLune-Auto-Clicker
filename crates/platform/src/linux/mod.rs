//! Linux backend: X11 when the session is X11, uinput/evdev on Wayland.

mod keymap;
mod wayland;
mod x11;

use crate::{Capabilities, Permission, Platform, PlatformError};
use clicker_core::plan::KeyRepeat;
use clicker_core::platform::{CursorInfo, ForegroundProcess, PreciseTimer, ScreenInfo};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").map(|t| t.eq_ignore_ascii_case("wayland")).unwrap_or(false)
}

pub fn create() -> Result<Platform, PlatformError> {
    if is_wayland() {
        return create_wayland();
    }
    let x = x11::shared().map_err(|e| PlatformError(format!("cannot open the X11 display: {e}")))?;
    Ok(Platform {
        injector: Arc::new(Mutex::new(Box::new(x11::X11Injector::new(x.clone())))),
        listener: Box::new(x11::X11Listener::new()),
        cursor: x.clone(),
        screens: x.clone(),
        foreground: x,
        capabilities: Capabilities {
            backend: "x11",
            os: "linux",
            cursor_position: true,
            foreground_app: true,
            elevation: false,
            hide_from_capture: false,
            tinted_app_icon: true,
            missing_permissions: Vec::new(),
            limitations: vec!["linux.noCaptureHiding", "x11.syntheticUntagged"],
        },
    })
}

/// A stand-in injector used until the input permission is granted, so the
/// rest of the app keeps working and can explain what is missing.
struct NoInjector;

impl clicker_core::platform::InputInjector for NoInjector {
    fn set(&mut self, _a: clicker_core::platform::Action, _d: bool) -> Result<(), clicker_core::platform::InjectError> {
        Err(clicker_core::platform::InjectError("no access to /dev/uinput: install the udev rule".into()))
    }
    fn move_to(&mut self, _p: clicker_core::platform::Point) -> Result<(), clicker_core::platform::InjectError> {
        Err(clicker_core::platform::InjectError("no access to /dev/uinput: install the udev rule".into()))
    }
}

fn create_wayland() -> Result<Platform, PlatformError> {
    let compositor = wayland::Compositor::detect();
    match &compositor {
        Some(c) => log::info!("Wayland session, {} IPC available", c.name()),
        None => log::info!("Wayland session without a known compositor IPC"),
    }
    let injector: Box<dyn clicker_core::platform::InputInjector> =
        match wayland::UinputInjector::new(compositor.clone()) {
            Ok(i) => Box::new(i),
            Err(e) => {
                log::warn!("uinput unavailable: {e}");
                Box::new(NoInjector)
            }
        };
    // XWayland still reports the monitor layout when it is running.
    let xwayland = x11::shared().ok();
    let (cursor, screens, foreground): (Arc<dyn CursorInfo>, Arc<dyn ScreenInfo>, Arc<dyn ForegroundProcess>) =
        match &compositor {
            Some(c) => {
                let c = Arc::new(c.clone());
                (c.clone(), c.clone(), c)
            }
            None => {
                let screens: Arc<dyn ScreenInfo> = match &xwayland {
                    Some(x) => x.clone(),
                    None => Arc::new(wayland::Unknown),
                };
                (Arc::new(wayland::Unknown), screens, Arc::new(wayland::Unknown))
            }
        };
    let cursor_known = matches!(compositor, Some(wayland::Compositor::Hyprland(_)));
    let foreground_known = compositor.is_some();
    let mut limitations = vec!["linux.noCaptureHiding"];
    if !cursor_known {
        limitations.push("wayland.noCursor");
    }
    if !foreground_known {
        limitations.push("wayland.noForeground");
    }
    Ok(Platform {
        injector: Arc::new(Mutex::new(injector)),
        listener: Box::new(wayland::EvdevListener::new()),
        cursor,
        screens,
        foreground,
        capabilities: Capabilities {
            backend: "wayland",
            os: "linux",
            cursor_position: cursor_known,
            foreground_app: foreground_known,
            elevation: false,
            hide_from_capture: false,
            tinted_app_icon: true,
            missing_permissions: missing_permissions(),
            limitations,
        },
    })
}

// -- timer -------------------------------------------------------------------

/// `clock_nanosleep` on CLOCK_MONOTONIC with an absolute deadline: no drift
/// from the sleep call itself and ~50 µs typical wake-up latency.
struct NanoTimer {
    base_instant: Instant,
    base_mono: libc::timespec,
}

fn monotonic() -> libc::timespec {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts
}

impl clicker_core::platform::PreciseTimer for NanoTimer {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep_until(&mut self, deadline: Instant) {
        let offset = deadline.saturating_duration_since(self.base_instant);
        let total = self.base_mono.tv_nsec as u128 + offset.as_nanos();
        let target = libc::timespec {
            tv_sec: self.base_mono.tv_sec + (total / 1_000_000_000) as libc::time_t,
            tv_nsec: (total % 1_000_000_000) as _,
        };
        while Instant::now() < deadline {
            let rc = unsafe {
                libc::clock_nanosleep(libc::CLOCK_MONOTONIC, libc::TIMER_ABSTIME, &target, std::ptr::null_mut())
            };
            if rc != libc::EINTR {
                break;
            }
        }
    }
}

pub fn new_timer() -> Box<dyn PreciseTimer> {
    Box::new(NanoTimer { base_instant: Instant::now(), base_mono: monotonic() })
}

// -- misc ----------------------------------------------------------------------

pub fn key_repeat() -> KeyRepeat {
    // Desktop environments keep their own values (GNOME: org.gnome.desktop.peripherals.keyboard);
    // the X server's AutoRepeat defaults (660 ms, 25 Hz) are a sensible middle ground.
    KeyRepeat { delay: 0.5, period: 1.0 / 30.0 }
}

pub fn utc_offset_secs() -> i32 {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm.tm_gmtoff as i32
    }
}

/// Raises the calling thread's scheduling priority.
#[must_use]
pub struct ClickPriority;

impl ClickPriority {
    pub fn enter() -> Self {
        // Lowering the nice value needs privileges; ask for it and ignore refusal.
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, 0, -5);
        }
        Self
    }
}

pub fn thread_cpu_time() -> Duration {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}

pub fn missing_permissions() -> Vec<Permission> {
    if is_wayland() && !(wayland::uinput_writable() && wayland::input_devices_readable()) {
        vec![Permission::InputDevices]
    } else {
        Vec::new()
    }
}

pub fn request_permission(_permission: Permission) {
    // Installing a udev rule needs root: the UI shows the command to run
    // (`pkexec` prompt) instead of doing it silently.
}

fn autostart_file(app_name: &str) -> std::path::PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    config.join("autostart").join(format!("{}.desktop", crate::paths::slug(app_name)))
}

pub fn autostart_set(app_name: &str, enabled: bool) -> std::io::Result<()> {
    let file = autostart_file(app_name);
    if !enabled {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    // An AppImage must be started through the image, not its mount point.
    let exe = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from).unwrap_or(std::env::current_exe()?);
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={app_name}\nExec=\"{}\" --autostart\nIcon={}\nX-GNOME-Autostart-enabled=true\nTerminal=false\n",
        exe.display(),
        crate::paths::slug(app_name)
    );
    crate::paths::write_atomic(&file, text.as_bytes())
}

pub fn autostart_get(app_name: &str) -> bool {
    autostart_file(app_name).exists()
}

/// Names of the programs that run in this session (from /proc), for the app filter.
pub fn running_apps() -> Vec<String> {
    let uid = unsafe { libc::getuid() };
    let mut names: Vec<String> = std::fs::read_dir("/proc")
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()))
                .filter(|pid| {
                    use std::os::unix::fs::MetadataExt;
                    std::fs::metadata(format!("/proc/{pid}")).map(|m| m.uid() == uid).unwrap_or(false)
                })
                // Only processes with a display connection are apps a user sees.
                .filter(|pid| {
                    std::fs::read(format!("/proc/{pid}/environ"))
                        .map(|env| {
                            env.split(|b| *b == 0)
                                .any(|v| v.starts_with(b"DISPLAY=") || v.starts_with(b"WAYLAND_DISPLAY="))
                        })
                        .unwrap_or(false)
                })
                .filter_map(x11::process_name)
                .collect()
        })
        .unwrap_or_default();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

pub fn is_elevated() -> bool {
    false
}

pub fn relaunch_elevated(_args: &str) -> std::io::Result<()> {
    Err(std::io::Error::other("not needed on Linux"))
}
