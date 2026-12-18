//! Per-user installer and uninstaller for Windows.
//!
//! One binary does both jobs. Run as is, it installs (or updates, or repairs)
//! the application it carries into `%LOCALAPPDATA%\Programs\<Name>` without
//! administrator rights, in a borderless window drawn with the system
//! WebView2. Copied next to the app as `uninstall.exe` and started with
//! `--uninstall`, it removes everything again.
//!
//! Command line (compatible with the built-in updater):
//!
//! | flag              | meaning                                                 |
//! |-------------------|---------------------------------------------------------|
//! | `/S`              | silent: no window                                       |
//! | `/P`              | passive: progress window only, closes by itself         |
//! | `/UPDATE`         | update over an existing install, keep its options       |
//! | `/R`              | start the app when done                                 |
//! | `/ARGS …`         | arguments for the app started by `/R` (must be last)    |
//! | `/D=<dir>`        | install folder (must be last, may contain spaces)       |
//! | `--uninstall`     | uninstall; `/S` makes it silent                         |
//! | `--keep-settings` | silent uninstall keeps settings (default removes them)  |
//! | `--sandbox <dir>` | test mode: every path and registry key goes under <dir> |
//! | `--lang en\|fr`    | interface language (default: Windows display language)  |
//! | `--preview <s>`   | show one screen with sample data, change nothing        |

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    std::process::exit(win::main());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This installer is for Windows. macOS uses the DMG, Linux the AppImage, .deb or .rpm.");
    std::process::exit(1);
}
