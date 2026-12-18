//! Global hotkeys through low-level keyboard and mouse hooks.
//!
//! The hooks run on a dedicated thread with its own message loop and do almost
//! nothing in the callback (Windows silently removes hooks that are slow). The
//! thread also watches the input desktop: while the secure desktop (UAC prompt,
//! lock screen) is active, key-up events never reach us, so when it goes away
//! we reinstall the hooks and ask the dispatcher to forget held keys.
//!
//! The mouse hook is installed only while a binding uses a mouse button (or
//! one is being recorded): with it, every mouse move on the system makes a
//! detour through this process.

use super::keymap;
use crate::OWN_INPUT_TAG;
use clicker_core::hotkey::InputEvent;
use clicker_core::keys::Key;
use clicker_core::platform::{HotkeyListener, InputSink, ListenerError, ListenerEvent};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, MsgWaitForMultipleObjects, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, LLMHF_INJECTED, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, PM_REMOVE, QS_ALLINPUT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WM_XBUTTONDOWN, WM_XBUTTONUP,
};

thread_local! {
    static SINK: RefCell<Option<InputSink>> = const { RefCell::new(None) };
}

const DESKTOP_CHECK: Duration = Duration::from_millis(500);

fn emit(event: ListenerEvent) {
    SINK.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            if let Some(sink) = slot.as_mut() {
                sink(event);
            }
        }
    });
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = &*(lparam as *const KBDLLHOOKSTRUCT);
        let message = wparam as u32;
        let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let extended = info.flags & LLKHF_EXTENDED != 0;
        let key = if info.scanCode != 0 {
            // Right Shift reports the extended flag on some keyboards.
            keymap::key_from_scan(info.scanCode as u16, extended)
                .or_else(|| keymap::key_from_scan(info.scanCode as u16, !extended))
        } else {
            None
        }
        .or_else(|| keymap::key_from_vk(info.vkCode));
        if let Some(key) = key {
            emit(ListenerEvent::Input(InputEvent {
                key,
                down,
                synthetic: info.flags & LLKHF_INJECTED != 0,
                own: info.dwExtraInfo == OWN_INPUT_TAG,
            }));
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        let xbutton = || if (info.mouseData >> 16) & 0xFFFF == 1 { Key::MouseBack } else { Key::MouseForward };
        let event = match wparam as u32 {
            WM_LBUTTONDOWN => Some((Key::MouseLeft, true)),
            WM_LBUTTONUP => Some((Key::MouseLeft, false)),
            WM_RBUTTONDOWN => Some((Key::MouseRight, true)),
            WM_RBUTTONUP => Some((Key::MouseRight, false)),
            WM_MBUTTONDOWN => Some((Key::MouseMiddle, true)),
            WM_MBUTTONUP => Some((Key::MouseMiddle, false)),
            WM_XBUTTONDOWN => Some((xbutton(), true)),
            WM_XBUTTONUP => Some((xbutton(), false)),
            _ => None,
        };
        if let Some((key, down)) = event {
            emit(ListenerEvent::Input(InputEvent {
                key,
                down,
                synthetic: info.flags & LLMHF_INJECTED != 0,
                own: info.dwExtraInfo == OWN_INPUT_TAG,
            }));
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

/// Posted to the hook thread when the need for the mouse hook changed.
const WM_SYNC_MOUSE: u32 = WM_APP + 1;

struct Hooks {
    keyboard: HHOOK,
    /// Null while the mouse is not watched.
    mouse: HHOOK,
}

impl Hooks {
    fn install(mouse: bool) -> Result<Hooks, String> {
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0);
            if keyboard.is_null() {
                return Err(format!(
                    "keyboard hook refused (error {})",
                    windows_sys::Win32::Foundation::GetLastError()
                ));
            }
            let mut hooks = Hooks { keyboard, mouse: std::ptr::null_mut() };
            hooks.set_mouse(mouse)?;
            Ok(hooks)
        }
    }

    /// Adds or removes the mouse hook. Returns true if that changed anything.
    fn set_mouse(&mut self, wanted: bool) -> Result<bool, String> {
        if wanted != self.mouse.is_null() {
            return Ok(false);
        }
        unsafe {
            if wanted {
                let module = GetModuleHandleW(std::ptr::null());
                self.mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0);
                if self.mouse.is_null() {
                    return Err(format!(
                        "mouse hook refused (error {})",
                        windows_sys::Win32::Foundation::GetLastError()
                    ));
                }
            } else {
                UnhookWindowsHookEx(self.mouse);
                self.mouse = std::ptr::null_mut();
            }
        }
        Ok(true)
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        unsafe {
            UnhookWindowsHookEx(self.keyboard);
            if !self.mouse.is_null() {
                UnhookWindowsHookEx(self.mouse);
            }
        }
    }
}

