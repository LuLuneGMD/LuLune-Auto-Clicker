//! What installing and uninstalling actually do. The window only shows
//! progress; silent mode calls the same functions.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::brand::{DESCRIPTION, NAME, PUBLISHER, VERSION, WEBSITE};
use super::layout::Layout;
use super::{log, payload, sys};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Closing,
    Extracting,
    Shortcuts,
    Registering,
    Finishing,
    Removing,
}

impl Step {
    pub fn key(self) -> &'static str {
        match self {
            Step::Closing => "stepClosing",
            Step::Extracting => "stepExtracting",
            Step::Shortcuts => "stepShortcuts",
            Step::Registering => "stepRegistering",
            Step::Finishing => "stepFinishing",
            Step::Removing => "stepRemoving",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub dir: PathBuf,
    pub desktop: bool,
    pub autostart: bool,
    /// An update keeps the app's own launch-at-login choice untouched.
    pub update: bool,
    /// A portable copy to replace in place (the full path of its executable).
    pub portable: Option<PathBuf>,
}

pub fn install_or_update(layout: &Layout, opts: &Options, report: &dyn Fn(f32, Step)) -> Result<PathBuf, String> {
    match &opts.portable {
        Some(exe) => update_portable(exe, report),
        None => install(layout, opts, report),
    }
}

/// Swaps `fresh` in for `exe`, keeping the old file until the new one is there.
fn replace_exe(fresh: &Path, exe: &Path) -> Result<(), String> {
    if exe.exists() {
        let old = exe.with_extension("exe.old");
        let _ = std::fs::remove_file(&old);
        rename_retry(exe, &old).map_err(|e| format!("{} is in use: {e}", exe.display()))?;
        if let Err(e) = rename_retry(fresh, exe) {
            let _ = std::fs::rename(&old, exe);
            return Err(format!("{}: {e}", exe.display()));
        }
        if !remove_retry(&old) {
            log("the previous executable is still locked; it will be removed next time");
        }
        Ok(())
    } else {
        rename_retry(fresh, exe).map_err(|e| format!("{}: {e}", exe.display()))
    }
}

/// Updates a portable copy: only its executable changes; its Data folder,
/// the registry and the shortcuts are left alone.
pub fn update_portable(exe: &Path, report: &dyn Fn(f32, Step)) -> Result<PathBuf, String> {
    log(&format!("portable update of {}", exe.display()));
    report(0.02, Step::Closing);
    sys::close_app(exe, &|m| log(m));
    report(0.06, Step::Extracting);
    let fresh = exe.with_extension("exe.new");
    payload::extract(&fresh, &mut |f| report(0.06 + 0.84 * f, Step::Extracting))?;
    report(0.94, Step::Finishing);
    replace_exe(&fresh, exe)?;
    report(1.0, Step::Finishing);
    Ok(exe.to_path_buf())
}

/// Renames with a few retries: antivirus scanners briefly lock fresh files.
fn rename_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = None;
    for _ in 0..20 {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(last.unwrap())
}

fn remove_retry(path: &Path) -> bool {
    for _ in 0..20 {
        if !path.exists() || std::fs::remove_file(path).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    false
}

fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
        })
        .unwrap_or(0)
}

fn today() -> String {
    // yyyymmdd for the "installed on" column; computed from the Unix clock.
    let days =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0)
            as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}")
}

