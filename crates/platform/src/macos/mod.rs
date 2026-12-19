//! macOS backend.

mod keymap;
mod tap;

use crate::{Capabilities, Permission, Platform, PlatformError, OWN_INPUT_TAG};
use clicker_core::keys::Key;
use clicker_core::plan::KeyRepeat;
use clicker_core::platform::{
    Action, CursorInfo, ForegroundApp, ForegroundProcess, InjectError, InputInjector, Point, PreciseTimer, Rect,
    ScreenInfo,
};
use clicker_core::settings::MouseButton;
use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::display::CGDisplay;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, EventField};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGPoint;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(options: core_foundation::dictionary::CFDictionaryRef) -> bool;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    fn CGPreflightPostEventAccess() -> bool;
}

#[repr(C)]
struct TimebaseInfo {
    numer: u32,
    denom: u32,
}

extern "C" {
    fn mach_absolute_time() -> u64;
    fn mach_wait_until(deadline: u64) -> i32;
    fn mach_timebase_info(info: *mut TimebaseInfo) -> i32;
    fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
}

const QOS_CLASS_USER_INTERACTIVE: u32 = 0x21;
/// Events closer than this (and within a few points) count as a multi-click.
const MULTI_CLICK_TIME: Duration = Duration::from_millis(500);

fn source() -> Result<CGEventSource, InjectError> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| InjectError("cannot create an event source".into()))
}

fn current_location() -> Option<CGPoint> {
    CGEvent::new(CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?).ok().map(|e| e.location())
}

struct Injector {
    held: Vec<Action>,
    last_press: Option<(MouseButton, Instant, CGPoint, i64)>,
}

fn mouse_types(button: MouseButton) -> (CGEventType, CGEventType, CGMouseButton) {
    match button {
        MouseButton::Left => (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp, CGMouseButton::Left),
        MouseButton::Right => (CGEventType::RightMouseDown, CGEventType::RightMouseUp, CGMouseButton::Right),
        MouseButton::Middle => (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp, CGMouseButton::Center),
    }
}

impl Injector {
    fn post_mouse(&mut self, button: MouseButton, down: bool) -> Result<(), InjectError> {
        let at = current_location().unwrap_or(CGPoint::new(0.0, 0.0));
        let (down_type, up_type, cg_button) = mouse_types(button);
        // macOS apps count clicks from the click-state field, not from timing.
        let click_state = if down {
            let state = match self.last_press {
                Some((b, t, p, n))
                    if b == button
                        && t.elapsed() < MULTI_CLICK_TIME
                        && (p.x - at.x).abs() < 4.0
                        && (p.y - at.y).abs() < 4.0 =>
                {
                    n + 1
                }
                _ => 1,
            };
            self.last_press = Some((button, Instant::now(), at, state));
            state
        } else {
            self.last_press.map(|(_, _, _, n)| n).unwrap_or(1)
        };
        let event = CGEvent::new_mouse_event(source()?, if down { down_type } else { up_type }, at, cg_button)
            .map_err(|_| InjectError("cannot create a mouse event".into()))?;
        // New events carry the keys held down. Control, often part of the
        // hotkey, would turn a left click into a right click.
        event.set_flags(event.get_flags() - CGEventFlags::CGEventFlagControl);
        event.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, click_state);
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, OWN_INPUT_TAG as i64);
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn post_key(&self, key: Key, down: bool, flags: CGEventFlags) -> Result<(), InjectError> {
        let code =
            keymap::key_code(key).ok_or_else(|| InjectError(format!("{key} does not exist on a Mac keyboard")))?;
        let event = CGEvent::new_keyboard_event(source()?, code, down)
            .map_err(|_| InjectError("cannot create a key event".into()))?;
        event.set_flags(flags);
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, OWN_INPUT_TAG as i64);
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn post(&mut self, action: Action, down: bool) -> Result<(), InjectError> {
        match action {
            Action::Mouse(button) => self.post_mouse(button, down),
            Action::Key { key, shift } => {
                let flags = if shift { CGEventFlags::CGEventFlagShift } else { CGEventFlags::CGEventFlagNull };
                if shift && down {
                    self.post_key(Key::ShiftLeft, true, flags)?;
                }
                self.post_key(key, down, flags)?;
                if shift && !down {
                    self.post_key(Key::ShiftLeft, false, CGEventFlags::CGEventFlagNull)?;
                }
                Ok(())
            }
        }
    }
}

