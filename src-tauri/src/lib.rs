//! The desktop app. The engine and the OS layers live in `clicker-core` and
//! `clicker-platform`; this crate wires them to windows, a tray and the UI.

mod apply;
pub mod brand;
mod commands;
mod fit;
mod icon;
mod input;
mod logging;
mod runner;
mod state;
mod store;
mod tray;
mod views;

use clicker_core::platform::Point;
use clicker_core::StopReason;
use clicker_platform::paths::{slug, AppPaths};
use clicker_platform::Platform;
use state::{lock, Core, Shared};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Manager, RunEvent, WindowEvent};

/// Stops clicking, saves everything and exits. Safe to call more than once.
pub(crate) fn quit(core: &Shared) {
    if core.quitting.swap(true, Ordering::SeqCst) {
        return;
    }
    log::info!("quitting");
    core.runner.stop_and_wait(StopReason::Shutdown, Duration::from_secs(2));
    log::debug!("quit: runner stopped");
    lock(&core.listener).stop();
    log::debug!("quit: listener stopped");
    if let Ok(mut injector) = core.injector.lock() {
        injector.release_all();
    }
    core.store.flush();
    log::debug!("quit: settings saved");
    log::logger().flush();
    // Everything worth keeping is saved: if the event loop does not wind
    // down promptly (a webview busy in teardown), end the process anyway so
    // installers and the updater never wait on us.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(3));
        log::warn!("the event loop did not finish in time; exiting");
        log::logger().flush();
        std::process::exit(0);
    });
    core.handle.exit(0);
    log::debug!("quit: exit requested");
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

const PAGES: [&str; 5] = ["simple", "advanced", "zones", "points", "settings"];

/// The macro may appear only once: on macOS it embeds Info.plist under a fixed
/// symbol name, and a second copy does not compile.
fn context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

