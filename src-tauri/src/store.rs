//! Settings and statistics on disk. Writes are atomic and coalesced by a
//! background thread, so dragging a slider never hits the disk 60 times a
//! second.

use clicker_core::settings::Settings;
use clicker_core::stats::Stats;
use clicker_platform::paths::{write_atomic, AppPaths};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

const SAVE_DELAY: Duration = Duration::from_millis(400);

#[derive(Default)]
struct Pending {
    settings: bool,
    stats: bool,
    quit: bool,
}

pub struct Store {
    pub paths: AppPaths,
    settings: Mutex<Settings>,
    stats: Mutex<Stats>,
    pending: Mutex<Pending>,
    wake: Condvar,
}

pub struct LoadReport {
    pub first_run: bool,
    /// The settings file existed but could not be read; a copy was kept.
    pub recovered: bool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Store {
    pub fn load(paths: AppPaths) -> (Arc<Store>, LoadReport) {
        let _ = std::fs::create_dir_all(&paths.config);
        let settings_file = paths.settings_file();
        let (settings, first_run, recovered) = match std::fs::read_to_string(&settings_file) {
            Ok(text) => {
                let (settings, ok) = Settings::from_json(&text);
                if !ok {
                    let backup = settings_file.with_extension("json.broken");
                    let _ = std::fs::copy(&settings_file, &backup);
                    log::warn!("settings file was unreadable; kept a copy at {}", backup.display());
                }
                (settings, false, !ok)
            }
            Err(_) => (Settings::default(), true, false),
        };
        let stats = std::fs::read_to_string(paths.stats_file())
            .ok()
            .and_then(|t| serde_json::from_str::<Stats>(&t).ok())
            .unwrap_or_default();
        let store = Arc::new(Store {
            paths,
            settings: Mutex::new(settings),
            stats: Mutex::new(stats),
            pending: Mutex::new(Pending::default()),
            wake: Condvar::new(),
        });
        let saver = store.clone();
        std::thread::Builder::new()
            .name("store".into())
            .spawn(move || saver.save_loop())
            .expect("cannot start the store thread");
        (store, LoadReport { first_run, recovered })
    }

    /// The installer leaves the choices it made in `install.json` (launch at
    /// login for now); they become settings once, then the file goes away.
    pub fn apply_install_options(&self) {
        let file = self.paths.config.join("install.json");
        let Ok(text) = std::fs::read_to_string(&file) else { return };
        let _ = std::fs::remove_file(&file);
        let Ok(options) = serde_json::from_str::<serde_json::Value>(&text) else {
            log::warn!("ignored an unreadable install.json");
            return;
        };
        if let Some(on) = options.get("launchAtLogin").and_then(|v| v.as_bool()) {
            log::info!("installer option: launch at login = {on}");
            self.update_settings(|s| s.behavior.launch_at_login = on);
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    /// Changes the settings, sanitizes them and schedules a save.
    pub fn update_settings<R>(&self, f: impl FnOnce(&mut Settings) -> R) -> (R, Settings) {
        let mut settings = lock(&self.settings);
        let result = f(&mut settings);
        settings.sanitize();
        let copy = settings.clone();
        drop(settings);
        self.mark(|p| p.settings = true);
        (result, copy)
    }

    pub fn stats(&self) -> Stats {
        lock(&self.stats).clone()
    }

    pub fn update_stats<R>(&self, f: impl FnOnce(&mut Stats) -> R) -> R {
        let result = f(&mut lock(&self.stats));
        self.mark(|p| p.stats = true);
        result
    }

    fn mark(&self, f: impl FnOnce(&mut Pending)) {
        f(&mut lock(&self.pending));
        self.wake.notify_one();
    }

    fn write_settings(&self) {
        let bytes = serde_json::to_vec_pretty(&*lock(&self.settings)).unwrap_or_default();
        if let Err(e) = write_atomic(&self.paths.settings_file(), &bytes) {
            log::error!("cannot save settings: {e}");
        }
    }

    fn write_stats(&self) {
        let bytes = serde_json::to_vec(&*lock(&self.stats)).unwrap_or_default();
        if let Err(e) = write_atomic(&self.paths.stats_file(), &bytes) {
            log::error!("cannot save stats: {e}");
        }
    }

    fn save_loop(&self) {
        loop {
            let mut pending = lock(&self.pending);
            while !pending.settings && !pending.stats && !pending.quit {
                pending = self.wake.wait(pending).unwrap_or_else(|e| e.into_inner());
            }
            if pending.quit {
                return;
            }
            drop(pending);
            // Coalesce bursts of changes into one write.
            std::thread::sleep(SAVE_DELAY);
            let taken = std::mem::take(&mut *lock(&self.pending));
            if taken.settings {
                self.write_settings();
            }
            if taken.stats {
                self.write_stats();
            }
            if taken.quit {
                return;
            }
        }
    }

    /// Writes everything now (on quit). Later changes are no longer saved.
    pub fn flush(&self) {
        let mut pending = lock(&self.pending);
        pending.quit = true;
        drop(pending);
        self.wake.notify_one();
        self.write_settings();
        self.write_stats();
    }

    pub fn replace_settings(&self, mut settings: Settings) -> Settings {
        settings.sanitize();
        *lock(&self.settings) = settings.clone();
        self.mark(|p| p.settings = true);
        settings
    }

    pub fn reset_stats(&self) {
        *lock(&self.stats) = Stats::default();
        self.mark(|p| p.stats = true);
    }
}
