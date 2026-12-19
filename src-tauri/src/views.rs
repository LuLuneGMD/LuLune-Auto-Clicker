//! The windows: the main window, the on-screen overlay (stop-area preview,
//! zone drawing, point picking) and the small running indicator.
//!
//! The overlay and the indicator are created when needed and destroyed when
//! hidden, so an idle app holds a single web view.

use crate::state::{lock, Shared};
use crate::tray;
use clicker_core::platform::Rect;
use clicker_core::settings::Corner;
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tauri::{
    LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const MAIN: &str = "main";
pub const OVERLAY: &str = "overlay";
pub const INDICATOR: &str = "indicator";

/// macOS reports the cursor and the screens in points; the other systems in pixels.
fn platform_is_logical() -> bool {
    cfg!(target_os = "macos")
}

pub fn main_window(core: &Shared) -> Option<WebviewWindow> {
    core.handle.get_webview_window(MAIN)
}

/// Main window bounds in the platform's cursor coordinates.
pub fn update_main_rect(core: &Shared) {
    let rect = main_window(core).and_then(|w| {
        if !w.is_visible().unwrap_or(false) {
            return None;
        }
        let pos = w.outer_position().ok()?;
        let size = w.outer_size().ok()?;
        if platform_is_logical() {
            let scale = w.scale_factor().unwrap_or(1.0);
            let p = pos.to_logical::<f64>(scale);
            let s = size.to_logical::<f64>(scale);
            Some(Rect::new(p.x as i32, p.y as i32, s.width as i32, s.height as i32))
        } else {
            Some(Rect::new(pos.x, pos.y, size.width as i32, size.height as i32))
        }
    });
    *lock(&core.input.main_rect) = rect;
}

/// GTK gives a fixed-size window the larger of its default size and the size
/// asked for, which would leave the simple page as tall as the window was
/// created. Without any default size it ignores the size asked for, hence 1.
#[cfg(target_os = "linux")]
pub fn let_main_shrink(window: &WebviewWindow) {
    use gtk::prelude::GtkWindowExt;
    match window.gtk_window() {
        Ok(w) => w.set_default_size(1, 1),
        Err(e) => log::warn!("the window keeps its first height: {e}"),
    }
}

/// Gives a window the keyboard.
fn focus(window: &WebviewWindow) {
    if !cfg!(target_os = "linux") {
        let _ = window.set_focus();
        return;
    }
    // On Linux showing a window only queues the work, and a focus request made
    // before it is done is dropped. The page inside needs the focus as well.
    let window = window.clone();
    std::thread::spawn(move || {
        for _ in 0..40 {
            if window.is_visible().unwrap_or(false) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let _ = window.set_focus();
        let webview: &tauri::Webview = window.as_ref();
        let _ = webview.set_focus();
    });
}

pub fn show_main(core: &Shared) {
    if let Some(w) = main_window(core) {
        let _ = w.unminimize();
        let _ = w.show();
        focus(&w);
    }
    update_main_rect(core);
    tray::refresh(core);
}

pub fn hide_main(core: &Shared) {
    if let Some(w) = main_window(core) {
        let _ = w.hide();
    }
    update_main_rect(core);
    tray::refresh(core);
}

pub fn toggle_main(core: &Shared) {
    let visible = main_window(core).and_then(|w| w.is_visible().ok()).unwrap_or(false);
    if visible {
        hide_main(core)
    } else {
        show_main(core)
    }
}

/// Puts the main window back where it was, if that place is still on a screen.
pub fn restore_position(core: &Shared) {
    let settings = core.store.settings();
    let saved = &settings.behavior.window_position;
    if !settings.behavior.remember_window_position || !saved.valid {
        return;
    }
    let Some(w) = main_window(core) else { return };
    let monitors = w.available_monitors().unwrap_or_default();
    let on_screen = monitors.iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        saved.x >= p.x - 40
            && saved.y >= p.y - 10
            && saved.x < p.x + s.width as i32 - 80
            && saved.y < p.y + s.height as i32 - 40
    });
    if on_screen {
        let _ = w.set_position(PhysicalPosition::new(saved.x, saved.y));
    }
}

fn script_for(payload: &serde_json::Value) -> String {
    format!("window.__CLICKER_VIEW__ = {payload};")
}

fn build_tool_window(
    core: &Shared,
    label: &str,
    payload: serde_json::Value,
    interactive: bool,
    // Logical. Linux keeps a fixed-size window at the size it was created with.
    (width, height): (f64, f64),
) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(&core.handle, label, WebviewUrl::App("index.html".into()))
        .title(label)
        .inner_size(width, height)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(interactive)
        .initialization_script(script_for(&payload))
        .build()
}

/// Shows a helper window, letting clicks go through it if asked to.
fn show_tool_window(window: &WebviewWindow, click_through: bool) {
    // On Linux the toolkit panics if asked before the window exists on screen.
    // Elsewhere, asking first means it never catches a click.
    if cfg!(target_os = "linux") {
        let _ = window.show();
        let _ = window.set_ignore_cursor_events(click_through);
    } else {
        let _ = window.set_ignore_cursor_events(click_through);
        let _ = window.show();
    }
}

// -- indicator ---------------------------------------------------------------

