//! Global hotkeys through a listen-only `CGEventTap` (needs the Input
//! Monitoring permission). The tap runs on its own thread's run loop; macOS
//! disables slow taps, so the callback only forwards events, and a disabled
//! tap is re-enabled from the loop.

use super::keymap;
use crate::OWN_INPUT_TAG;
use clicker_core::hotkey::InputEvent;
use clicker_core::keys::Key;
use clicker_core::platform::{HotkeyListener, InputSink, ListenerError, ListenerEvent};
use core_foundation::runloop::{kCFRunLoopCommonModes, kCFRunLoopDefaultMode, CFRunLoop};
use core_graphics::event::{
    CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType, CallbackResult, EventField,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// `kCGEventSourceUnixProcessID`: the pid that posted the event (0 for hardware).
const SOURCE_PID_FIELD: u32 = 41;

pub struct TapListener {
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl TapListener {
    pub fn new() -> Self {
        Self { thread: None, stop: Arc::new(AtomicBool::new(false)), running: Arc::new(AtomicBool::new(false)) }
    }
}

fn mouse_key(kind: CGEventType, button_number: i64) -> Option<(Key, bool)> {
    let other = || match button_number {
        2 => Some(Key::MouseMiddle),
        3 => Some(Key::MouseBack),
        4 => Some(Key::MouseForward),
        _ => None,
    };
    match kind {
        CGEventType::LeftMouseDown => Some((Key::MouseLeft, true)),
        CGEventType::LeftMouseUp => Some((Key::MouseLeft, false)),
        CGEventType::RightMouseDown => Some((Key::MouseRight, true)),
        CGEventType::RightMouseUp => Some((Key::MouseRight, false)),
        CGEventType::OtherMouseDown => other().map(|k| (k, true)),
        CGEventType::OtherMouseUp => other().map(|k| (k, false)),
        _ => None,
    }
}

impl HotkeyListener for TapListener {
    fn start(&mut self, sink: InputSink) -> Result<(), ListenerError> {
        self.stop();
        self.stop.store(false, Ordering::SeqCst);
        let stop = self.stop.clone();
        let running = self.running.clone();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let thread = std::thread::Builder::new()
            .name("hotkey-tap".into())
            .spawn(move || {
                let sink = Mutex::new(sink);
                let disabled = Arc::new(AtomicBool::new(false));
                let disabled_in_tap = disabled.clone();
                let own_pid = i64::from(std::process::id());
                let callback = move |_proxy, kind: CGEventType, event: &core_graphics::event::CGEvent| {
                    if matches!(kind, CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput) {
                        disabled_in_tap.store(true, Ordering::SeqCst);
                        return CallbackResult::Keep;
                    }
                    let own = event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA) == OWN_INPUT_TAG as i64;
                    let source_pid = event.get_integer_value_field(SOURCE_PID_FIELD);
                    let synthetic = own || (source_pid != 0 && source_pid != own_pid);
                    let decoded = match kind {
                        CGEventType::KeyDown | CGEventType::KeyUp => {
                            // Auto-repeat key-downs are not new presses.
                            if event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0 {
                                None
                            } else {
                                let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                                keymap::key_from_code(code).map(|k| (k, matches!(kind, CGEventType::KeyDown)))
                            }
                        }
                        CGEventType::FlagsChanged => {
                            let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                            keymap::key_from_code(code).and_then(|k| {
                                keymap::modifier_is_down(k, event.get_flags().bits()).map(|down| (k, down))
                            })
                        }
                        _ => mouse_key(kind, event.get_integer_value_field(EventField::MOUSE_EVENT_BUTTON_NUMBER)),
                    };
                    if let Some((key, down)) = decoded {
                        if let Ok(mut sink) = sink.lock() {
                            sink(ListenerEvent::Input(InputEvent { key, down, synthetic, own }));
                        }
                    }
                    CallbackResult::Keep
                };
                let tap = match CGEventTap::new(
                    CGEventTapLocation::HID,
                    CGEventTapPlacement::HeadInsertEventTap,
                    CGEventTapOptions::ListenOnly,
                    vec![
                        CGEventType::KeyDown,
                        CGEventType::KeyUp,
                        CGEventType::FlagsChanged,
                        CGEventType::LeftMouseDown,
                        CGEventType::LeftMouseUp,
                        CGEventType::RightMouseDown,
                        CGEventType::RightMouseUp,
                        CGEventType::OtherMouseDown,
                        CGEventType::OtherMouseUp,
                    ],
                    callback,
                ) {
                    Ok(tap) => tap,
                    Err(()) => {
                        let _ = ready_tx.send(Err("macOS refused the event tap: grant Input Monitoring".into()));
                        return;
                    }
                };
                let Ok(source) = tap.mach_port().create_runloop_source(0) else {
                    let _ = ready_tx.send(Err("cannot attach the event tap".into()));
                    return;
                };
                let run_loop = CFRunLoop::get_current();
                unsafe { run_loop.add_source(&source, kCFRunLoopCommonModes) };
                tap.enable();
                running.store(true, Ordering::SeqCst);
                let _ = ready_tx.send(Ok(()));
                while !stop.load(Ordering::SeqCst) {
                    unsafe {
                        CFRunLoop::run_in_mode(kCFRunLoopDefaultMode, Duration::from_millis(250), true);
                    }
                    if disabled.swap(false, Ordering::SeqCst) {
                        log::warn!("event tap was disabled by the system; re-enabling");
                        tap.enable();
                    }
                }
                running.store(false, Ordering::SeqCst);
            })
            .map_err(|e| ListenerError(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => {
                self.thread = Some(thread);
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(ListenerError(e))
            }
            Err(_) => Err(ListenerError("event tap thread ended".into())),
        }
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

impl Drop for TapListener {
    fn drop(&mut self) {
        self.stop();
    }
}
