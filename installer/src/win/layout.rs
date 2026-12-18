//! Where things go. Everything is per user: no administrator rights.

use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData, FOLDERID_UserProgramFiles,
};

use super::brand::{exe_name, shortcut_name, IDENTIFIER, NAME};
use super::sys;

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub struct Layout {
    /// Test mode: all paths and registry keys live under this folder.
    pub sandbox: Option<PathBuf>,
    pub default_dir: PathBuf,
    pub start_menu: PathBuf,
    pub desktop: PathBuf,
    /// Settings and statistics (`%APPDATA%\<Name>`).
    pub config: PathBuf,
    /// Logs (`%LOCALAPPDATA%\<Name>`).
    pub local: PathBuf,
    /// The app's WebView2 cache (`%LOCALAPPDATA%\<identifier>`).
    pub webview: PathBuf,
    pub uninstall_key: String,
    pub run_key: String,
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

impl Layout {
    pub fn new(sandbox: Option<PathBuf>) -> Layout {
        if let Some(base) = sandbox {
            let base = std::path::absolute(&base).unwrap_or(base);
            return Layout {
                default_dir: base.join("Programs").join(NAME),
                start_menu: base.join("StartMenu"),
                desktop: base.join("Desktop"),
                config: base.join("Roaming").join(NAME),
                local: base.join("Local").join(NAME),
                webview: base.join("Local").join(IDENTIFIER),
                uninstall_key: format!(r"Software\{NAME}InstallerSandbox\Uninstall\{NAME}"),
                run_key: format!(r"Software\{NAME}InstallerSandbox\Run"),
                sandbox: Some(base),
            };
        }
        let local_app = sys::known_folder(&FOLDERID_LocalAppData)
            .or_else(|| env_dir("LOCALAPPDATA"))
            .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
        let roaming = sys::known_folder(&FOLDERID_RoamingAppData)
            .or_else(|| env_dir("APPDATA"))
            .unwrap_or_else(|| local_app.clone());
        let programs = sys::known_folder(&FOLDERID_UserProgramFiles).unwrap_or_else(|| local_app.join("Programs"));
        Layout {
            sandbox: None,
            default_dir: programs.join(NAME),
            start_menu: sys::known_folder(&FOLDERID_Programs)
                .unwrap_or_else(|| roaming.join(r"Microsoft\Windows\Start Menu\Programs")),
            desktop: sys::known_folder(&FOLDERID_Desktop).unwrap_or_else(|| local_app.join("Desktop")),
            config: roaming.join(NAME),
            local: local_app.join(NAME),
            webview: local_app.join(IDENTIFIER),
            uninstall_key: format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{NAME}"),
            run_key: RUN_KEY.to_string(),
        }
    }

    pub fn exe(&self, dir: &Path) -> PathBuf {
        dir.join(exe_name())
    }

    pub fn uninstaller(&self, dir: &Path) -> PathBuf {
        dir.join("uninstall.exe")
    }

    pub fn start_menu_link(&self) -> PathBuf {
        self.start_menu.join(shortcut_name())
    }

    pub fn desktop_link(&self) -> PathBuf {
        self.desktop.join(shortcut_name())
    }

    /// Extra arguments the uninstaller needs to find this layout again.
    pub fn sandbox_args(&self) -> String {
        match &self.sandbox {
            Some(dir) => format!(" --sandbox \"{}\"", dir.display()),
            None => String::new(),
        }
    }

    /// The existing installation, if the registry knows one.
    pub fn installed(&self) -> Option<Installed> {
        let dir = PathBuf::from(sys::reg_get_string(&self.uninstall_key, "InstallLocation")?);
        Some(Installed {
            version: sys::reg_get_string(&self.uninstall_key, "DisplayVersion").unwrap_or_default(),
            desktop: sys::reg_get_dword(&self.uninstall_key, "DesktopShortcut")
                .map_or(self.desktop_link().exists(), |v| v != 0),
            autostart: sys::reg_get_string(&self.run_key, NAME).is_some(),
            present: self.exe(&dir).exists(),
            dir,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Installed {
    pub dir: PathBuf,
    pub version: String,
    pub desktop: bool,
    pub autostart: bool,
    /// The executable is still there (the folder may have been deleted by hand).
    pub present: bool,
}

/// A folder picked in the dialog gets the app's own subfolder unless it
/// already is one, so uninstalling never empties a shared folder.
pub fn with_app_folder(picked: &Path) -> PathBuf {
    let ends_with_name = picked.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(NAME));
    if ends_with_name {
        picked.to_path_buf()
    } else {
        picked.join(NAME)
    }
}
