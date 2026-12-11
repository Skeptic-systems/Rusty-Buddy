use std::path::PathBuf;

use directories::{BaseDirs, ProjectDirs};

fn project() -> ProjectDirs {
    ProjectDirs::from("", "", "rusty-buddy").expect("no home directory")
}

/// `config.toml` lives here (Windows: %APPDATA%\rusty-buddy\config, Linux: ~/.config/rusty-buddy).
pub fn config_dir() -> PathBuf {
    let dir = project().config_dir().to_path_buf();
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.toml")
}

/// Runtime files: status.json, logs, IPC requests.
pub fn data_dir() -> PathBuf {
    let dir = project().data_local_dir().to_path_buf();
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn status_file() -> PathBuf {
    data_dir().join("status.json")
}

pub fn log_dir() -> PathBuf {
    let dir = data_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn ipc_dir() -> PathBuf {
    let dir = data_dir().join("ipc");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn home() -> PathBuf {
    BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Writes a file in one step so readers never see half of it.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!(
        "{}.tmp{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or(""),
        std::process::id()
    ));
    std::fs::write(&tmp, bytes)?;
    // Windows can briefly refuse the swap while another process reads the target.
    let mut last = None;
    for _ in 0..10 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last.unwrap())
}
