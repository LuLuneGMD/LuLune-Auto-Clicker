//! The borderless window: a WebView2 page (ui.html) talking to Rust over IPC.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, WindowBuilder};
use windows::Win32::Foundation::HWND;
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtWindows};

use super::brand::{compare_versions, ACCENT, NAME, VERSION};
use super::layout::{with_app_folder, Installed, Layout};
use super::ops::{self, Options, Step};
use super::sys::{self, Lang};
use super::{launch, log, payload, text, Args};

const PAGE: &str = include_str!("ui.html");
const LOGO: &str = include_str!("../../../assets/logo.svg");

pub enum Mode {
    Install { existing: Option<Installed> },
    Uninstall { dir: PathBuf },
}

pub struct Config {
    pub mode: Mode,
    pub layout: Layout,
    pub lang: Lang,
    pub args: Args,
    pub options: Options,
    /// Files to delete once the window has closed (a temporary uninstaller).
    pub cleanup: Vec<PathBuf>,
    /// Shown instead of the first screen (e.g. an incomplete installer).
    pub error: Option<String>,
}

enum UserEvent {
    Ipc(String),
    Progress(f32, Step),
    Installed(Result<PathBuf, String>),
    Uninstalled(Result<(), String>),
}

/// Black or white, whichever reads better on the accent colour.
fn text_on(hex: &str) -> &'static str {
    let h = hex.trim_start_matches('#');
    let channel = |i: usize| {
        let v = u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4);
    if (l + 0.05) / 0.0545 >= 1.05 / (l + 0.05) {
        "#0b0d10"
    } else {
        "#ffffff"
    }
}

fn size_text(lang: Lang) -> String {
    let mb = payload::size() as f64 / 1_000_000.0;
    let s = format!("{mb:.1}");
    if lang == Lang::Fr {
        s.replace('.', ",")
    } else {
        s
    }
}

fn state(cfg: &Config) -> serde_json::Value {
    let existing = match &cfg.mode {
        Mode::Install { existing: Some(e) } if e.present => {
            let relation = match compare_versions(&e.version, VERSION) {
                std::cmp::Ordering::Less => "older",
                std::cmp::Ordering::Equal => "same",
                std::cmp::Ordering::Greater => "newer",
            };
            serde_json::json!({ "version": e.version, "relation": relation })
        }
        _ => serde_json::Value::Null,
    };
    serde_json::json!({
        "mode": match cfg.mode { Mode::Install { .. } => "install", Mode::Uninstall { .. } => "uninstall" },
        "passive": cfg.args.passive,
        "restart": cfg.args.restart,
        "update": cfg.options.update || cfg.options.portable.is_some(),
        "preview": cfg.args.preview,
        "error": cfg.error,
        "name": NAME,
        "version": VERSION,
        "accent": ACCENT,
        "accentText": text_on(ACCENT),
        "existing": existing,
        "dir": cfg.options.dir.display().to_string(),
        "desktop": cfg.options.desktop,
        "autostart": cfg.options.autostart,
        "sizeMb": size_text(cfg.lang),
        "text": text::all(cfg.lang),
        "logo": LOGO,
    })
}

