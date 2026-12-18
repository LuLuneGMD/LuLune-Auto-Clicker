//! Windows entry point: command line, then the window or silent mode.

mod brand;
mod layout;
mod ops;
mod payload;
mod sys;
mod text;
mod ui;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use brand::{NAME, VERSION};
use layout::Layout;
use ops::Options;
use sys::Lang;

#[derive(Clone, Debug, Default)]
pub struct Args {
    pub silent: bool,
    pub passive: bool,
    pub update: bool,
    pub restart: bool,
    pub app_args: Vec<String>,
    pub dir: Option<PathBuf>,
    /// Update a portable copy in place: no shortcuts, no registry.
    pub portable: Option<PathBuf>,
    pub uninstall: bool,
    pub keep_settings: bool,
    /// Internal: the temporary uninstaller was started for this folder.
    pub from: Option<PathBuf>,
    pub sandbox: Option<PathBuf>,
    pub lang: Option<Lang>,
    pub preview: Option<String>,
}

/// NSIS-style flags (what the updater passes) plus our own `--` options.
pub fn parse(raw: &[String]) -> Args {
    let mut args = Args::default();
    let mut i = 0;
    while i < raw.len() {
        let arg = raw[i].as_str();
        let upper = arg.to_ascii_uppercase();
        let next = raw.get(i + 1).cloned();
        match upper.as_str() {
            "/S" => args.silent = true,
            "/P" => args.passive = true,
            "/UPDATE" => args.update = true,
            "/R" => args.restart = true,
            "/ARGS" => {
                // The app's own arguments, up to the next installer flag (the
                // updater appends its extra installer arguments after them).
                let rest = &raw[i + 1..];
                let end = rest.iter().position(|a| a.starts_with('/')).unwrap_or(rest.len());
                args.app_args = rest[..end].iter().filter(|a| !a.is_empty()).cloned().collect();
                i += end;
            }
            _ if upper.starts_with("/PORTABLE=") => {
                args.portable = Some(PathBuf::from(arg[10..].trim_matches('"')));
            }
            _ if upper.starts_with("/D=") => {
                // Must be last and may contain unquoted spaces.
                let rest = raw[i..].join(" ");
                args.dir = Some(PathBuf::from(rest[3..].trim().trim_matches('"')));
                break;
            }
            "--UNINSTALL" => args.uninstall = true,
            "--KEEP-SETTINGS" => args.keep_settings = true,
            "--FROM" => {
                args.from = next.map(PathBuf::from);
                i += 1;
            }
            "--SANDBOX" => {
                args.sandbox = next.map(PathBuf::from);
                i += 1;
            }
            "--LANG" => {
                args.lang = match next.as_deref() {
                    Some("fr") => Some(Lang::Fr),
                    Some("en") => Some(Lang::En),
                    _ => None,
                };
                i += 1;
            }
            "--PREVIEW" => {
                args.preview = next;
                i += 1;
            }
            _ => log(&format!("ignored argument {arg}")),
        }
        i += 1;
    }
    args
}

// -- log ---------------------------------------------------------------------------

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// Appends to `%TEMP%\<Name>-setup.log`, kept for troubleshooting.
pub fn log(message: &str) {
    let mut guard = LOG.lock().unwrap_or_else(|p| p.into_inner());
    if guard.is_none() {
        let path = std::env::temp_dir().join(format!("{NAME}-setup.log"));
        *guard = std::fs::OpenOptions::new().create(true).append(true).open(path).ok();
    }
    if let Some(file) = guard.as_mut() {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(file, "[{secs}] {message}");
    }
}

// -- helpers ------------------------------------------------------------------------

/// Starts the installed app as the current user.
pub fn launch(exe: &Path, app_args: &[String], layout: &Layout) {
    let mut command = std::process::Command::new(exe);
    command.args(app_args);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    if let Some(base) = &layout.sandbox {
        command.env("APPDATA", base.join("Roaming")).env("LOCALAPPDATA", base.join("Local"));
    }
    if sys::is_elevated() && app_args.is_empty() {
        // Started from an elevated installer, the app would run elevated too;
        // the shell starts it with the user's normal rights.
        if std::process::Command::new("explorer.exe").arg(exe).spawn().is_ok() {
            return;
        }
    }
    if let Err(e) = command.spawn() {
        log(&format!("cannot start {}: {e}", exe.display()));
    }
}

fn is_inside(path: &Path, dir: &Path) -> bool {
    let dir = std::fs::canonicalize(dir).ok();
    let here = path.parent().and_then(|p| std::fs::canonicalize(p).ok());
    matches!((dir, here), (Some(d), Some(h)) if h.starts_with(&d))
}

// -- main ---------------------------------------------------------------------------

pub fn main() -> i32 {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let args = parse(&raw);
    let lang = args.lang.unwrap_or_else(sys::ui_language);
    let layout = Layout::new(args.sandbox.clone());
    log(&format!("{NAME} {VERSION} setup started with {raw:?}"));
    sys::com_init();
    if args.uninstall {
        uninstall_main(args, raw, layout, lang)
    } else {
        install_main(args, layout, lang)
    }
}

