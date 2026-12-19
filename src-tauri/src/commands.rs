//! Everything the UI can ask of the app.

use crate::runner::{self, Origin, RunState};
use crate::state::{lock, Shared};
use crate::tray::TrayLabels;
use crate::views::{self, OverlayMode};
use crate::{apply, brand, fit};
use clicker_core::platform::{Point, Rect};
use clicker_core::presets;
use clicker_core::settings::{ClickPoint, Settings, Zone};
use clicker_core::stats::{Day, Stats};
use clicker_platform::{Capabilities, Permission};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, State};

type Core<'a> = State<'a, Shared>;
type Res<T> = Result<T, String>;

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn today() -> String {
    clicker_core::dates::local_date(now_secs() as i64, clicker_platform::utc_offset_secs())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrandInfo {
    name: &'static str,
    version: &'static str,
    publisher: &'static str,
    accent: &'static str,
    website: &'static str,
    repository: &'static str,
    updater: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsInfo {
    config: String,
    logs: String,
    log_file: String,
    portable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    settings: Settings,
    capabilities: Capabilities,
    listener_error: Option<String>,
    brand: BrandInfo,
    run: RunState,
    master: bool,
    paths: PathsInfo,
    first_run: bool,
    recovered: bool,
    elevated: bool,
    start_page: Option<String>,
}

#[tauri::command]
pub fn get_bootstrap(core: Core) -> Bootstrap {
    Bootstrap {
        settings: core.store.settings(),
        capabilities: lock(&core.capabilities).clone(),
        listener_error: lock(&core.listener_error).clone(),
        brand: BrandInfo {
            name: brand::NAME,
            version: brand::VERSION,
            publisher: brand::PUBLISHER,
            accent: brand::ACCENT,
            website: brand::WEBSITE,
            repository: brand::REPOSITORY,
            updater: brand::UPDATER,
        },
        run: core.runner.state(),
        master: core.input.master_enabled(),
        paths: PathsInfo {
            config: core.store.paths.config.display().to_string(),
            logs: core.store.paths.logs.display().to_string(),
            log_file: core.log_file.display().to_string(),
            portable: core.store.paths.portable,
        },
        first_run: core.first_run,
        recovered: core.recovered,
        elevated: clicker_platform::elevation::is_elevated(),
        start_page: core.start_page.clone(),
    }
}

/// Called once the UI has painted, so the window never flashes blank.
#[tauri::command]
pub fn app_ready(core: Core) {
    if !core.ui_ready.swap(true, Ordering::SeqCst) {
        log::info!("interface ready");
    }
    if !core.start_hidden.load(Ordering::SeqCst) {
        views::show_main(&core);
    }
}

/// Sizes the window to its page, in logical pixels. Returns the size it got.
#[tauri::command]
pub fn fit_window(core: Core, width: f64, height: f64) -> Res<(f64, f64)> {
    let sane = |v: f64| v.is_finite() && (100.0..=20_000.0).contains(&v);
    if !sane(width) || !sane(height) {
        return Err(format!("invalid window size {width} x {height}"));
    }
    Ok(fit::fit_main(&core, width, height))
}

#[tauri::command]
pub fn set_settings(core: Core, settings: Settings) -> Settings {
    let old = core.store.settings();
    let new = core.store.replace_settings(settings);
    apply::settings_changed(&core, Some(&old), &new, false);
    new
}

#[tauri::command]
pub fn reset_settings(core: Core) -> Settings {
    let old = core.store.settings();
    let mut fresh = Settings::default();
    // Keep what describes this machine rather than preferences.
    fresh.behavior.onboarding_done = old.behavior.onboarding_done;
    fresh.behavior.window_position = old.behavior.window_position;
    let new = core.store.replace_settings(fresh);
    apply::settings_changed(&core, Some(&old), &new, true);
    new
}

#[tauri::command]
pub fn export_settings(core: Core, path: String) -> Res<()> {
    let bytes = serde_json::to_vec_pretty(&core.store.settings()).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_settings(core: Core, path: String) -> Res<Settings> {
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let (settings, ok) = Settings::from_json(&text);
    if !ok {
        return Err("invalid".into());
    }
    let old = core.store.settings();
    let new = core.store.replace_settings(settings);
    apply::settings_changed(&core, Some(&old), &new, true);
    Ok(new)
}

// -- runs --------------------------------------------------------------------

#[tauri::command]
pub fn start_run(core: Core) -> Res<()> {
    runner::start(&core, Origin::Ui)
}

#[tauri::command]
pub fn stop_run(core: Core) {
    core.runner.stop(None);
}

#[tauri::command]
pub fn toggle_run(core: Core) -> Res<()> {
    runner::toggle(&core, Origin::Ui)
}

#[tauri::command]
pub fn run_state(core: Core) -> RunState {
    core.runner.state()
}

// -- stats -------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsView {
    stats: Stats,
    today: String,
    series: Vec<(String, Day)>,
    streak: u32,
}

#[tauri::command]
pub fn get_stats(core: Core) -> StatsView {
    let stats = core.store.stats();
    let today = today();
    StatsView { series: stats.series(&today, 30), streak: stats.streak(&today), stats, today }
}

#[tauri::command]
pub fn reset_stats(core: Core) {
    core.store.reset_stats();
    let _ = core.handle.emit("stats-changed", ());
}

// -- presets -----------------------------------------------------------------

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PresetAction {
    Create { name: String },
    Overwrite { id: String },
    Apply { id: String },
    Rename { id: String, name: String },
    Duplicate { id: String },
    Delete { id: String },
    Reorder { ids: Vec<String> },
}

#[tauri::command]
pub fn preset(core: Core, action: PresetAction) -> Res<Settings> {
    let old = core.store.settings();
    let now = now_secs();
    let (result, new) = core.store.update_settings(|s| match action {
        PresetAction::Create { name } => presets::create(s, &name, now).map(|_| ()),
        PresetAction::Overwrite { id } => presets::overwrite(s, &id, now),
        PresetAction::Apply { id } => presets::apply(s, &id),
        PresetAction::Rename { id, name } => presets::rename(s, &id, &name),
        PresetAction::Duplicate { id } => presets::duplicate(s, &id, now).map(|_| ()),
        PresetAction::Delete { id } => presets::delete(s, &id),
        PresetAction::Reorder { ids } => {
            presets::reorder(s, &ids);
            Ok(())
        }
    });
    result.map_err(|e| e.to_string())?;
    apply::settings_changed(&core, Some(&old), &new, false);
    Ok(new)
}

#[tauri::command]
pub fn preset_export(core: Core, ids: Vec<String>, path: String) -> Res<()> {
    let text = presets::export(&core.store.settings(), &ids);
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct Imported {
    count: usize,
    settings: Settings,
}

#[tauri::command]
pub fn preset_import(core: Core, path: String) -> Res<Imported> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let old = core.store.settings();
    let now = now_secs();
    let (count, settings) = core.store.update_settings(|s| presets::import(s, &text, now));
    let count = count.map_err(|e| e.to_string())?;
    apply::settings_changed(&core, Some(&old), &settings, false);
    Ok(Imported { count, settings })
}

// -- hotkey capture, overlay, picking -----------------------------------------

#[tauri::command]
pub fn set_capturing(core: Core, capturing: bool) {
    crate::input::set_capturing(&core, capturing);
}

#[tauri::command]
pub fn overlay_open(core: Core, mode: OverlayMode, zone_id: Option<String>) -> Res<()> {
    views::open_overlay(&core, mode, zone_id)
}

#[tauri::command]
pub fn overlay_close(core: Core) {
    views::close_overlay(&core);
}

#[tauri::command]
pub fn overlay_zone(core: Core, rect: Rect, zone_id: Option<String>) -> Settings {
    let old = core.store.settings();
    let ((), new) = core.store.update_settings(|s| {
        s.zones.enabled = true;
        match zone_id.and_then(|id| s.zones.list.iter_mut().find(|z| z.id == id)) {
            Some(zone) => {
                zone.x = rect.x;
                zone.y = rect.y;
                zone.width = rect.width;
                zone.height = rect.height;
            }
            None => s.zones.list.push(Zone {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
                ..Zone::default()
            }),
        }
    });
    apply::settings_changed(&core, Some(&old), &new, true);
    new
}

#[tauri::command]
pub fn overlay_point(core: Core, x: i32, y: i32) -> Settings {
    let old = core.store.settings();
    let ((), new) = core.store.update_settings(|s| {
        s.points.enabled = true;
        let (clicks, radius) = (s.points.new_clicks, s.points.new_radius);
        s.points.list.push(ClickPoint { x, y, clicks, radius, ..ClickPoint::default() });
    });
    apply::settings_changed(&core, Some(&old), &new, true);
    new
}

#[tauri::command]
pub fn cursor_position(core: Core) -> Option<Point> {
    core.cursor.cursor()
}

#[tauri::command]
pub fn foreground_app(core: Core) -> Option<String> {
    core.foreground.foreground().map(|a| a.name)
}

#[tauri::command]
pub async fn running_apps() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(clicker_platform::running_apps).await.unwrap_or_default()
}

// -- window, tray, system ------------------------------------------------------

#[tauri::command]
pub fn set_tray_labels(core: Core, labels: TrayLabels) {
    *lock(&core.tray.labels) = labels;
    crate::tray::refresh(&core);
}

#[tauri::command]
pub fn window_close(core: Core) {
    if core.store.settings().behavior.close_to_tray {
        views::hide_main(&core);
    } else {
        crate::quit(&core);
    }
}

#[tauri::command]
pub fn window_minimize(core: Core) {
    if core.store.settings().behavior.minimize_to_tray {
        views::hide_main(&core);
    } else if let Some(w) = views::main_window(&core) {
        let _ = w.minimize();
    }
}

#[tauri::command]
pub fn quit_app(core: Core) {
    crate::quit(&core);
}

#[tauri::command]
pub fn refresh_capabilities(core: Core) -> Capabilities {
    let missing = clicker_platform::missing_permissions();
    let was_missing = !lock(&core.capabilities).missing_permissions.is_empty();
    lock(&core.capabilities).missing_permissions = missing.clone();
    if was_missing && missing.is_empty() {
        crate::input::restart_listener(&core);
    }
    lock(&core.capabilities).clone()
}

#[tauri::command]
pub fn request_permission(permission: Permission) {
    clicker_platform::request_permission(permission);
}

#[tauri::command]
pub fn listener_error(core: Core) -> Option<String> {
    lock(&core.listener_error).clone()
}

#[tauri::command]
pub fn retry_listener(core: Core) -> Option<String> {
    crate::input::restart_listener(&core);
    lock(&core.listener_error).clone()
}

#[tauri::command]
pub fn open_folder(core: Core, kind: String) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    let path = match kind.as_str() {
        "logs" => core.store.paths.logs.clone(),
        _ => core.store.paths.config.clone(),
    };
    let _ = std::fs::create_dir_all(&path);
    core.handle.opener().open_path(path.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

/// Bytes of a user-chosen sound file (played by the UI).
#[tauri::command]
pub fn read_sound(path: String) -> Res<tauri::ipc::Response> {
    const MAX: u64 = 8 << 20;
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > MAX {
        return Err("too large".into());
    }
    std::fs::read(&path).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn relaunch_elevated(core: Core) -> Res<()> {
    clicker_platform::elevation::relaunch_elevated("--elevated").map_err(|e| e.to_string())?;
    crate::quit(&core);
    Ok(())
}

#[tauri::command]
pub async fn benchmark(
    core: Core<'_>,
    rate: f64,
    randomize: Option<f64>,
    seconds: f64,
) -> Res<clicker_platform::bench::BenchResult> {
    if core.runner.is_running() {
        return Err("busy".into());
    }
    let seconds = seconds.clamp(1.0, 30.0);
    let rate = rate.clamp(1.0, 1000.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _priority = clicker_platform::ClickPriority::enter();
        clicker_platform::bench::measure(rate, randomize, seconds)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Linux: installs the udev rule that gives the session user access to
/// /dev/uinput and input devices (asks for the admin password through polkit).
#[tauri::command]
pub async fn install_input_rule() -> Res<()> {
    #[cfg(target_os = "linux")]
    {
        let rule = include_str!("../../packaging/linux/70-rustclicker.rules");
        let slug = clicker_platform::paths::slug(brand::NAME);
        let tmp = std::env::temp_dir().join(format!("70-{slug}.rules"));
        std::fs::write(&tmp, rule).map_err(|e| e.to_string())?;
        let script = format!(
            "install -m 644 '{}' /etc/udev/rules.d/70-{slug}.rules && modprobe uinput; udevadm control --reload-rules && udevadm trigger",
            tmp.display()
        );
        let status = tauri::async_runtime::spawn_blocking(move || {
            std::process::Command::new("pkexec").args(["sh", "-c", &script]).status()
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("pkexec exited with {status}"))
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("only needed on Linux".into())
    }
}