/// `--page settings` opens the app on that page (shortcuts, screenshots).
fn page_arg(args: &[String]) -> Option<String> {
    let at = args.iter().position(|a| a == "--page")?;
    args.get(at + 1).filter(|p| PAGES.contains(&p.as_str())).cloned()
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    // `--quit` asks a running instance to exit (used by the installers). The
    // single-instance plugin forwards it; with no instance there is nothing to do.
    let quit_request = has_flag(&args, "--quit");

    let paths = AppPaths::resolve(brand::NAME);
    // A portable copy is updated where it is, not installed elsewhere.
    let portable_exe = if paths.portable { std::env::current_exe().ok() } else { None };
    // Its web view cache stays in the Data folder too. WebView2 reads this
    // variable when the first window is created.
    #[cfg(windows)]
    if paths.portable {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", paths.config.join("WebView"));
    }
    let log_file = logging::init(&paths.logs, &slug(brand::NAME));
    if !quit_request {
        log::info!(
            "{} {} starting ({} {}, portable: {})",
            brand::NAME,
            brand::VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH,
            paths.portable
        );
    }

    // By default the window library reads the raw keyboard while one of our
    // windows is in front, and Windows then stops calling the hotkey's hook.
    let builder = tauri::Builder::default().device_event_filter(tauri::DeviceEventFilter::Always);
    let mut builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if let Some(core) = app.try_state::<Shared>() {
            if argv.iter().any(|a| a == "--quit") {
                // Not from inside this callback: it runs within a window
                // message of the single-instance plugin.
                let core = core.inner().clone();
                std::thread::spawn(move || quit(&core));
            } else {
                core.start_hidden.store(false, Ordering::SeqCst);
                views::show_main(&core);
                if let Some(page) = page_arg(&argv) {
                    use tauri::Emitter;
                    let _ = app.emit("navigate", page);
                }
            }
        }
    }));
    if quit_request {
        // Reaching this point means no other instance runs.
        builder.build(context()).map(|app| app.cleanup_before_exit()).ok();
        return;
    }

    let (store, report) = store::Store::load(paths);
    store.apply_install_options();
    let settings = store.settings();

    #[cfg(windows)]
    if settings.behavior.always_run_as_admin
        && !clicker_platform::elevation::is_elevated()
        && !has_flag(&args, "--elevated")
        && clicker_platform::elevation::relaunch_elevated("--elevated").is_ok()
    {
        return;
    }

    builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init());
    if brand::UPDATER {
        let mut updater = tauri_plugin_updater::Builder::new();
        if let Some(exe) = &portable_exe {
            // Read by our own installer; quoted for paths with spaces.
            updater = updater.installer_args([format!("/PORTABLE=\"{}\"", exe.display())]);
        }
        builder = builder.plugin(updater.build());
    }

    let start_hidden = settings.behavior.start_minimized && !report.first_run;
    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::app_ready,
            commands::fit_window,
            commands::set_settings,
            commands::reset_settings,
            commands::export_settings,
            commands::import_settings,
            commands::start_run,
            commands::stop_run,
            commands::toggle_run,
            commands::run_state,
            commands::get_stats,
            commands::reset_stats,
            commands::preset,
            commands::preset_export,
            commands::preset_import,
            commands::set_capturing,
            commands::overlay_open,
            commands::overlay_close,
            commands::overlay_zone,
            commands::overlay_point,
            commands::cursor_position,
            commands::foreground_app,
            commands::running_apps,
            commands::set_tray_labels,
            commands::window_close,
            commands::window_minimize,
            commands::quit_app,
            commands::refresh_capabilities,
            commands::request_permission,
            commands::listener_error,
            commands::retry_listener,
            commands::open_folder,
            commands::read_sound,
            commands::relaunch_elevated,
            commands::benchmark,
            commands::install_input_rule,
        ])
        .setup(move |app| {
            #[cfg(target_os = "linux")]
            if let Some(window) = app.get_webview_window(views::MAIN) {
                views::let_main_shrink(&window);
            }
            let platform = match Platform::new() {
                Ok(p) => p,
                Err(e) => {
                    log::error!("platform unavailable: {e}");
                    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                    app.dialog()
                        .message(format!("{} cannot start on this system:\n{e}", brand::NAME))
                        .kind(MessageDialogKind::Error)
                        .blocking_show();
                    std::process::exit(1);
                }
            };
            log::info!(
                "backend {}; limitations: {:?}",
                platform.capabilities.backend,
                platform.capabilities.limitations
            );
            let core: Shared = Arc::new(Core {
                handle: app.handle().clone(),
                input: input::InputState::new(&settings.hotkeys),
                store: store.clone(),
                injector: platform.injector,
                cursor: platform.cursor,
                screens: platform.screens,
                foreground: platform.foreground,
                capabilities: Mutex::new(platform.capabilities),
                listener: Mutex::new(platform.listener),
                listener_error: Mutex::new(None),
                runner: runner::Runner::default(),
                task_switch: Arc::new(AtomicBool::new(false)),
                start_zones: Mutex::new(Vec::new()),
                tray: tray::TrayState::default(),
                log_file: log_file.clone(),
                quitting: AtomicBool::new(false),
                first_run: report.first_run,
                start_page: page_arg(&args),
                recovered: report.recovered,
                start_hidden: AtomicBool::new(start_hidden),
                ui_ready: AtomicBool::new(false),
                home: Default::default(),
            });
            app.manage(core.clone());

            input::start(&core);
            input::spawn_zone_watcher(core.clone());
            if let Err(e) = tray::create(&core) {
                log::warn!("no tray icon: {e}");
            }
            views::restore_position(&core);
            apply::settings_changed(&core, None, &settings, false);
            if settings.behavior.launch_at_login != clicker_platform::autostart::get(brand::NAME) {
                apply::set_autostart(settings.behavior.launch_at_login);
            }

            // If the UI fails to report in, show the window anyway.
            let watchdog = core.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                if !watchdog.ui_ready.load(Ordering::SeqCst) && !watchdog.start_hidden.load(Ordering::SeqCst) {
                    log::warn!("the UI did not report ready; showing the window");
                    views::show_main(&watchdog);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != views::MAIN {
                return;
            }
            let Some(core) = window.try_state::<Shared>() else { return };
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    if core.store.settings().behavior.close_to_tray {
                        views::hide_main(&core);
                    } else {
                        quit(&core);
                    }
                }
                WindowEvent::Moved(position) => {
                    views::update_main_rect(&core);
                    if window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false) {
                        let Point { x, y } = core.home.of(Point { x: position.x, y: position.y });
                        core.store.update_settings(|s| {
                            s.behavior.window_position.x = x;
                            s.behavior.window_position.y = y;
                            s.behavior.window_position.valid = true;
                        });
                    }
                }
                WindowEvent::Resized(_) | WindowEvent::Focused(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    views::update_main_rect(&core);
                }
                _ => {}
            }
        })
        .build(context())
        .expect("error while building the app");

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { code, .. } = &event {
            log::debug!("exit requested (code {code:?})");
        }
        if let RunEvent::Exit = event {
            log::debug!("event loop finished");
        }
        if let RunEvent::ExitRequested { code: None, api, .. } = event {
            // Closing helper windows must never end the app.
            let quitting = handle.try_state::<Shared>().is_none_or(|c| c.quitting.load(Ordering::SeqCst));
            if !quitting {
                api.prevent_exit();
            }
        }
    });
}
