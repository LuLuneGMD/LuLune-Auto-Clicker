//! Wayland backend.
//!
//! Wayland gives ordinary apps no way to inject input or to see global keys,
//! so we go one level down: a `uinput` virtual device for clicks and keys, and
//! `evdev` for hotkeys. Both need the udev rule from `packaging/linux`
//! (installed by the .deb/.rpm; the app shows how to install it otherwise).
//!
//! The cursor position and the active window are not exposed by the Wayland
//! protocol. Hyprland and Sway answer over their IPC sockets; on other
//! compositors the features that need them are reported as unavailable.

use super::keymap;
use clicker_core::hotkey::InputEvent;
use clicker_core::keys::Key;
use clicker_core::platform::{
    Action, CursorInfo, ForegroundApp, ForegroundProcess, HotkeyListener, InjectError, InputInjector, InputSink,
    ListenerError, ListenerEvent, Point, Rect, ScreenInfo,
};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const VIRTUAL_DEVICE_NAME: &str = "RustClicker virtual input";

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const SYN_REPORT: u16 = 0;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;

const fn ioc(dir: u64, nr: u64, size: u64) -> u64 {
    (dir << 30) | (size << 16) | ((b'U' as u64) << 8) | nr
}
const UI_DEV_CREATE: u64 = ioc(0, 1, 0);
const UI_DEV_DESTROY: u64 = ioc(0, 2, 0);
const UI_DEV_SETUP: u64 = ioc(1, 3, std::mem::size_of::<UinputSetup>() as u64);
const UI_SET_EVBIT: u64 = ioc(1, 100, 4);
const UI_SET_KEYBIT: u64 = ioc(1, 101, 4);
const UI_SET_RELBIT: u64 = ioc(1, 102, 4);
/// EVIOCGNAME(len) = _IOC(_IOC_READ, 'E', 0x06, len)
const fn eviocgname(len: u64) -> u64 {
    (2 << 30) | (len << 16) | ((b'E' as u64) << 8) | 0x06
}
/// EVIOCGBIT(EV_KEY, len)
const fn eviocgbit_key(len: u64) -> u64 {
    (2 << 30) | (len << 16) | ((b'E' as u64) << 8) | (0x20 + EV_KEY as u64)
}

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawEvent {
    time: libc::timeval,
    kind: u16,
    code: u16,
    value: i32,
}

pub fn uinput_writable() -> bool {
    OpenOptions::new().write(true).open("/dev/uinput").is_ok()
}

pub fn input_devices_readable() -> bool {
    std::fs::read_dir("/dev/input")
        .map(|entries| {
            entries
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("event") && File::open(e.path()).is_ok())
        })
        .unwrap_or(false)
}

// -- injector ----------------------------------------------------------------

pub struct UinputInjector {
    file: File,
    held: Vec<Action>,
    compositor: Option<Compositor>,
}

