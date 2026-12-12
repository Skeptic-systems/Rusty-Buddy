//! Requests from the settings window (or a second launch) to the running tray app.
//! One small JSON file per request in `<data>/ipc`; the tray app picks them up
//! within half a second. No sockets, no ports, works the same on every OS.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Request {
    OpenSettings,
    Refresh,
    FlashFirmware { port: String },
    CheckUpdate,
    InstallUpdate,
    InstallUdevRule,
    SetDisplay { on: bool },
    /// The settings window shows the live view; repeated every few seconds while it does.
    Mirror,
    /// A click on the live view, as a tap at display pixel (x, y).
    Tap { x: i32, y: i32 },
    /// Stop the running timer (tray menu).
    TimeStop,
    Quit,
}

pub fn send(req: &Request) -> anyhow::Result<()> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = crate::paths::ipc_dir().join(format!("{nanos}-{}.json", std::process::id()));
    crate::paths::write_atomic(&path, &serde_json::to_vec(req)?)?;
    Ok(())
}

/// Takes all pending requests, oldest first.
pub fn take() -> Vec<Request> {
    let Ok(entries) = std::fs::read_dir(crate::paths::ipc_dir()) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let bytes = std::fs::read(&p).ok();
            let _ = std::fs::remove_file(&p);
            serde_json::from_slice(&bytes?).ok()
        })
        .collect()
}
