//! Windows backend.

mod hooks;
mod keymap;

use crate::{Capabilities, Permission, Platform, PlatformError, OWN_INPUT_TAG};
use clicker_core::keys::Key;
use clicker_core::plan::KeyRepeat;
use clicker_core::platform::{
    Action, CursorInfo, ForegroundApp, ForegroundProcess, InjectError, InputInjector, Point, PreciseTimer, Rect,
    ScreenInfo,
};
use clicker_core::settings::MouseButton;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ACCESS_DENIED, HANDLE, HWND, LPARAM, POINT, RECT,
};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    CreateWaitableTimerExW, GetCurrentProcess, GetCurrentThread, OpenProcess, OpenProcessToken,
    QueryFullProcessImageNameW, SetThreadPriority, SetWaitableTimer, WaitForSingleObject,
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS,
};
use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, SetCursorPos, SystemParametersInfoW,
    SPI_GETKEYBOARDDELAY, SPI_GETKEYBOARDSPEED, SW_SHOWNORMAL,
};

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

// -- input -------------------------------------------------------------------

struct Injector {
    /// Keys currently held by us (released on stop).
    held: Vec<Action>,
}

fn mouse_input(flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: OWN_INPUT_TAG },
        },
    }
}

fn key_input(key: Key, down: bool) -> Option<INPUT> {
    let (scan, extended) = keymap::scan_code(key)?;
    let mut flags = KEYEVENTF_SCANCODE;
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    Some(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: 0, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OWN_INPUT_TAG },
        },
    })
}

fn button_flags(button: MouseButton) -> (u32, u32) {
    match button {
        MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    }
}

/// Fills `buf` with the events for one press or release. Returns the count.
fn encode(action: Action, down: bool, buf: &mut [INPUT]) -> usize {
    match action {
        Action::Mouse(button) => {
            let (d, u) = button_flags(button);
            buf[0] = mouse_input(if down { d } else { u });
            1
        }
        Action::Key { key, shift } => {
            let Some(main) = key_input(key, down) else { return 0 };
            match (shift, down) {
                (false, _) => {
                    buf[0] = main;
                    1
                }
                (true, true) => {
                    buf[0] = key_input(Key::ShiftLeft, true).expect("shift has a scan code");
                    buf[1] = main;
                    2
                }
                (true, false) => {
                    buf[0] = main;
                    buf[1] = key_input(Key::ShiftLeft, false).expect("shift has a scan code");
                    2
                }
            }
        }
    }
}

fn send(inputs: &[INPUT]) -> Result<(), InjectError> {
    if inputs.is_empty() {
        return Err(InjectError("this key cannot be sent".into()));
    }
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        // UIPI (elevated target) and a locked desktop both land here.
        Err(InjectError(format!("SendInput accepted {sent} of {} events (error {})", inputs.len(), unsafe {
            GetLastError()
        })))
    }
}

impl InputInjector for Injector {
    fn set(&mut self, action: Action, down: bool) -> Result<(), InjectError> {
        let mut buf: [INPUT; 2] = unsafe { std::mem::zeroed() };
        let n = encode(action, down, &mut buf);
        send(&buf[..n])?;
        if down {
            if !self.held.contains(&action) {
                self.held.push(action);
            }
        } else {
            self.held.retain(|a| *a != action);
        }
        Ok(())
    }

    fn tap(&mut self, action: Action, count: u32) -> Result<(), InjectError> {
        // Up to 4 taps of a shifted key fit in one call (16 events).
        let mut buf: [INPUT; 16] = unsafe { std::mem::zeroed() };
        let mut remaining = count;
        while remaining > 0 {
            let batch = remaining.min(4);
            let mut n = 0;
            for _ in 0..batch {
                n += encode(action, true, &mut buf[n..]);
                n += encode(action, false, &mut buf[n..]);
            }
            send(&buf[..n])?;
            remaining -= batch;
        }
        Ok(())
    }

    fn move_to(&mut self, point: Point) -> Result<(), InjectError> {
        if unsafe { SetCursorPos(point.x, point.y) } == 0 {
            return Err(InjectError(format!("SetCursorPos failed (error {})", unsafe { GetLastError() })));
        }
        Ok(())
    }

    fn release_all(&mut self) {
        for action in std::mem::take(&mut self.held) {
            let mut buf: [INPUT; 2] = unsafe { std::mem::zeroed() };
            let n = encode(action, false, &mut buf);
            let _ = send(&buf[..n]);
        }
    }
}

// -- timer -------------------------------------------------------------------

/// High-resolution waitable timer (Windows 10 1803+), with a short spin at the
/// end. Falls back to `Sleep` with a 1 ms system timer period.
pub struct HighResTimer {
    handle: HANDLE,
    spin: Duration,
}

unsafe impl Send for HighResTimer {}