fn ioctl_int(fd: i32, request: u64, value: i32) -> std::io::Result<()> {
    if unsafe { libc::ioctl(fd, request as _, value) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

impl UinputInjector {
    pub fn new(compositor: Option<Compositor>) -> std::io::Result<Self> {
        let file = OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open("/dev/uinput")?;
        let fd = file.as_raw_fd();
        ioctl_int(fd, UI_SET_EVBIT, i32::from(EV_KEY))?;
        ioctl_int(fd, UI_SET_EVBIT, i32::from(EV_REL))?;
        ioctl_int(fd, UI_SET_EVBIT, i32::from(EV_SYN))?;
        for code in keymap::all_codes() {
            ioctl_int(fd, UI_SET_KEYBIT, i32::from(code))?;
        }
        ioctl_int(fd, UI_SET_RELBIT, i32::from(REL_X))?;
        ioctl_int(fd, UI_SET_RELBIT, i32::from(REL_Y))?;
        let mut setup = UinputSetup {
            id: InputId { bustype: 0x06 /* BUS_VIRTUAL */, vendor: 0x5243, product: 0x4c4b, version: 1 },
            name: [0; 80],
            ff_effects_max: 0,
        };
        setup.name[..VIRTUAL_DEVICE_NAME.len()].copy_from_slice(VIRTUAL_DEVICE_NAME.as_bytes());
        if unsafe { libc::ioctl(fd, UI_DEV_SETUP as _, &setup) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if unsafe { libc::ioctl(fd, UI_DEV_CREATE as _) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // The compositor needs a moment to pick up a new device; events sent
        // before that are lost.
        std::thread::sleep(Duration::from_millis(200));
        Ok(Self { file, held: Vec::new(), compositor })
    }

    fn write_events(&mut self, events: &[(u16, u16, i32)]) -> Result<(), InjectError> {
        let mut buf = [RawEvent { time: libc::timeval { tv_sec: 0, tv_usec: 0 }, kind: 0, code: 0, value: 0 }; 8];
        let mut n = 0;
        for &(kind, code, value) in events {
            buf[n] = RawEvent { time: libc::timeval { tv_sec: 0, tv_usec: 0 }, kind, code, value };
            n += 1;
        }
        buf[n] = RawEvent { time: libc::timeval { tv_sec: 0, tv_usec: 0 }, kind: EV_SYN, code: SYN_REPORT, value: 0 };
        n += 1;
        let bytes =
            unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, n * std::mem::size_of::<RawEvent>()) };
        self.file.write_all(bytes).map_err(|e| InjectError(format!("uinput write failed: {e}")))
    }

    /// Writes the key events for one action into `out` (no allocation).
    fn encode(action: Action, down: bool, out: &mut [(u16, u16, i32); 3]) -> Result<usize, InjectError> {
        let value = i32::from(down);
        match action {
            Action::Mouse(button) => {
                out[0] = (EV_KEY, keymap::button_code(button), value);
                Ok(1)
            }
            Action::Key { key, shift } => {
                let code = keymap::evdev_code(key).ok_or_else(|| InjectError(format!("{key} cannot be sent")))?;
                let shift_code = keymap::evdev_code(Key::ShiftLeft).unwrap_or(42);
                let mut n = 0;
                if shift && down {
                    out[n] = (EV_KEY, shift_code, 1);
                    n += 1;
                }
                out[n] = (EV_KEY, code, value);
                n += 1;
                if shift && !down {
                    out[n] = (EV_KEY, shift_code, 0);
                    n += 1;
                }
                Ok(n)
            }
        }
    }
}

impl Drop for UinputInjector {
    fn drop(&mut self) {
        unsafe { libc::ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY as _) };
    }
}

impl InputInjector for UinputInjector {
    fn set(&mut self, action: Action, down: bool) -> Result<(), InjectError> {
        let mut events = [(0, 0, 0); 3];
        let n = Self::encode(action, down, &mut events)?;
        self.write_events(&events[..n])?;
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
        match &self.compositor {
            Some(c) => c.move_cursor(p).map_err(|e| InjectError(format!("cursor move failed: {e}"))),
            None => Err(InjectError("this Wayland compositor does not let apps move the cursor".into())),
        }
    }

    fn release_all(&mut self) {
        for action in std::mem::take(&mut self.held) {
            let mut events = [(0, 0, 0); 3];
            if let Ok(n) = Self::encode(action, false, &mut events) {
                let _ = self.write_events(&events[..n]);
            }
        }
    }
}

// -- evdev listener ------------------------------------------------------------

struct Device {
    file: File,
    path: PathBuf,
}

fn device_name(fd: i32) -> String {
    let mut buf = [0u8; 256];
    let len = unsafe { libc::ioctl(fd, eviocgname(buf.len() as u64) as _, buf.as_mut_ptr()) };
    if len <= 0 {
        return String::new();
    }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(len as usize);
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Opens every keyboard and mouse we can read, skipping our own device.
fn scan_devices(known: &[Device]) -> Vec<Device> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir("/dev/input") else { return found };
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_name().to_string_lossy().starts_with("event") || known.iter().any(|d| d.path == path) {
            continue;
        }
        let Ok(file) = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&path) else { continue };
        let fd = file.as_raw_fd();
        if device_name(fd) == VIRTUAL_DEVICE_NAME {
            continue;
        }
        let mut bits = [0u8; 96];
        let len = unsafe { libc::ioctl(fd, eviocgbit_key(bits.len() as u64) as _, bits.as_mut_ptr()) };
        let has = |code: u16| len > 0 && bits[usize::from(code / 8)] & (1 << (code % 8)) != 0;
        if has(30) /* KEY_A */ || has(keymap::BTN_LEFT) || has(keymap::BTN_SIDE) || has(59)
        /* KEY_F1 */
        {
            found.push(Device { file, path });
        }
    }
    found
}

