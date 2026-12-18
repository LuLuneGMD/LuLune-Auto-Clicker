//! X11 backend: XTest for injection, XInput2 raw events for global hotkeys,
//! core requests for the cursor, RandR for monitors and EWMH for the active
//! window.

use super::keymap;
use clicker_core::hotkey::InputEvent;
use clicker_core::keys::Key;
use clicker_core::platform::{
    Action, CursorInfo, ForegroundApp, ForegroundProcess, HotkeyListener, InjectError, InputInjector, InputSink,
    ListenerError, ListenerEvent, Point, Rect, ScreenInfo,
};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{self, AtomEnum, ConnectionExt as _, Window};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

const XI_ALL_MASTER_DEVICES: u16 = 1;

pub struct X11 {
    conn: RustConnection,
    root: Window,
    active_window: xproto::Atom,
    wm_pid: xproto::Atom,
}

impl X11 {
    pub fn connect() -> Result<X11, String> {
        let (conn, screen) = x11rb::connect(None).map_err(|e| e.to_string())?;
        let root = conn.setup().roots[screen].root;
        let atom = |name: &[u8]| -> Result<xproto::Atom, String> {
            Ok(conn.intern_atom(false, name).map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?.atom)
        };
        let active_window = atom(b"_NET_ACTIVE_WINDOW")?;
        let wm_pid = atom(b"_NET_WM_PID")?;
        // XTest must be present for injection.
        conn.extension_information(x11rb::protocol::xtest::X11_EXTENSION_NAME)
            .map_err(|e| e.to_string())?
            .ok_or("the X server has no XTEST extension")?;
        Ok(X11 { conn, root, active_window, wm_pid })
    }

    fn fake(&self, kind: u8, detail: u8, x: i16, y: i16) -> Result<(), InjectError> {
        self.conn
            .xtest_fake_input(kind, detail, x11rb::CURRENT_TIME, self.root, x, y, 0)
            .map_err(|e| InjectError(e.to_string()))?;
        Ok(())
    }

    fn flush(&self) -> Result<(), InjectError> {
        self.conn.flush().map_err(|e| InjectError(e.to_string()))
    }

    fn encode(&self, action: Action, down: bool) -> Result<(), InjectError> {
        match action {
            Action::Mouse(button) => {
                let kind = if down { xproto::BUTTON_PRESS_EVENT } else { xproto::BUTTON_RELEASE_EVENT };
                self.fake(kind, keymap::x11_button(button), 0, 0)
            }
            Action::Key { key, shift } => {
                let code = keymap::evdev_code(key).ok_or_else(|| InjectError(format!("{key} cannot be sent")))?;
                let kind = if down { xproto::KEY_PRESS_EVENT } else { xproto::KEY_RELEASE_EVENT };
                let shift_code = keymap::evdev_code(Key::ShiftLeft).unwrap_or(42) as u8 + 8;
                if shift && down {
                    self.fake(xproto::KEY_PRESS_EVENT, shift_code, 0, 0)?;
                }
                self.fake(kind, code as u8 + 8, 0, 0)?;
                if shift && !down {
                    self.fake(xproto::KEY_RELEASE_EVENT, shift_code, 0, 0)?;
                }
                Ok(())
            }
        }
    }
}

pub struct X11Injector {
    x: Arc<X11>,
    held: Vec<Action>,
}

impl X11Injector {
    pub fn new(x: Arc<X11>) -> Self {
        Self { x, held: Vec::new() }
    }
}

impl InputInjector for X11Injector {
    fn set(&mut self, action: Action, down: bool) -> Result<(), InjectError> {
        self.x.encode(action, down)?;
        self.x.flush()?;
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
        for _ in 0..count {
            self.x.encode(action, true)?;
            self.x.encode(action, false)?;
        }
        self.x.flush()
    }

    fn move_to(&mut self, p: Point) -> Result<(), InjectError> {
        let clamp = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        self.x.fake(xproto::MOTION_NOTIFY_EVENT, 0, clamp(p.x), clamp(p.y))?;
        self.x.flush()
    }

    fn release_all(&mut self) {
        for action in std::mem::take(&mut self.held) {
            let _ = self.x.encode(action, false);
        }
        let _ = self.x.flush();
    }
}

impl CursorInfo for X11 {
    fn cursor(&self) -> Option<Point> {
        let reply = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some(Point::new(i32::from(reply.root_x), i32::from(reply.root_y)))
    }
}

impl ScreenInfo for X11 {
    fn monitors(&self) -> Vec<Rect> {
        if let Some(reply) = self.conn.randr_get_monitors(self.root, true).ok().and_then(|c| c.reply().ok()) {
            let list: Vec<Rect> = reply
                .monitors
                .iter()
                .map(|m| Rect::new(i32::from(m.x), i32::from(m.y), i32::from(m.width), i32::from(m.height)))
                .collect();
            if !list.is_empty() {
                return list;
            }
        }
        match self.conn.get_geometry(self.root).ok().and_then(|c| c.reply().ok()) {
            Some(g) => vec![Rect::new(0, 0, i32::from(g.width), i32::from(g.height))],
            None => Vec::new(),
        }
    }
}