/// Shows the indicator while a run is active (if enabled), hides it otherwise.
pub fn sync_indicator(core: &Shared) {
    let settings = core.store.settings();
    let wanted = settings.indicator.enabled && core.runner.is_running() && !core.quitting.load(Ordering::Relaxed);
    let task_core = core.clone();
    let _ = core.handle.run_on_main_thread(move || {
        let core = &task_core;
        let existing = core.handle.get_webview_window(INDICATOR);
        if !wanted {
            if let Some(w) = existing {
                let _ = w.destroy();
            }
            return;
        }
        let i = &settings.indicator;
        let size = f64::from(i.size);
        let (w, h) = ((size * 4.0).max(150.0), size + 20.0);
        let window = match existing {
            Some(w) => w,
            None => {
                let payload = serde_json::json!({ "view": "indicator" });
                match build_tool_window(core, INDICATOR, payload, false, (w, h)) {
                    Ok(w) => w,
                    Err(e) => {
                        log::warn!("cannot create the indicator: {e}");
                        return;
                    }
                }
            }
        };
        let Some(monitor) = window.primary_monitor().ok().flatten() else { return };
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let (ox, oy) = (f64::from(i.offset_x) * scale, f64::from(i.offset_y) * scale);
        let (pw, ph) = (w * scale, h * scale);
        let left = f64::from(area.position.x) + ox;
        let right = f64::from(area.position.x) + f64::from(area.size.width) - ox - pw;
        let top = f64::from(area.position.y) + oy;
        let bottom = f64::from(area.position.y) + f64::from(area.size.height) - oy - ph;
        let (x, y) = match i.corner {
            Corner::TopLeft => (left, top),
            Corner::TopRight => (right, top),
            Corner::BottomLeft => (left, bottom),
            Corner::BottomRight => (right, bottom),
        };
        let _ = window.set_size(PhysicalSize::new(pw.round() as u32, ph.round() as u32));
        let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
        let _ = window.set_content_protected(settings.behavior.hide_from_capture);
        show_tool_window(&window, true);
    });
}

// -- overlay -----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayMode {
    /// Shows corners, edges and zones for a moment; clicks go through.
    Preview,
    /// Drag a rectangle to create or move a zone.
    Zone,
    /// Click to add click points.
    Points,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayContext {
    pub view: &'static str,
    pub mode: OverlayMode,
    pub zone_id: Option<String>,
    /// Top-left of the overlay in platform coordinates.
    pub origin: (i32, i32),
    /// Platform units are CSS pixels (macOS) rather than device pixels.
    pub logical: bool,
    pub monitors: Vec<Rect>,
}

fn desktop_bounds(core: &Shared) -> (Vec<Rect>, Rect) {
    let monitors = core.screens.monitors();
    let bounds = monitors.iter().copied().reduce(|a, b| a.union(&b));
    match bounds {
        Some(b) => (monitors, b),
        None => {
            // Wayland without compositor IPC: cover the primary monitor.
            let rect = core
                .handle
                .primary_monitor()
                .ok()
                .flatten()
                .map(|m| Rect::new(m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
                .unwrap_or(Rect::new(0, 0, 1920, 1080));
            (vec![rect], rect)
        }
    }
}

pub fn open_overlay(core: &Shared, mode: OverlayMode, zone_id: Option<String>) -> Result<(), String> {
    let interactive = mode != OverlayMode::Preview;
    if let Some(existing) = core.handle.get_webview_window(OVERLAY) {
        if !interactive {
            // A preview is already up: let it restart its fade.
            use tauri::Emitter;
            let _ = existing.emit("overlay-refresh", ());
            return Ok(());
        }
        let _ = existing.destroy();
    }
    let (monitors, bounds) = desktop_bounds(core);
    let context = OverlayContext {
        view: "overlay",
        mode,
        zone_id,
        origin: (bounds.x, bounds.y),
        logical: platform_is_logical(),
        monitors,
    };
    let payload = serde_json::to_value(&context).map_err(|e| e.to_string())?;
    let hide_from_capture = core.store.settings().behavior.hide_from_capture;
    if interactive {
        crate::input::set_capturing(core, true);
    }
    let task_core = core.clone();
    core.handle
        .run_on_main_thread(move || {
            let core = &task_core;
            let scale = match core.handle.primary_monitor() {
                Ok(Some(monitor)) if !platform_is_logical() => monitor.scale_factor(),
                _ => 1.0,
            };
            let size = (f64::from(bounds.width) / scale, f64::from(bounds.height) / scale);
            let window = match build_tool_window(core, OVERLAY, payload, interactive, size) {
                Ok(w) => w,
                Err(e) => {
                    log::warn!("cannot create the overlay: {e}");
                    crate::input::set_capturing(core, false);
                    return;
                }
            };
            if platform_is_logical() {
                let _ = window.set_position(LogicalPosition::new(f64::from(bounds.x), f64::from(bounds.y)));
                let _ = window.set_size(LogicalSize::new(f64::from(bounds.width), f64::from(bounds.height)));
            } else {
                let _ = window.set_position(PhysicalPosition::new(bounds.x, bounds.y));
                let _ = window.set_size(PhysicalSize::new(bounds.width as u32, bounds.height as u32));
            }
            let _ = window.set_content_protected(hide_from_capture);
            show_tool_window(&window, !interactive);
            if interactive {
                focus(&window);
            }
        })
        .map_err(|e| e.to_string())
}

pub fn close_overlay(core: &Shared) {
    crate::input::set_capturing(core, false);
    let task_core = core.clone();
    let _ = core.handle.run_on_main_thread(move || {
        if let Some(w) = task_core.handle.get_webview_window(OVERLAY) {
            let _ = w.destroy();
        }
    });
}
