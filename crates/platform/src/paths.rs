//! Standard per-user folders on each OS.
//!
//! | OS      | settings & stats                         | logs                                  |
//! |---------|------------------------------------------|---------------------------------------|
//! | Windows | `%APPDATA%\<Name>`                       | `%LOCALAPPDATA%\<Name>\Logs`          |
//! | macOS   | `~/Library/Application Support/<Name>`   | `~/Library/Logs/<Name>`               |
//! | Linux   | `$XDG_CONFIG_HOME/<name>` (~/.config)    | `$XDG_STATE_HOME/<name>/logs`         |
//!
//! Portable mode (Windows zip build): a `portable` file next to the
//! executable keeps everything in a `Data` folder beside it.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub config: PathBuf,
    pub logs: PathBuf,
    pub portable: bool,
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> PathBuf {
    env_dir("HOME").or_else(|| env_dir("USERPROFILE")).unwrap_or_else(|| PathBuf::from("."))
}

/// Lower-case, dash-free folder name used on Linux (`RustClicker` -> `rustclicker`).
pub fn slug(app_name: &str) -> String {
    app_name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

pub fn portable_marker(exe_dir: &Path) -> bool {
    exe_dir.join("portable").exists() || exe_dir.join("portable.txt").exists()
}

impl AppPaths {
    pub fn resolve(app_name: &str) -> AppPaths {
        if cfg!(windows) {
            if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
                if portable_marker(&dir) {
                    let data = dir.join("Data");
                    return AppPaths { config: data.clone(), logs: data.join("Logs"), portable: true };
                }
            }
            let roaming = env_dir("APPDATA").unwrap_or_else(|| home().join("AppData").join("Roaming"));
            let local = env_dir("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData").join("Local"));
            return AppPaths {
                config: roaming.join(app_name),
                logs: local.join(app_name).join("Logs"),
                portable: false,
            };
        }
        if cfg!(target_os = "macos") {
            let library = home().join("Library");
            return AppPaths {
                config: library.join("Application Support").join(app_name),
                logs: library.join("Logs").join(app_name),
                portable: false,
            };
        }
        let slug = slug(app_name);
        let config = env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join(&slug);
        let state = env_dir("XDG_STATE_HOME").unwrap_or_else(|| home().join(".local").join("state")).join(&slug);
        AppPaths { config, logs: state.join("logs"), portable: false }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn stats_file(&self) -> PathBuf {
        self.config.join("stats.json")
    }
}

/// Writes a file atomically: temp file in the same folder, then rename, so a
/// crash mid-write never leaves a truncated settings file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_strips_everything_but_letters_and_digits() {
        assert_eq!(slug("RustClicker"), "rustclicker");
        assert_eq!(slug("Rust Auto-Click 2"), "rustautoclick2");
    }

    #[test]
    fn paths_end_with_the_app_folder() {
        let p = AppPaths::resolve("RustClicker");
        let config = p.config.to_string_lossy().to_lowercase();
        assert!(config.contains("rustclicker"), "{config}");
        assert!(p.settings_file().ends_with("settings.json"));
    }

    #[test]
    fn atomic_writes_replace_the_file() {
        let dir = std::env::temp_dir().join(format!("clicker-paths-{}", std::process::id()));
        let file = dir.join("a.json");
        write_atomic(&file, b"one").unwrap();
        write_atomic(&file, b"two").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two");
        assert!(!file.with_extension("tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
