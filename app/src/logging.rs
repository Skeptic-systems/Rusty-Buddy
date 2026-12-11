//! Tiny file logger: `<data>/logs/<name>.log`, rotated at 1 MB.

use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::Mutex,
};

use log::{Level, LevelFilter, Metadata, Record};

const MAX_BYTES: u64 = 1024 * 1024;

struct FileLogger {
    path: PathBuf,
    file: Mutex<Option<File>>,
    echo: bool,
}

impl FileLogger {
    fn open(&self) -> Option<File> {
        if let Ok(meta) = std::fs::metadata(&self.path)
            && meta.len() > MAX_BYTES
        {
            let _ = std::fs::rename(&self.path, self.path.with_extension("old.log"));
        }
        OpenOptions::new().create(true).append(true).open(&self.path).ok()
    }
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Debug && metadata.target().starts_with("rusty_buddy")
            || metadata.level() <= Level::Warn
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            record.level(),
            record.args()
        );
        if self.echo {
            eprint!("{line}");
        }
        let mut guard = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = self.open();
        }
        let mut rotate = false;
        if let Some(file) = guard.as_mut() {
            let _ = file.write_all(line.as_bytes());
            rotate = file.metadata().map(|m| m.len() > MAX_BYTES).unwrap_or(false);
        }
        if rotate {
            *guard = None;
        }
    }

    fn flush(&self) {
        if let Some(f) = self.file.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = f.flush();
        }
    }
}

pub fn init(name: &str) {
    let logger = FileLogger {
        path: crate::paths::log_dir().join(format!("{name}.log")),
        file: Mutex::new(None),
        echo: std::env::var_os("RUSTY_BUDDY_LOG_STDERR").is_some() || cfg!(debug_assertions),
    };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(LevelFilter::Debug);
    }
    std::panic::set_hook(Box::new(|info| {
        log::error!("panic: {info}");
    }));
}