impl InputInjector for Injector {
    fn set(&mut self, action: Action, down: bool) -> Result<(), InjectError> {
        if !unsafe { CGPreflightPostEventAccess() } {
            return Err(InjectError("Accessibility permission is missing".into()));
        }
        self.post(action, down)?;
        if down {
            if !self.held.contains(&action) {
                self.held.push(action);
            }
        } else {
            self.held.retain(|a| *a != action);
        }
        Ok(())
    }

    fn move_to(&mut self, p: Point) -> Result<(), InjectError> {
        let event = CGEvent::new_mouse_event(
            source()?,
            CGEventType::MouseMoved,
            CGPoint::new(f64::from(p.x), f64::from(p.y)),
            CGMouseButton::Left,
        )
        .map_err(|_| InjectError("cannot create a move event".into()))?;
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, OWN_INPUT_TAG as i64);
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn release_all(&mut self) {
        for action in std::mem::take(&mut self.held) {
            let _ = self.post(action, false);
        }
    }
}

// -- timer -------------------------------------------------------------------

struct MachTimer {
    numer: u64,
    denom: u64,
}

impl PreciseTimer for MachTimer {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep_until(&mut self, deadline: Instant) {
        let now = Instant::now();
        if deadline <= now {
            return;
        }
        let nanos = (deadline - now).as_nanos() as u64;
        let ticks = nanos.saturating_mul(self.denom) / self.numer.max(1);
        unsafe {
            mach_wait_until(mach_absolute_time() + ticks);
        }
    }
}

/// Nanoseconds per tick of the Mach clock, as a fraction.
fn timebase() -> (u64, u64) {
    let mut info = TimebaseInfo { numer: 1, denom: 1 };
    unsafe { mach_timebase_info(&mut info) };
    (u64::from(info.numer), u64::from(info.denom))
}

pub fn new_timer() -> Box<dyn PreciseTimer> {
    let (numer, denom) = timebase();
    Box::new(MachTimer { numer, denom })
}

// -- cursor, screens, foreground ---------------------------------------------

struct System;

impl CursorInfo for System {
    fn cursor(&self) -> Option<Point> {
        current_location().map(|p| Point::new(p.x.round() as i32, p.y.round() as i32))
    }
}