pub fn process_name(pid: u32) -> Option<String> {
    if let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe")) {
        if let Some(name) = exe.file_name() {
            return Some(name.to_string_lossy().into_owned());
        }
    }
    std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())
}

impl ForegroundProcess for X11 {
    fn foreground(&self) -> Option<ForegroundApp> {
        let active =
            self.conn.get_property(false, self.root, self.active_window, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?;
        let window = active.value32()?.next()?;
        if window == 0 {
            return None;
        }
        let pid_reply =
            self.conn.get_property(false, window, self.wm_pid, AtomEnum::CARDINAL, 0, 1).ok()?.reply().ok()?;
        let pid = pid_reply.value32()?.next()?;
        Some(ForegroundApp { name: process_name(pid)?, pid, elevated: false })
    }
}

// -- listener ----------------------------------------------------------------

pub struct X11Listener {
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl X11Listener {
    pub fn new() -> Self {
        Self { thread: None, stop: Arc::new(AtomicBool::new(false)), running: Arc::new(AtomicBool::new(false)) }
    }
}

fn xtest_devices(conn: &RustConnection) -> Vec<u16> {
    conn.xinput_xi_query_device(0u16) // XIAllDevices
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|reply| {
            reply
                .infos
                .iter()
                .filter(|d| String::from_utf8_lossy(&d.name).contains("XTEST"))
                .map(|d| d.deviceid)
                .collect()
        })
        .unwrap_or_default()
}

impl HotkeyListener for X11Listener {
    fn start(&mut self, mut sink: InputSink) -> Result<(), ListenerError> {
        self.stop();
        let (conn, screen) = x11rb::connect(None).map_err(|e| ListenerError(e.to_string()))?;
        let root = conn.setup().roots[screen].root;
        conn.xinput_xi_query_version(2, 2)
            .map_err(|e| ListenerError(e.to_string()))?
            .reply()
            .map_err(|_| ListenerError("the X server lacks XInput 2.2".into()))?;
        let mask = xinput::XIEventMask::RAW_KEY_PRESS
            | xinput::XIEventMask::RAW_KEY_RELEASE
            | xinput::XIEventMask::RAW_BUTTON_PRESS
            | xinput::XIEventMask::RAW_BUTTON_RELEASE;
        conn.xinput_xi_select_events(root, &[xinput::EventMask { deviceid: XI_ALL_MASTER_DEVICES, mask: vec![mask] }])
            .map_err(|e| ListenerError(e.to_string()))?
            .check()
            .map_err(|e| ListenerError(e.to_string()))?;
        let synthetic_sources = xtest_devices(&conn);

        self.stop.store(false, Ordering::SeqCst);
        let stop = self.stop.clone();
        let running = self.running.clone();
        running.store(true, Ordering::SeqCst);
        let thread = std::thread::Builder::new()
            .name("hotkey-x11".into())
            .spawn(move || {
                let fd = conn.stream().as_raw_fd();
                let mut emit = |key: Option<Key>, down: bool, source: u16| {
                    if let Some(key) = key {
                        let synthetic = synthetic_sources.contains(&source);
                        sink(ListenerEvent::Input(InputEvent { key, down, synthetic, own: false }));
                    }
                };
                while !stop.load(Ordering::SeqCst) {
                    loop {
                        match conn.poll_for_event() {
                            Ok(Some(event)) => match event {
                                Event::XinputRawKeyPress(e) => {
                                    emit(keymap::key_from_evdev((e.detail as u16).wrapping_sub(8)), true, e.sourceid)
                                }
                                Event::XinputRawKeyRelease(e) => {
                                    emit(keymap::key_from_evdev((e.detail as u16).wrapping_sub(8)), false, e.sourceid)
                                }
                                Event::XinputRawButtonPress(e) => {
                                    emit(keymap::key_from_x11_button(e.detail), true, e.sourceid)
                                }
                                Event::XinputRawButtonRelease(e) => {
                                    emit(keymap::key_from_x11_button(e.detail), false, e.sourceid)
                                }
                                _ => {}
                            },
                            Ok(None) => break,
                            Err(e) => {
                                log::error!("X11 listener lost its connection: {e}");
                                running.store(false, Ordering::SeqCst);
                                return;
                            }
                        }
                    }
                    let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
                    unsafe { libc::poll(&mut pfd, 1, 200) };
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

impl Drop for X11Listener {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Shared handle for the query traits (a `Mutex` is not needed: requests on
/// one connection may be made from several threads).
pub type SharedX11 = Arc<X11>;

pub fn shared() -> Result<SharedX11, String> {
    X11::connect().map(Arc::new)
}

#[allow(dead_code)]
fn assert_sync() {
    fn is_sync<T: Send + Sync>() {}
    is_sync::<X11>();
    let _ = Mutex::new(());
}
