//! A small rotating file logger: `<slug>.log` up to 1 MiB, then rotated to
//! `.1`, `.2`, `.3`. Lines carry local time and the module.

use clicker_core::dates::civil_from_days;
use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 1 << 20;
const KEEP: usize = 3;

struct Sink {
    file: Option<File>,
    size: u64,
}

pub struct FileLogger {
    path: PathBuf,
    sink: Mutex<Sink>,
    utc_offset: i32,
}

fn timestamp(utc_offset: i32) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let local = now.as_secs() as i64 + i64::from(utc_offset);
    let (y, m, d) = civil_from_days(local.div_euclid(86_400));
    let secs = local.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{:03}", secs / 3600, secs / 60 % 60, secs % 60, now.subsec_millis())
}

impl FileLogger {
    fn open(path: &Path) -> Option<File> {
        OpenOptions::new().create(true).append(true).open(path).ok()
    }

    fn rotate(&self, sink: &mut Sink) {
        sink.file = None;
        let numbered = |n: usize| self.path.with_extension(format!("log.{n}"));
        let _ = std::fs::remove_file(numbered(KEEP));
        for n in (1..KEEP).rev() {
            let _ = std::fs::rename(numbered(n), numbered(n + 1));
        }
        let _ = std::fs::rename(&self.path, numbered(1));
        sink.file = Self::open(&self.path);
        sink.size = 0;
    }
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let ours = metadata.target().starts_with("clicker");
        metadata.level() <= if ours { log::max_level() } else { LevelFilter::Warn }
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line =
            format!("{} {:<5} {}: {}\n", timestamp(self.utc_offset), record.level(), record.target(), record.args());
        if cfg!(debug_assertions) {
            eprint!("{line}");
        }
        let Ok(mut sink) = self.sink.lock() else { return };
        if sink.size + line.len() as u64 > MAX_BYTES {
            self.rotate(&mut sink);
        }
        if let Some(file) = sink.file.as_mut() {
            if file.write_all(line.as_bytes()).is_ok() {
                sink.size += line.len() as u64;
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut sink) = self.sink.lock() {
            if let Some(file) = sink.file.as_mut() {
                let _ = file.flush();
            }
        }
    }
}

/// Installs the logger. Returns the log file path.
pub fn init(dir: &Path, slug: &str) -> PathBuf {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(format!("{slug}.log"));
    let file = FileLogger::open(&path);
    let size = file.as_ref().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len());
    let logger = FileLogger {
        path: path.clone(),
        sink: Mutex::new(Sink { file, size }),
        utc_offset: clicker_platform::utc_offset_secs(),
    };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(if cfg!(debug_assertions) { LevelFilter::Debug } else { LevelFilter::Info });
    }
    // Panics are fatal (panic = "abort"); leave a trace first.
    std::panic::set_hook(Box::new(|info| {
        log::error!("panic: {info}");
        log::logger().flush();
    }));
    path
}