pub struct EvdevListener {
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl EvdevListener {
    pub fn new() -> Self {
        Self { thread: None, stop: Arc::new(AtomicBool::new(false)), running: Arc::new(AtomicBool::new(false)) }
    }
}

impl HotkeyListener for EvdevListener {
    fn start(&mut self, mut sink: InputSink) -> Result<(), ListenerError> {
        self.stop();
        let mut devices = scan_devices(&[]);
        if devices.is_empty() {
            return Err(ListenerError("no readable input devices: install the udev rule".into()));
        }
        self.stop.store(false, Ordering::SeqCst);
        let stop = self.stop.clone();
        let running = self.running.clone();
        running.store(true, Ordering::SeqCst);
        let thread = std::thread::Builder::new()
            .name("hotkey-evdev".into())
            .spawn(move || {
                let mut rescan_at = Instant::now() + Duration::from_secs(2);
                let mut buf =
                    [RawEvent { time: libc::timeval { tv_sec: 0, tv_usec: 0 }, kind: 0, code: 0, value: 0 }; 32];
                while !stop.load(Ordering::SeqCst) {
                    let mut fds: Vec<libc::pollfd> = devices
                        .iter()
                        .map(|d| libc::pollfd { fd: d.file.as_raw_fd(), events: libc::POLLIN, revents: 0 })
                        .collect();
                    unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, 250) };
                    let mut lost = Vec::new();
                    for (i, pfd) in fds.iter().enumerate() {
                        if pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                            lost.push(i);
                            continue;
                        }
                        if pfd.revents & libc::POLLIN == 0 {
                            continue;
                        }
                        let bytes = unsafe {
                            std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, std::mem::size_of_val(&buf))
                        };
                        let Ok(n) = (&devices[i].file).read(bytes) else { continue };
                        for event in &buf[..n / std::mem::size_of::<RawEvent>()] {
                            // value: 1 press, 0 release, 2 auto-repeat (ignored).
                            if event.kind == EV_KEY && event.value != 2 {
                                if let Some(key) = keymap::key_from_evdev(event.code) {
                                    sink(ListenerEvent::Input(InputEvent::physical(key, event.value == 1)));
                                }
                            }
                        }
                    }
                    if !lost.is_empty() {
                        for i in lost.into_iter().rev() {
                            devices.remove(i);
                        }
                        // A keyboard vanished mid-press: its key-ups are gone.
                        sink(ListenerEvent::Resync);
                    }
                    if Instant::now() >= rescan_at {
                        rescan_at = Instant::now() + Duration::from_secs(2);
                        let new = scan_devices(&devices);
                        devices.extend(new);
                    }
                }
                running.store(false, Ordering::SeqCst);
            })
            .map_err(|e| ListenerError(e.to_string()))?;
        self.thread = Some(thread);
        Ok(())
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

impl Drop for EvdevListener {
    fn drop(&mut self) {
        self.stop();
    }
}

// -- compositor IPC (Hyprland, Sway) --------------------------------------------

#[derive(Clone, Debug)]
pub enum Compositor {
    Hyprland(PathBuf),
    Sway(PathBuf),
}

impl Compositor {
    pub fn detect() -> Option<Compositor> {
        if let (Some(runtime), Some(sig)) =
            (std::env::var_os("XDG_RUNTIME_DIR"), std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE"))
        {
            let path = PathBuf::from(runtime).join("hypr").join(sig).join(".socket.sock");
            if path.exists() {
                return Some(Compositor::Hyprland(path));
            }
        }
        std::env::var_os("SWAYSOCK").map(PathBuf::from).filter(|p| p.exists()).map(Compositor::Sway)
    }

    pub fn name(&self) -> &'static str {
        match self {
            Compositor::Hyprland(_) => "hyprland",
            Compositor::Sway(_) => "sway",
        }
    }