fn install_main(args: Args, layout: Layout, lang: Lang) -> i32 {
    let existing = if args.portable.is_some() { None } else { layout.installed() };
    let options = Options {
        dir: args
            .dir
            .clone()
            .or_else(|| existing.as_ref().map(|e| e.dir.clone()))
            .unwrap_or_else(|| layout.default_dir.clone()),
        desktop: existing.as_ref().is_none_or(|e| e.desktop),
        autostart: existing.as_ref().is_some_and(|e| e.autostart),
        // Only the updater's flag keeps the app's own start-up choice; in the
        // window the switches show the current state and the user decides.
        update: args.update,
        portable: args.portable.clone(),
    };
    let missing = (!payload::available() && args.preview.is_none()).then(|| text::get(lang, "noPayload"));

    if args.silent {
        if let Some(message) = missing {
            log(&message);
            return 1;
        }
        let report = |_: f32, _: ops::Step| {};
        return match ops::install_or_update(&layout, &options, &report) {
            Ok(exe) => {
                if args.restart {
                    launch(&exe, &args.app_args, &layout);
                }
                0
            }
            Err(e) => {
                log(&format!("install failed: {e}"));
                1
            }
        };
    }

    let config = ui::Config {
        mode: ui::Mode::Install { existing },
        layout,
        lang,
        args: args.clone(),
        options: options.clone(),
        cleanup: Vec::new(),
        error: missing,
    };
    match ui::run(config) {
        Ok(()) => 0,
        Err(e) => {
            // No WebView2: the app could not run either.
            log(&format!("no window: {e}"));
            sys::error(&text::get(lang, "webview"), NAME);
            1
        }
    }
}

fn uninstall_main(args: Args, raw: Vec<String>, layout: Layout, lang: Lang) -> i32 {
    let me = std::env::current_exe().unwrap_or_default();
    let dir = args
        .from
        .clone()
        .or_else(|| {
            // Started as <dir>\uninstall.exe.
            let parent = me.parent()?;
            layout.exe(parent).exists().then(|| parent.to_path_buf())
        })
        .or_else(|| layout.installed().map(|i| i.dir))
        .unwrap_or_else(|| layout.default_dir.clone());

    // A program cannot delete itself: run from a temporary copy.
    let inside = is_inside(&me, &dir);
    if args.from.is_none() && inside {
        let copy = std::env::temp_dir().join(format!("{NAME}-uninstall-{}.exe", std::process::id()));
        if std::fs::copy(&me, &copy).is_ok() {
            let mut forwarded = raw.clone();
            forwarded.push("--from".into());
            forwarded.push(dir.display().to_string());
            if std::process::Command::new(&copy).args(&forwarded).spawn().is_ok() {
                return 0;
            }
        }
        log("could not start a temporary uninstaller; running in place");
    }
    // The temporary copy, or this very file if no copy could be started.
    let cleanup = if args.from.is_some() || inside { vec![me.clone()] } else { Vec::new() };

    if args.silent {
        let report = |_: f32, _: ops::Step| {};
        let result = ops::uninstall(&layout, &dir, args.keep_settings, &report);
        sys::delete_after_exit(&cleanup);
        return match result {
            Ok(()) => 0,
            Err(e) => {
                log(&format!("uninstall failed: {e}"));
                1
            }
        };
    }

    let options = Options { dir: dir.clone(), desktop: false, autostart: false, update: false, portable: None };
    let config = ui::Config {
        mode: ui::Mode::Uninstall { dir: dir.clone() },
        layout,
        lang,
        args,
        options,
        cleanup: cleanup.clone(),
        error: None,
    };
    match ui::run(config) {
        Ok(()) => 0,
        Err(e) => {
            log(&format!("no window: {e}"));
            if !sys::confirm(&text::get(lang, "fallbackUninstall"), NAME) {
                return 2;
            }
            let report = |_: f32, _: ops::Step| {};
            let layout = Layout::new(None);
            let result = ops::uninstall(&layout, &dir, true, &report);
            sys::delete_after_exit(&cleanup);
            i32::from(result.is_err())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use std::path::PathBuf;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_the_updater_flags() {
        let a = parse(&args(&["/P", "/UPDATE", "/R", "/ARGS", "--page", "settings"]));
        assert!(a.passive && a.update && a.restart && !a.silent);
        assert_eq!(a.app_args, vec!["--page", "settings"]);
    }

    #[test]
    fn installer_flags_may_follow_the_app_arguments() {
        let a = parse(&args(&[
            "/P",
            "/UPDATE",
            "/R",
            "/ARGS",
            "--page",
            "zones",
            "/PORTABLE=C:\\Tools\\My Clicker\\App.exe",
        ]));
        assert_eq!(a.app_args, vec!["--page", "zones"]);
        assert_eq!(a.portable, Some(PathBuf::from("C:\\Tools\\My Clicker\\App.exe")));
    }

    #[test]
    fn install_folder_may_contain_spaces() {
        let a = parse(&args(&["/S", "/D=C:\\My", "Apps\\Clicker"]));
        assert!(a.silent);
        assert_eq!(a.dir, Some(PathBuf::from("C:\\My Apps\\Clicker")));
    }

    #[test]
    fn reads_uninstall_options() {
        let a = parse(&args(&["--uninstall", "/S", "--keep-settings", "--sandbox", "C:\\t", "--from", "C:\\app"]));
        assert!(a.uninstall && a.silent && a.keep_settings);
        assert_eq!(a.sandbox, Some(PathBuf::from("C:\\t")));
        assert_eq!(a.from, Some(PathBuf::from("C:\\app")));
    }
}
