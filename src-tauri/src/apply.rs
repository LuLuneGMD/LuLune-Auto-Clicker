//! Side effects of a settings change: hotkeys, windows, icon, login item.

use crate::state::Shared;
use crate::{icon, input, tray, views};
use clicker_core::settings::Settings;
use clicker_core::StopReason;
use serde::Serialize;
use tauri::{Emitter, Manager};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Changed<'a> {
    settings: &'a Settings,
    /// True when the change did not come from the main window itself.
    external: bool,
}

pub fn settings_changed(core: &Shared, old: Option<&Settings>, new: &Settings, external: bool) {
    core.input.configure(&new.hotkeys);
    input::sync_mouse(core);
    input::refresh_start_zones(core);

    let windows = [views::MAIN, views::OVERLAY, views::INDICATOR];
    for label in windows {
        if let Some(w) = core.handle.get_webview_window(label) {
            let _ = w.set_content_protected(new.behavior.hide_from_capture);
            if label == views::MAIN {
                let _ = w.set_always_on_top(new.behavior.always_on_top);
            }
        }
    }

    let icon_changed = old.is_none_or(|o| {
        o.appearance.accent != new.appearance.accent || o.appearance.tint_app_icon != new.appearance.tint_app_icon
    });
    if icon_changed {
        apply_icon(core, new);
    }

    if let Some(old) = old {
        if old.behavior.launch_at_login != new.behavior.launch_at_login {
            set_autostart(new.behavior.launch_at_login);
        }
        if core.runner.is_running() && old.snapshot() != new.snapshot() {
            core.runner.stop(Some(StopReason::SettingsChanged));
        }
        if old.indicator != new.indicator || old.behavior.hide_from_capture != new.behavior.hide_from_capture {
            views::sync_indicator(core);
        }
    }

    let _ = core.handle.emit("settings-changed", Changed { settings: new, external });
}

pub fn set_autostart(enabled: bool) {
    if let Err(e) = clicker_platform::autostart::set(crate::brand::NAME, enabled) {
        log::warn!("cannot change launch at login: {e}");
    }
}

pub fn apply_icon(core: &Shared, settings: &Settings) {
    let image = if settings.appearance.tint_app_icon {
        icon::parse_hex(&settings.appearance.accent).map_or_else(icon::base, icon::tinted)
    } else {
        icon::base()
    };
    if let Some(w) = core.handle.get_webview_window(views::MAIN) {
        let _ = w.set_icon(image.clone());
    }
    #[cfg(target_os = "macos")]
    {
        // The Dock shows the bundle's icon unless told otherwise.
        let png = if settings.appearance.tint_app_icon { encode_png(&image) } else { None };
        let _ = core.handle.run_on_main_thread(move || {
            clicker_platform::set_dock_icon_png(png.as_deref());
        });
    }
    tray::set_icon(core, image);
}

#[cfg(target_os = "macos")]
fn encode_png(image: &tauri::image::Image<'_>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(image.rgba()).ok()?;
    writer.finish().ok()?;
    Some(out)
}
