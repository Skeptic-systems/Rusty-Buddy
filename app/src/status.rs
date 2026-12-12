//! Runtime status the tray process publishes for the settings window (status.json).

use serde::{Deserialize, Serialize};

use crate::providers::Usage;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub app_version: String,
    pub pid: u32,
    pub written_at: i64,
    pub device: DeviceStatus,
    pub providers: Vec<ProviderStatus>,
    pub update: UpdateStatus,
    pub flash: FlashStatus,
    pub embedded_firmware: Option<String>,
    /// What the app currently wants the display to do.
    pub display_on: bool,
    pub display_off_reason: Option<String>,
    /// Estimated API value of the local sessions (None until the first scan finished).
    pub costs: Option<crate::costs::CostSummary>,
    /// A Rusty Buddy display has been connected at least once.
    pub paired: bool,
    pub fuel: FuelStatus,
}

/// The fuel app's data source, for the settings window.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FuelStatus {
    /// Place and key are set; prices are being read.
    pub active: bool,
    pub loading: bool,
    /// Stations within the radius at the last reading.
    pub stations: usize,
    pub error: Option<String>,
    /// The Tankerkönig key was refused.
    pub key_refused: bool,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceStatus {
    pub connected: bool,
    pub port: Option<String>,
    pub firmware: Option<String>,
    pub board: Option<String>,
    /// ESP32-S3 boards that are plugged in but do not run Rusty Buddy yet.
    pub unflashed_ports: Vec<String>,
    /// Linux: the serial device exists but we may not open it (udev rule missing).
    pub permission_denied: bool,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderStatus {
    pub id: String,
    pub name: String,
    pub color: u32,
    pub detected: bool,
    pub enabled: bool,
    pub usage: Option<Usage>,
    pub ok: bool,
    pub error: Option<String>,
    /// The error is a temporary "slow down" from the provider, not a real problem.
    pub rate_limited: bool,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateStatus {
    pub checking: bool,
    pub available: Option<String>,
    pub release_url: Option<String>,
    pub installing: bool,
    pub error: Option<String>,
    pub last_check: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlashStatus {
    pub active: bool,
    pub progress: f32,
    pub message: String,
    pub error: Option<String>,
    pub finished_ok: bool,
}

impl Status {
    pub fn read() -> Option<Status> {
        let bytes = std::fs::read(crate::paths::status_file()).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn write(&self) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = crate::paths::write_atomic(&crate::paths::status_file(), &bytes);
        }
    }
}