impl ScreenInfo for System {
    fn monitors(&self) -> Vec<Rect> {
        CGDisplay::active_displays()
            .map(|ids| {
                ids.into_iter()
                    .map(|id| {
                        let b = CGDisplay::new(id).bounds();
                        Rect::new(b.origin.x as i32, b.origin.y as i32, b.size.width as i32, b.size.height as i32)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl ForegroundProcess for System {
    #[allow(unused_unsafe)]
    fn foreground(&self) -> Option<ForegroundApp> {
        use objc2_app_kit::NSWorkspace;
        // Polled for the whole run: free the temporary objects each time.
        objc2::rc::autoreleasepool(|_| unsafe {
            let workspace = NSWorkspace::sharedWorkspace();
            let app = workspace.frontmostApplication()?;
            let pid = app.processIdentifier();
            let name = app
                .executableURL()
                .and_then(|url| url.lastPathComponent())
                .map(|n| n.to_string())
                .or_else(|| app.localizedName().map(|n| n.to_string()))?;
            Some(ForegroundApp { name, pid: pid.max(0) as u32, elevated: false })
        })
    }
}

// -- factory and misc --------------------------------------------------------

pub fn create() -> Result<Platform, PlatformError> {
    let system = Arc::new(System);
    Ok(Platform {
        injector: Arc::new(Mutex::new(Box::new(Injector { held: Vec::new(), last_press: None }))),
        listener: Box::new(tap::TapListener::new()),
        cursor: system.clone(),
        screens: system.clone(),
        foreground: system,
        capabilities: Capabilities {
            backend: "macos",
            os: "macos",
            cursor_position: true,
            foreground_app: true,
            elevation: false,
            hide_from_capture: true,
            tinted_app_icon: true,
            missing_permissions: missing_permissions(),
            limitations: Vec::new(),
        },
    })
}

#[allow(unused_unsafe)]
pub fn key_repeat() -> KeyRepeat {
    use objc2_app_kit::NSEvent;
    let (delay, interval) = unsafe { (NSEvent::keyRepeatDelay(), NSEvent::keyRepeatInterval()) };
    if delay > 0.0 && interval > 0.0 {
        KeyRepeat { delay, period: interval }
    } else {
        KeyRepeat::default()
    }
}

pub fn utc_offset_secs() -> i32 {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm.tm_gmtoff as i32
    }
}

/// Makes the calling thread punctual until dropped.
///
/// macOS groups the timers of ordinary threads to save energy, which delays a
/// click by tens of milliseconds, and App Nap slows down an app whose window is
/// covered, which is the normal case while clicking in a game. A real-time
/// thread escapes the first, a latency-critical activity the second.
#[must_use]
pub struct ClickPriority {
    activity: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl ClickPriority {
    pub fn enter() -> Self {
        if !set_real_time() {
            log::warn!("real-time priority refused: clicks may be less regular");
            unsafe { pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0) };
        }
        let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep | NSActivityOptions::LatencyCritical;
        let reason = NSString::from_str("Automatic clicking");
        Self { activity: NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason) }
    }
}

impl Drop for ClickPriority {
    fn drop(&mut self) {
        unsafe {
            NSProcessInfo::processInfo().endActivity(&self.activity);
            let thread = libc::pthread_mach_thread_np(libc::pthread_self());
            libc::thread_policy_set(thread, libc::THREAD_STANDARD_POLICY as _, std::ptr::null_mut(), 0);
        }
    }
}

/// The thread promises to need little CPU (1 ms at most per wake-up) and gets
/// it within 2 ms of asking.
fn set_real_time() -> bool {
    let (numer, denom) = timebase();
    let ticks = |nanos: u64| (nanos * denom / numer.max(1)) as u32;
    let mut policy = libc::thread_time_constraint_policy {
        period: 0,
        computation: ticks(1_000_000),
        constraint: ticks(2_000_000),
        preemptible: 1,
    };
    let result = unsafe {
        libc::thread_policy_set(
            libc::pthread_mach_thread_np(libc::pthread_self()),
            libc::THREAD_TIME_CONSTRAINT_POLICY as _,
            std::ptr::addr_of_mut!(policy).cast(),
            libc::THREAD_TIME_CONSTRAINT_POLICY_COUNT,
        )
    };
    result == 0
}

pub fn thread_cpu_time() -> Duration {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}

pub fn missing_permissions() -> Vec<Permission> {
    let mut missing = Vec::new();
    if !unsafe { CGPreflightPostEventAccess() } {
        missing.push(Permission::Accessibility);
    }
    if !unsafe { CGPreflightListenEventAccess() } {
        missing.push(Permission::InputMonitoring);
    }
    missing
}

pub fn request_permission(permission: Permission) {
    match permission {
        Permission::Accessibility => unsafe {
            let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
            let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
            AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef());
        },
        Permission::InputMonitoring => unsafe {
            CGRequestListenEventAccess();
        },
        Permission::InputDevices => {}
    }
}

fn launch_agent(app_name: &str) -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    home.join("Library").join("LaunchAgents").join(format!("com.{}.autostart.plist", crate::paths::slug(app_name)))
}

pub fn autostart_set(app_name: &str, enabled: bool) -> std::io::Result<()> {
    let file = launch_agent(app_name);
    if !enabled {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe()?;
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.{}.autostart</string>
  <key>ProgramArguments</key><array><string>{}</string><string>--autostart</string></array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#,
        crate::paths::slug(app_name),
        escape(&exe.to_string_lossy())
    );
    crate::paths::write_atomic(&file, plist.as_bytes())
}

pub fn autostart_get(app_name: &str) -> bool {
    launch_agent(app_name).exists()
}

/// Names of the running apps that show in the Dock, for the app filter.
#[allow(unused_unsafe)]
pub fn running_apps() -> Vec<String> {
    use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
    let mut names: Vec<String> = unsafe {
        let apps = NSWorkspace::sharedWorkspace().runningApplications();
        apps.iter()
            .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
            .filter_map(|app| app.executableURL().and_then(|url| url.lastPathComponent()).map(|n| n.to_string()))
            .collect()
    };
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

pub fn is_elevated() -> bool {
    false
}

pub fn relaunch_elevated(_args: &str) -> std::io::Result<()> {
    Err(std::io::Error::other("not needed on macOS"))
}

/// Sets (or with `None` restores) the Dock icon. Main thread only.
#[allow(unused_unsafe)]
pub fn set_dock_icon_png(png: Option<&[u8]>) -> bool {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let app = NSApplication::sharedApplication(mtm);
    match png {
        Some(bytes) => {
            let data = NSData::with_bytes(bytes);
            let Some(image) = (unsafe { NSImage::initWithData(NSImage::alloc(), &data) }) else { return false };
            unsafe { app.setApplicationIconImage(Some(&image)) };
        }
        None => unsafe { app.setApplicationIconImage(None) },
    }
    true
}
