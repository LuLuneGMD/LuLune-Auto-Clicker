//! Notification-area icon and menu. Labels come from the UI so they follow
//! the chosen language.

use crate::runner::{self, Origin};
use crate::state::{lock, Shared};
use crate::{brand, icon, views};
use serde::Deserialize;
use std::sync::Mutex;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayLabels {
    pub show: String,
    pub hide: String,
    pub start: String,
    pub stop: String,
    pub quit: String,
    pub idle: String,
    pub running: String,
}

impl Default for TrayLabels {
    fn default() -> Self {
        Self {
            show: "Show window".into(),
            hide: "Hide window".into(),
            start: "Start clicking".into(),
            stop: "Stop clicking".into(),
            quit: "Quit".into(),
            idle: "Idle".into(),
            running: "Clicking".into(),
        }
    }
}

struct Items {
    icon: TrayIcon<Wry>,
    window: MenuItem<Wry>,
    run: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

#[derive(Default)]
pub struct TrayState {
    items: Mutex<Option<Items>>,
    pub labels: Mutex<TrayLabels>,
    /// The plain icon, and whether the one on screen has the running badge.
    image: Mutex<Option<Image<'static>>>,
    badged: Mutex<Option<bool>>,
}

pub fn create(core: &Shared) -> tauri::Result<()> {
    let app = &core.handle;
    let labels = lock(&core.tray.labels).clone();
    let window = MenuItem::with_id(app, "window", &labels.hide, true, None::<&str>)?;
    let run = MenuItem::with_id(app, "run", &labels.start, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", &labels.quit, true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&window, &run, &separator, &quit])?;
    let menu_core = core.clone();
    let click_core = core.clone();
    let icon = TrayIconBuilder::with_id("main")
        .icon(crate::icon::base())
        .tooltip(brand::NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |_app, event| match event.id.as_ref() {
            "window" => views::toggle_main(&menu_core),
            "run" => {
                let _ = runner::toggle(&menu_core, Origin::Tray);
            }
            "quit" => crate::quit(&menu_core),
            _ => {}
        })
        .on_tray_icon_event(move |_tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                views::show_main(&click_core);
            }
        })
        .build(app)?;
    *lock(&core.tray.items) = Some(Items { icon, window, run, quit });
    refresh(core);
    Ok(())
}

/// Updates labels, tooltip and icon to the current state.
pub fn refresh(core: &Shared) {
    let items = lock(&core.tray.items);
    let Some(items) = items.as_ref() else { return };
    let labels = lock(&core.tray.labels).clone();
    let running = core.runner.is_running();
    let visible = main_visible(&core.handle);
    let _ = items.window.set_text(if visible { &labels.hide } else { &labels.show });
    let _ = items.run.set_text(if running { &labels.stop } else { &labels.start });
    let _ = items.quit.set_text(&labels.quit);
    let status = if running { &labels.running } else { &labels.idle };
    let _ = items.icon.set_tooltip(Some(format!("{} — {status}", brand::NAME)));
    // A dot on the icon while clicking. Swapped only when the state changes.
    let mut badged = lock(&core.tray.badged);
    if *badged != Some(running) {
        if let Some(image) = lock(&core.tray.image).as_ref() {
            let shown = if running { icon::with_running_badge(image) } else { image.clone() };
            let _ = items.icon.set_icon(Some(shown));
            *badged = Some(running);
        }
    }
}

pub fn set_icon(core: &Shared, image: Image<'static>) {
    *lock(&core.tray.image) = Some(image);
    *lock(&core.tray.badged) = None;
    refresh(core);
}

fn main_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false)
}