impl HighResTimer {
    pub fn new() -> Self {
        let handle = unsafe {
            CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        if handle.is_null() {
            unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };
        }
        let spin = std::env::var("CLICKER_TIMER_SPIN_US")
            .ok()
            .and_then(|v| v.parse().ok())
            .map(Duration::from_micros)
            .unwrap_or(Duration::from_micros(60));
        Self { handle, spin }
    }
}

impl Drop for HighResTimer {
    fn drop(&mut self) {
        if self.handle.is_null() {
            unsafe { windows_sys::Win32::Media::timeEndPeriod(1) };
        } else {
            unsafe { CloseHandle(self.handle) };
        }
    }
}

impl PreciseTimer for HighResTimer {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep_until(&mut self, deadline: Instant) {
        loop {
            let now = Instant::now();
            if now >= deadline {
                return;
            }
            let remaining = deadline - now;
            if remaining <= self.spin {
                while Instant::now() < deadline {
                    std::hint::spin_loop();
                }
                return;
            }
            let sleep = remaining - self.spin;
            if self.handle.is_null() {
                std::thread::sleep(sleep);
            } else {
                // Negative due time = relative, in 100 ns units.
                let due: i64 = -((sleep.as_nanos() / 100).max(1) as i64);
                unsafe {
                    SetWaitableTimer(self.handle, &due, 0, None, std::ptr::null(), 0);
                    WaitForSingleObject(self.handle, INFINITE);
                }
            }
        }
    }
}

// -- cursor, screens, foreground ---------------------------------------------

struct System;

impl CursorInfo for System {
    fn cursor(&self) -> Option<Point> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some(Point::new(p.x, p.y))
    }
}

unsafe extern "system" fn monitor_proc(monitor: HMONITOR, _hdc: HDC, _rect: *mut RECT, data: LPARAM) -> i32 {
    let list = &mut *(data as *mut Vec<Rect>);
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info) != 0 {
        let r = info.rcMonitor;
        list.push(Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top));
    }
    1
}

impl ScreenInfo for System {
    fn monitors(&self) -> Vec<Rect> {
        let mut list: Vec<Rect> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(monitor_proc),
                &mut list as *mut _ as LPARAM,
            );
        }
        list
    }
}

fn token_elevated(process: HANDLE) -> Result<bool, u32> {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return Err(GetLastError());
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        if ok == 0 {
            return Err(GetLastError());
        }
        Ok(elevation.TokenIsElevated != 0)
    }
}

pub(crate) fn is_elevated() -> bool {
    token_elevated(unsafe { GetCurrentProcess() }).unwrap_or(false)
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

impl ForegroundProcess for System {
    fn foreground(&self) -> Option<ForegroundApp> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return None;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
            // A process we may not inspect is elevated (or protected): input
            // from a non-elevated app will not reach it.
            let elevated = match token_elevated(process) {
                Ok(e) => e && !is_elevated(),
                Err(code) => code == ERROR_ACCESS_DENIED && !is_elevated(),
            };
            CloseHandle(process);
            if ok == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let name = path.rsplit('\\').next().unwrap_or(&path).to_string();
            Some(ForegroundApp { name, pid, elevated })
        }
    }

    fn task_switcher_visible(&self) -> bool {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return false;
        }
        matches!(
            class_name(hwnd).as_str(),
            "MultitaskingViewFrame" | "TaskSwitcherWnd" | "XamlExplorerHostIslandWindow" | "ForegroundStaging"
        )
    }
}

/// Names of the programs that show a regular window, for the app filter.
pub fn running_apps() -> Vec<String> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, IsWindowVisible, GWL_EXSTYLE, GW_OWNER,
        WS_EX_TOOLWINDOW,
    };
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pids = &mut *(lparam as *mut Vec<u32>);
        let tool = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
        if IsWindowVisible(hwnd) != 0 && !tool && GetWindow(hwnd, GW_OWNER).is_null() && GetWindowTextLengthW(hwnd) > 0
        {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != 0 && !pids.contains(&pid) {
                pids.push(pid);
            }
        }
        1
    }
    let mut pids: Vec<u32> = Vec::new();
    unsafe { EnumWindows(Some(collect), &mut pids as *mut Vec<u32> as LPARAM) };
    let own = std::process::id();
    let mut names: Vec<String> = pids.into_iter().filter(|p| *p != own).filter_map(image_name).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

fn image_name(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Some(path.rsplit('\\').next().unwrap_or(&path).to_string())
    }
}

// -- factory and misc --------------------------------------------------------

pub fn create() -> Result<Platform, PlatformError> {
    let system = Arc::new(System);
    Ok(Platform {
        injector: Arc::new(Mutex::new(Box::new(Injector { held: Vec::new() }))),
        listener: Box::new(hooks::HookListener::new()),
        cursor: system.clone(),
        screens: system.clone(),
        foreground: system,
        capabilities: Capabilities {
            backend: "windows",
            os: "windows",
            cursor_position: true,
            foreground_app: true,
            elevation: true,
            hide_from_capture: true,
            tinted_app_icon: true,
            missing_permissions: Vec::new(),
            limitations: Vec::new(),
        },
    })
}