/// True while the normal user desktop receives input (false on the secure
/// desktop used by UAC prompts and the lock screen).
fn on_user_desktop() -> bool {
    unsafe {
        let desk = OpenInputDesktop(0, 0, 0x0001);
        if desk.is_null() {
            return false;
        }
        let mut name = [0u16; 64];
        let mut needed = 0u32;
        let ok = GetUserObjectInformationW(
            desk,
            UOI_NAME,
            name.as_mut_ptr() as *mut _,
            (name.len() * 2) as u32,
            &mut needed,
        );
        CloseDesktop(desk);
        if ok == 0 {
            return false;
        }
        let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        String::from_utf16_lossy(&name[..len]).eq_ignore_ascii_case("Default")
    }
}

pub struct HookListener {
    thread: Option<JoinHandle<()>>,
    thread_id: Arc<AtomicU32>,
    running: Arc<AtomicBool>,
    want_mouse: Arc<AtomicBool>,
}

impl HookListener {
    pub fn new() -> Self {
        Self {
            thread: None,
            thread_id: Arc::new(AtomicU32::new(0)),
            running: Arc::new(AtomicBool::new(false)),
            want_mouse: Arc::new(AtomicBool::new(true)),
        }
    }
}

impl HotkeyListener for HookListener {
    fn start(&mut self, sink: InputSink) -> Result<(), ListenerError> {
        if self.is_running() {
            self.stop();
        }
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let thread_id = self.thread_id.clone();
        let running = self.running.clone();
        let want_mouse = self.want_mouse.clone();
        let handle = std::thread::Builder::new()
            .name("hotkey-hooks".into())
            .spawn(move || {
                SINK.with(|cell| *cell.borrow_mut() = Some(sink));
                // Create this thread's message queue before anyone can post to it.
                let mut msg: MSG = unsafe { std::mem::zeroed() };
                unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE) };
                thread_id.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
                let mut hooks = match Hooks::install(want_mouse.load(Ordering::SeqCst)) {
                    Ok(h) => {
                        let _ = ready_tx.send(Ok(()));
                        Some(h)
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                running.store(true, Ordering::SeqCst);
                let mut on_desktop = on_user_desktop();
                let mut next_check = Instant::now() + DESKTOP_CHECK;
                'outer: loop {
                    unsafe {
                        MsgWaitForMultipleObjects(
                            0,
                            std::ptr::null(),
                            0,
                            DESKTOP_CHECK.as_millis() as u32,
                            QS_ALLINPUT,
                        );
                        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                            if msg.message == WM_QUIT {
                                break 'outer;
                            }
                            if msg.message == WM_SYNC_MOUSE {
                                if let Some(hooks) = hooks.as_mut() {
                                    match hooks.set_mouse(want_mouse.load(Ordering::SeqCst)) {
                                        // Buttons pressed or released meanwhile were not seen.
                                        Ok(true) => emit(ListenerEvent::Resync),
                                        Ok(false) => {}
                                        Err(e) => log::error!("{e}"),
                                    }
                                }
                            }
                        }
                    }
                    if Instant::now() >= next_check {
                        next_check = Instant::now() + DESKTOP_CHECK;
                        let now_on_desktop = on_user_desktop();
                        if now_on_desktop && !on_desktop {
                            log::info!("input desktop is back: reinstalling hooks");
                            hooks = None;
                            match Hooks::install(want_mouse.load(Ordering::SeqCst)) {
                                Ok(h) => hooks = Some(h),
                                Err(e) => log::error!("hook reinstall failed: {e}"),
                            }
                            emit(ListenerEvent::Resync);
                        }
                        on_desktop = now_on_desktop;
                    }
                }
                drop(hooks);
                SINK.with(|cell| *cell.borrow_mut() = None);
                running.store(false, Ordering::SeqCst);
            })
            .map_err(|e| ListenerError(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => {
                self.thread = Some(handle);
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(ListenerError(e))
            }
            Err(_) => Err(ListenerError("hook thread ended unexpectedly".into())),
        }
    }

    fn stop(&mut self) {
        let id = self.thread_id.swap(0, Ordering::SeqCst);
        if id != 0 {
            unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }

    fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn watch_mouse(&mut self, needed: bool) {
        if self.want_mouse.swap(needed, Ordering::SeqCst) != needed {
            let id = self.thread_id.load(Ordering::SeqCst);
            if id != 0 {
                unsafe { PostThreadMessageW(id, WM_SYNC_MOUSE, 0, 0) };
            }
        }
    }
}

impl Drop for HookListener {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::Hooks;

    #[test]
    fn the_mouse_hook_comes_and_goes_without_touching_the_keyboard_one() {
        let mut hooks = Hooks::install(false).expect("keyboard hook");
        assert!(hooks.mouse.is_null());
        assert_eq!(hooks.set_mouse(false), Ok(false));
        assert_eq!(hooks.set_mouse(true), Ok(true));
        assert!(!hooks.mouse.is_null());
        assert_eq!(hooks.set_mouse(true), Ok(false));
        assert_eq!(hooks.set_mouse(false), Ok(true));
        assert!(hooks.mouse.is_null() && !hooks.keyboard.is_null());
    }
}