/// Runs the window until the user closes it, then exits the process.
/// Returns only if the window cannot be created (no WebView2).
pub fn run(cfg: Config) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let title = match cfg.mode {
        Mode::Install { .. } => format!("{NAME} {VERSION}"),
        Mode::Uninstall { .. } => text::get(cfg.lang, "uninstall") + " " + NAME,
    };
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(560.0, 420.0))
        .with_resizable(false)
        .with_maximizable(false)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_visible(false)
        .with_window_icon(Icon::from_resource(1, None).ok())
        .build(&event_loop)
        .map_err(|e| e.to_string())?;
    let hwnd = HWND(window.hwnd() as *mut std::ffi::c_void);
    sys::round_corners(hwnd);
    if let Some(monitor) = window.current_monitor().or_else(|| window.primary_monitor()) {
        let (m, at, w) = (monitor.size(), monitor.position(), window.outer_size());
        window.set_outer_position(PhysicalPosition::new(
            at.x + (m.width as i32 - w.width as i32) / 2,
            at.y + (m.height as i32 - w.height as i32) / 2,
        ));
    }

    // WebView2 keeps its profile in a throwaway folder, not next to the exe.
    remove_stale_temp_files();
    let data_dir = std::env::temp_dir().join(format!("{NAME}-setup-{}", std::process::id()));
    let mut context = WebContext::new(Some(data_dir.clone()));
    let init = format!("window.__RC__ = {};", state(&cfg));
    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(PAGE)
        .with_initialization_script(init)
        .with_background_color((15, 18, 22, 255))
        .with_browser_accelerator_keys(false)
        .with_default_context_menus(false)
        .with_ipc_handler(move |request| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(request.body().clone()));
        })
        .build(&window)
        .map_err(|e| e.to_string())?;

    let Config { mode, layout, lang, args, options, mut cleanup, error: _ } = cfg;
    cleanup.push(data_dir);
    let mut busy = false;
    let mut shown = false;
    let mut installed: Option<PathBuf> = None;
    let mut exit_code = 2; // closed before finishing
    let mut exit_at: Option<Instant> = None;
    let show_by = Instant::now() + Duration::from_millis(1500);
    let uninstall_dir = match &mode {
        Mode::Uninstall { dir } => Some(dir.clone()),
        Mode::Install { .. } => None,
    };
    let preview = args.preview.is_some();

    event_loop.run(move |event, _, control_flow| {
        let quit = |code: i32, control_flow: &mut ControlFlow| {
            sys::delete_after_exit(&cleanup);
            *control_flow = ControlFlow::ExitWithCode(code);
        };
        let call = |js: String| {
            let _ = webview.evaluate_script(&js);
        };
        *control_flow = match exit_at {
            Some(at) => ControlFlow::WaitUntil(at),
            None if !shown => ControlFlow::WaitUntil(show_by),
            None => ControlFlow::Wait,
        };

        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                if exit_at.is_some_and(|at| Instant::now() >= at) {
                    quit(exit_code, control_flow);
                } else if !shown {
                    // The page never said it was ready: show it anyway.
                    shown = true;
                    window.set_visible(true);
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if !busy {
                    quit(exit_code, control_flow);
                }
            }
            Event::UserEvent(UserEvent::Progress(fraction, step)) => {
                let label = serde_json::to_string(&text::get(lang, step.key())).unwrap_or_default();
                call(format!("__rc.progress({fraction}, {label})"));
            }
            Event::UserEvent(UserEvent::Installed(result)) => {
                busy = false;
                match result {
                    Ok(exe) => {
                        exit_code = 0;
                        call(format!("__rc.done({{ kind: 'install', update: {} }})", options.update));
                        if args.passive {
                            if args.restart {
                                launch(&exe, &args.app_args, &layout);
                            }
                            exit_at = Some(Instant::now() + Duration::from_millis(1600));
                            *control_flow = ControlFlow::WaitUntil(exit_at.unwrap());
                        }
                        installed = Some(exe);
                    }
                    Err(e) => {
                        log(&format!("install failed: {e}"));
                        exit_code = 1;
                        call(format!("__rc.error({})", serde_json::to_string(&e).unwrap_or_default()));
                    }
                }
            }
            Event::UserEvent(UserEvent::Uninstalled(result)) => {
                busy = false;
                match result {
                    Ok(()) => {
                        exit_code = 0;
                        call("__rc.done({ kind: 'uninstall', keep: window.__keep === true })".into());
                    }
                    Err(e) => {
                        exit_code = 1;
                        call(format!("__rc.error({})", serde_json::to_string(&e).unwrap_or_default()));
                    }
                }
            }
            Event::UserEvent(UserEvent::Ipc(message)) => {
                let msg: serde_json::Value = serde_json::from_str(&message).unwrap_or_default();
                match msg["cmd"].as_str().unwrap_or("") {
                    "ready" => {
                        if !shown {
                            shown = true;
                            window.set_visible(true);
                            window.set_focus();
                        }
                        if args.passive && !preview && !busy && installed.is_none() {
                            busy = true;
                            start_install(&proxy, &layout, options.clone());
                        }
                    }
                    "drag" => {
                        let _ = window.drag_window();
                    }
                    "minimize" => window.set_minimized(true),
                    "close" => {
                        if !busy {
                            quit(exit_code, control_flow);
                        }
                    }
                    "browse" => {
                        let current = PathBuf::from(msg["dir"].as_str().unwrap_or_default());
                        let title = text::get(lang, "folderTitle");
                        if let Some(picked) = sys::pick_folder(hwnd, &current, &title) {
                            let dir = with_app_folder(&picked);
                            let json = serde_json::to_string(&dir.display().to_string()).unwrap_or_default();
                            call(format!("__rc.folder({json})"));
                        }
                    }
                    "install" if !busy && !preview => {
                        let dir = msg["dir"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(PathBuf::from);
                        let chosen = Options {
                            dir: dir.unwrap_or_else(|| options.dir.clone()),
                            desktop: msg["desktop"].as_bool().unwrap_or(options.desktop),
                            autostart: msg["autostart"].as_bool().unwrap_or(options.autostart),
                            update: options.update,
                            portable: None,
                        };
                        busy = true;
                        start_install(&proxy, &layout, chosen);
                    }
                    "uninstall" if !busy && !preview => {
                        let keep = msg["keep"].as_bool().unwrap_or(true);
                        call(format!("window.__keep = {keep};"));
                        busy = true;
                        let dir = uninstall_dir.clone().unwrap_or_else(|| layout.default_dir.clone());
                        let layout = Layout::new(layout.sandbox.clone());
                        let proxy = proxy.clone();
                        std::thread::spawn(move || {
                            let report_proxy = proxy.clone();
                            let report = move |f: f32, step: Step| {
                                let _ = report_proxy.send_event(UserEvent::Progress(f, step));
                            };
                            let result = ops::uninstall(&layout, &dir, keep, &report);
                            let _ = proxy.send_event(UserEvent::Uninstalled(result));
                        });
                    }
                    "launch" if !preview => {
                        if let Some(exe) = &installed {
                            launch(exe, &args.app_args, &layout);
                        }
                        quit(0, control_flow);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    })
}

/// Web view folders and uninstaller copies left by runs that were killed.
fn remove_stale_temp_files() {
    let temp = std::env::temp_dir();
    let Ok(entries) = std::fs::read_dir(&temp) else { return };
    let setup = format!("{NAME}-setup-");
    let uninstall = format!("{NAME}-uninstall-");
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let pid = name
            .strip_prefix(&setup)
            .or_else(|| name.strip_prefix(&uninstall).and_then(|n| n.strip_suffix(".exe")))
            .and_then(|n| n.parse::<u32>().ok());
        if let Some(pid) = pid {
            if pid != std::process::id() && !sys::process_alive(pid) {
                let path = entry.path();
                let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            }
        }
    }
}

fn start_install(proxy: &tao::event_loop::EventLoopProxy<UserEvent>, layout: &Layout, options: Options) {
    let layout = Layout::new(layout.sandbox.clone());
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        let report_proxy = proxy.clone();
        let report = move |f: f32, step: Step| {
            let _ = report_proxy.send_event(UserEvent::Progress(f, step));
        };
        let result = ops::install_or_update(&layout, &options, &report);
        let _ = proxy.send_event(UserEvent::Installed(result));
    });
}