pub fn new_timer() -> Box<dyn PreciseTimer> {
    Box::new(HighResTimer::new())
}

pub fn key_repeat() -> KeyRepeat {
    let mut delay = 1u32;
    let mut speed = 31u32;
    unsafe {
        SystemParametersInfoW(SPI_GETKEYBOARDDELAY, 0, &mut delay as *mut _ as *mut _, 0);
        SystemParametersInfoW(SPI_GETKEYBOARDSPEED, 0, &mut speed as *mut _ as *mut _, 0);
    }
    // Delay 0..3 = 250..1000 ms; speed 0..31 = about 2.5..30 repeats per second.
    let delay = 0.25 * f64::from(delay.min(3) + 1);
    let rate = 2.5 + f64::from(speed.min(31)) * (27.5 / 31.0);
    KeyRepeat { delay, period: 1.0 / rate }
}

pub fn utc_offset_secs() -> i32 {
    let mut info: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    let mode = unsafe { GetTimeZoneInformation(&mut info) };
    let mut bias = info.Bias;
    if mode == 2 {
        bias += info.DaylightBias;
    } else if mode == 1 {
        bias += info.StandardBias;
    }
    -bias * 60
}

/// Raises the calling thread's scheduling priority.
#[must_use]
pub struct ClickPriority;

impl ClickPriority {
    pub fn enter() -> Self {
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
        Self
    }
}

pub fn thread_cpu_time() -> Duration {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetThreadTimes;
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut exited, &mut kernel, &mut user) };
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
}

pub fn missing_permissions() -> Vec<Permission> {
    Vec::new()
}

pub fn request_permission(_permission: Permission) {}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn autostart_set(app_name: &str, enabled: bool) -> std::io::Result<()> {
    let key = wide(RUN_KEY);
    let name = wide(app_name);
    let status = if enabled {
        let exe = std::env::current_exe()?;
        let command = wide(&format!("\"{}\" --autostart", exe.display()));
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                command.as_ptr() as *const _,
                (command.len() * 2) as u32,
            )
        }
    } else {
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        if status == 2 {
            0 // already absent
        } else {
            status
        }
    };
    if status == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(status as i32))
    }
}

pub fn autostart_get(app_name: &str) -> bool {
    let key = wide(RUN_KEY);
    let name = wide(app_name);
    let mut size = 0u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    status == 0 && size > 2
}

pub fn relaunch_elevated(args: &str) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let file = wide(&exe.to_string_lossy());
    let params = wide(args);
    let verb = wide("runas");
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err(std::io::Error::other("the elevation prompt was declined"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_keys_wrap_the_key_in_shift() {
        let mut buf: [INPUT; 2] = unsafe { std::mem::zeroed() };
        assert_eq!(encode(Action::Key { key: Key::KeyA, shift: true }, true, &mut buf), 2);
        unsafe {
            assert_eq!(buf[0].Anonymous.ki.wScan, 0x2A);
            assert_eq!(buf[1].Anonymous.ki.wScan, 0x1E);
            assert_eq!(buf[1].Anonymous.ki.dwExtraInfo, OWN_INPUT_TAG);
        }
        assert_eq!(encode(Action::Key { key: Key::KeyA, shift: true }, false, &mut buf), 2);
        unsafe {
            assert_eq!(buf[0].Anonymous.ki.wScan, 0x1E);
            assert_ne!(buf[1].Anonymous.ki.dwFlags & KEYEVENTF_KEYUP, 0);
        }
        assert_eq!(encode(Action::Key { key: Key::ArrowUp, shift: false }, true, &mut buf), 1);
        unsafe { assert_ne!(buf[0].Anonymous.ki.dwFlags & KEYEVENTF_EXTENDEDKEY, 0) };
    }

    #[test]
    fn system_queries_answer() {
        let sys = System;
        assert!(!sys.monitors().is_empty());
        assert!(sys.cursor().is_some());
        let repeat = key_repeat();
        assert!((0.25..=1.0).contains(&repeat.delay));
        assert!(repeat.period > 0.0 && repeat.period < 0.5);
        assert!(utc_offset_secs().abs() <= 14 * 3600);
    }

    #[test]
    fn the_timer_wakes_close_to_the_deadline() {
        let mut timer = HighResTimer::new();
        let mut worst = Duration::ZERO;
        for _ in 0..50 {
            let deadline = Instant::now() + Duration::from_millis(2);
            timer.sleep_until(deadline);
            let late = Instant::now() - deadline;
            worst = worst.max(late);
        }
        // Generous bound: CI machines are noisy. Typical lateness is < 0.1 ms.
        assert!(worst < Duration::from_millis(8), "worst lateness {worst:?}");
    }
}