    fn hypr(path: &PathBuf, command: &str) -> std::io::Result<String> {
        let mut stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(Duration::from_millis(250)))?;
        stream.write_all(command.as_bytes())?;
        let mut out = String::new();
        stream.read_to_string(&mut out)?;
        Ok(out)
    }

    fn sway(path: &PathBuf, kind: u32, payload: &str) -> std::io::Result<serde_json::Value> {
        let mut stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(Duration::from_millis(250)))?;
        let mut msg = Vec::with_capacity(14 + payload.len());
        msg.extend_from_slice(b"i3-ipc");
        msg.extend_from_slice(&(payload.len() as u32).to_ne_bytes());
        msg.extend_from_slice(&kind.to_ne_bytes());
        msg.extend_from_slice(payload.as_bytes());
        stream.write_all(&msg)?;
        let mut header = [0u8; 14];
        stream.read_exact(&mut header)?;
        let len = u32::from_ne_bytes([header[6], header[7], header[8], header[9]]) as usize;
        let mut body = vec![0u8; len];
        stream.read_exact(&mut body)?;
        serde_json::from_slice(&body).map_err(std::io::Error::other)
    }

    fn move_cursor(&self, p: Point) -> std::io::Result<()> {
        match self {
            Compositor::Hyprland(path) => Self::hypr(path, &format!("dispatch movecursor {} {}", p.x, p.y)).map(|_| ()),
            Compositor::Sway(path) => Self::sway(path, 0, &format!("seat - cursor set {} {}", p.x, p.y)).map(|_| ()),
        }
    }
}

fn find_focused(node: &serde_json::Value) -> Option<&serde_json::Value> {
    if node.get("focused").and_then(|f| f.as_bool()) == Some(true) && node.get("pid").is_some() {
        return Some(node);
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node.get(key).and_then(|n| n.as_array()) {
            if let Some(found) = children.iter().find_map(find_focused) {
                return Some(found);
            }
        }
    }
    None
}

impl CursorInfo for Compositor {
    fn cursor(&self) -> Option<Point> {
        match self {
            Compositor::Hyprland(path) => {
                let v: serde_json::Value = serde_json::from_str(&Self::hypr(path, "j/cursorpos").ok()?).ok()?;
                Some(Point::new(v["x"].as_i64()? as i32, v["y"].as_i64()? as i32))
            }
            // Sway has no cursor query.
            Compositor::Sway(_) => None,
        }
    }
}

impl ScreenInfo for Compositor {
    fn monitors(&self) -> Vec<Rect> {
        let parse = |list: &serde_json::Value, w: &str, h: &str| -> Vec<Rect> {
            list.as_array()
                .map(|outputs| {
                    outputs
                        .iter()
                        .filter_map(|o| {
                            let r = o.get("rect").unwrap_or(o);
                            Some(Rect::new(
                                r["x"].as_i64()? as i32,
                                r["y"].as_i64()? as i32,
                                r[w].as_i64()? as i32,
                                r[h].as_i64()? as i32,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        match self {
            Compositor::Hyprland(path) => Self::hypr(path, "j/monitors")
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .map(|v| parse(&v, "width", "height"))
                .unwrap_or_default(),
            Compositor::Sway(path) => Self::sway(path, 3, "").map(|v| parse(&v, "width", "height")).unwrap_or_default(),
        }
    }
}

impl ForegroundProcess for Compositor {
    fn foreground(&self) -> Option<ForegroundApp> {
        let pid = match self {
            Compositor::Hyprland(path) => {
                let v: serde_json::Value = serde_json::from_str(&Self::hypr(path, "j/activewindow").ok()?).ok()?;
                v["pid"].as_i64()?
            }
            Compositor::Sway(path) => {
                let tree = Self::sway(path, 4, "").ok()?;
                find_focused(&tree)?["pid"].as_i64()?
            }
        } as u32;
        Some(ForegroundApp { name: super::x11::process_name(pid)?, pid, elevated: false })
    }
}

/// Placeholder for compositors with no IPC: nothing is known.
pub struct Unknown;

impl CursorInfo for Unknown {
    fn cursor(&self) -> Option<Point> {
        None
    }
}

impl ScreenInfo for Unknown {
    fn monitors(&self) -> Vec<Rect> {
        Vec::new()
    }
}

impl ForegroundProcess for Unknown {
    fn foreground(&self) -> Option<ForegroundApp> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioctl_numbers_match_the_kernel_headers() {
        assert_eq!(UI_DEV_CREATE, 0x5501);
        assert_eq!(UI_DEV_DESTROY, 0x5502);
        assert_eq!(UI_SET_EVBIT, 0x4004_5564);
        assert_eq!(UI_SET_KEYBIT, 0x4004_5565);
        assert_eq!(UI_DEV_SETUP, 0x405c_5503);
        assert_eq!(std::mem::size_of::<RawEvent>(), 24);
    }

    #[test]
    fn sway_focus_search_descends_the_tree() {
        let tree = serde_json::json!({
            "nodes": [{"nodes": [{"focused": false, "pid": 1}, {"focused": true, "pid": 42}]}],
        });
        assert_eq!(find_focused(&tree).unwrap()["pid"], 42);
    }
}