/// Installs, updates or repairs. Returns the installed executable.
pub fn install(layout: &Layout, opts: &Options, report: &dyn Fn(f32, Step)) -> Result<PathBuf, String> {
    sys::com_init();
    let dir = &opts.dir;
    let exe = layout.exe(dir);
    log(&format!("install {VERSION} into {} (update: {})", dir.display(), opts.update));

    report(0.02, Step::Closing);
    sys::close_app(&exe, &|m| log(m));

    report(0.06, Step::Extracting);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let fresh = exe.with_extension("exe.new");
    payload::extract(&fresh, &mut |f| report(0.06 + 0.66 * f, Step::Extracting))?;
    replace_exe(&fresh, &exe)?;

    // The uninstaller is this very program.
    let uninstaller = layout.uninstaller(dir);
    if let Ok(me) = std::env::current_exe() {
        let same = std::fs::canonicalize(&me).ok() == std::fs::canonicalize(&uninstaller).ok();
        if !same {
            std::fs::copy(&me, &uninstaller).map_err(|e| format!("{}: {e}", uninstaller.display()))?;
        }
    }

    report(0.8, Step::Shortcuts);
    sys::create_shortcut(&layout.start_menu_link(), &exe, "", DESCRIPTION)?;
    if opts.desktop {
        sys::create_shortcut(&layout.desktop_link(), &exe, "", DESCRIPTION)?;
    } else {
        let _ = std::fs::remove_file(layout.desktop_link());
    }

    report(0.88, Step::Registering);
    let key = &layout.uninstall_key;
    let uninstall = format!("\"{}\" --uninstall{}", uninstaller.display(), layout.sandbox_args());
    sys::reg_set_string(key, "DisplayName", NAME)?;
    sys::reg_set_string(key, "DisplayVersion", VERSION)?;
    sys::reg_set_string(key, "Publisher", PUBLISHER)?;
    sys::reg_set_string(key, "DisplayIcon", &format!("\"{}\",0", exe.display()))?;
    sys::reg_set_string(key, "InstallLocation", &dir.display().to_string())?;
    sys::reg_set_string(key, "UninstallString", &uninstall)?;
    sys::reg_set_string(key, "QuietUninstallString", &format!("{uninstall} /S"))?;
    sys::reg_set_string(key, "InstallDate", &today())?;
    sys::reg_set_string(key, "Comments", DESCRIPTION)?;
    if !WEBSITE.is_empty() {
        sys::reg_set_string(key, "URLInfoAbout", WEBSITE)?;
        sys::reg_set_string(key, "HelpLink", WEBSITE)?;
    }
    sys::reg_set_dword(key, "NoModify", 1)?;
    sys::reg_set_dword(key, "NoRepair", 1)?;
    sys::reg_set_dword(key, "EstimatedSize", (dir_size(dir) / 1024) as u32)?;
    sys::reg_set_dword(key, "DesktopShortcut", u32::from(opts.desktop))?;

    report(0.94, Step::Finishing);
    let run_value = format!("\"{}\" --autostart", exe.display());
    if opts.update {
        // Keep the app's choice, but follow the executable if it moved.
        if sys::reg_get_string(&layout.run_key, NAME).is_some() {
            sys::reg_set_string(&layout.run_key, NAME, &run_value)?;
        }
    } else {
        if opts.autostart {
            sys::reg_set_string(&layout.run_key, NAME, &run_value)?;
        } else {
            sys::reg_delete_value(&layout.run_key, NAME);
        }
        // The app adopts the choice as a setting on its next start.
        let _ = std::fs::create_dir_all(&layout.config);
        let options = serde_json::json!({ "launchAtLogin": opts.autostart });
        let _ = std::fs::write(layout.config.join("install.json"), options.to_string());
    }

    report(1.0, Step::Finishing);
    log("install finished");
    Ok(exe)
}

/// Removes the app. `keep_settings` leaves settings and statistics for a
/// later install.
pub fn uninstall(layout: &Layout, dir: &Path, keep_settings: bool, report: &dyn Fn(f32, Step)) -> Result<(), String> {
    sys::com_init();
    let exe = layout.exe(dir);
    log(&format!("uninstall from {} (keep settings: {keep_settings})", dir.display()));

    report(0.05, Step::Closing);
    sys::close_app(&exe, &|m| log(m));

    report(0.3, Step::Removing);
    for link in [layout.start_menu_link(), layout.desktop_link()] {
        let _ = std::fs::remove_file(link);
    }
    sys::reg_delete_value(&layout.run_key, NAME);

    report(0.5, Step::Removing);
    // Only our own files: the folder goes only if nothing else is left in it.
    let ours = [exe.clone(), exe.with_extension("exe.new"), exe.with_extension("exe.old"), layout.uninstaller(dir)];
    for file in &ours {
        if !remove_retry(file) {
            log(&format!("could not remove {}", file.display()));
        }
    }
    let _ = std::fs::remove_dir(dir);

    report(0.75, Step::Removing);
    // One-shot file for the app's first start: never a setting worth keeping.
    let _ = std::fs::remove_file(layout.config.join("install.json"));
    let _ = std::fs::remove_dir(&layout.config);
    if !keep_settings {
        for folder in [&layout.config, &layout.local] {
            if folder.exists() {
                if let Err(e) = std::fs::remove_dir_all(folder) {
                    log(&format!("could not remove {}: {e}", folder.display()));
                }
            }
        }
    }
    // The web view cache is never worth keeping.
    let _ = std::fs::remove_dir_all(&layout.webview);

    report(0.92, Step::Registering);
    sys::reg_delete_tree(&layout.uninstall_key);
    if layout.sandbox.is_some() {
        // Leave nothing behind from a test run either.
        let root = layout.uninstall_key.rsplitn(3, '\\').nth(2).unwrap_or_default().to_string();
        if sys::reg_get_string(&layout.run_key, NAME).is_none() && !root.is_empty() {
            sys::reg_delete_tree(&root);
        }
    }

    report(1.0, Step::Finishing);
    log("uninstall finished");
    Ok(())
}
