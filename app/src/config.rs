use std::{path::Path, time::SystemTime};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Everything is English unless the user picks German in the settings.
    #[default]
    #[serde(alias = "auto")]
    En,
    De,
}

/// Light or dark settings window. `System` follows the OS and falls back to dark
/// when the OS does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// What the gauges on the display and the tray menu count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Gauges {
    /// What is left of each limit: full when fresh, empty when used up.
    #[default]
    Left,
    /// What has been used: empty when fresh, full when used up.
    Used,
}

/// Which petrol price the fuel app shows next to diesel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Petrol {
    #[default]
    E5,
    E10,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub language: Language,
    pub theme: Theme,
    /// Start with the OS session.
    pub autostart: bool,
    /// How often usage is read from each provider, in seconds.
    pub poll_interval_secs: u64,
    pub providers: ProvidersConfig,
    pub display: DisplayConfig,
    pub fuel: FuelConfig,
    pub time: TimeConfig,
    pub updates: UpdatesConfig,
}

/// The time tracking app: how bills are worked out. Customers and times live in
/// `timesheet.json` (see timesheet.rs), not here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimeConfig {
    /// Bills round the total up to this many minutes; 0 = exact.
    pub rounding_min: u32,
}

impl Default for TimeConfig {
    fn default() -> Self {
        Self { rounding_min: 15 }
    }
}

/// The fuel price app on the display (Germany only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FuelConfig {
    /// The address the user picked; empty = not set up.
    pub place: String,
    pub lat: f64,
    pub lng: f64,
    pub radius_km: f64,
    pub petrol: Petrol,
    /// The user's own free Tankerkönig API key.
    pub api_key: String,
}

impl Default for FuelConfig {
    fn default() -> Self {
        Self { place: String::new(), lat: 0.0, lng: 0.0, radius_km: 5.0, petrol: Petrol::E5, api_key: String::new() }
    }
}

impl FuelConfig {
    pub fn has_place(&self) -> bool {
        !self.place.trim().is_empty() && (self.lat != 0.0 || self.lng != 0.0)
    }

}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProvidersConfig {
    pub claude: bool,
    pub codex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayConfig {
    /// Backlight 8..=255.
    pub brightness: u8,
    /// 0/2 = portrait, 1/3 = landscape (3 = USB on the right).
    pub rotation: u8,
    /// The display turns itself off when the app has been silent this long
    /// (PC off but USB still powered, app crashed, ...).
    pub idle_timeout_secs: u32,
    /// Turn the display off whenever the PC turns its monitors off.
    pub follow_monitor_power: bool,
    pub quiet_hours: QuietHours,
    /// Fixed serial port, e.g. "COM5" or "/dev/ttyACM0". Empty = auto-detect.
    pub port: String,
    /// Show where the display senses the finger (red dot + coordinates) and log touches.
    pub touch_debug: bool,
    /// Whether gauges count what is left (default) or what is used.
    pub gauges: Gauges,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuietHours {
    pub enabled: bool,
    /// "HH:MM", local time.
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatesConfig {
    /// Look for new releases on GitHub.
    pub check: bool,
    /// Flash newer display firmware automatically when the display already runs Rusty Buddy.
    pub auto_firmware: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::En,
            theme: Theme::System,
            autostart: true,
            poll_interval_secs: 180,
            providers: ProvidersConfig::default(),
            display: DisplayConfig::default(),
            fuel: FuelConfig::default(),
            time: TimeConfig::default(),
            updates: UpdatesConfig::default(),
        }
    }
}

impl Default for ProvidersConfig {
    fn default() -> Self {
        Self { claude: true, codex: true }
    }
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            brightness: 170,
            rotation: 1,
            idle_timeout_secs: 120,
            follow_monitor_power: false,
            quiet_hours: QuietHours::default(),
            port: String::new(),
            touch_debug: false,
            gauges: Gauges::Left,
        }
    }
}

impl Default for QuietHours {
    fn default() -> Self {
        Self { enabled: false, from: "23:00".into(), to: "07:00".into() }
    }
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self { check: true, auto_firmware: true }
    }
}

impl Config {
    pub fn load() -> Self {
        Self::load_from(&crate::paths::config_file())
    }

    pub fn load_from(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(cfg) => cfg.sanitized(),
                Err(e) => {
                    log::warn!("config.toml is invalid, using defaults: {e}");
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let text = toml::to_string_pretty(self)?;
        crate::paths::write_atomic(&crate::paths::config_file(), text.as_bytes())?;
        Ok(())
    }

    pub fn sanitized(mut self) -> Self {
        self.poll_interval_secs = self.poll_interval_secs.clamp(60, 3600);
        self.display.brightness = self.display.brightness.max(8);
        self.display.rotation &= 3;
        self.display.idle_timeout_secs = self.display.idle_timeout_secs.clamp(15, 3600);
        self.fuel.api_key = self.fuel.api_key.trim().to_string();
        self.fuel.radius_km = if self.fuel.radius_km.is_finite() { self.fuel.radius_km.clamp(1.0, 25.0) } else { 5.0 };
        self.time.rounding_min = self.time.rounding_min.min(60);
        self
    }

    pub fn modified_time() -> Option<SystemTime> {
        std::fs::metadata(crate::paths::config_file()).and_then(|m| m.modified()).ok()
    }

    pub fn effective_language(&self) -> Language {
        self.language
    }
}

impl QuietHours {
    fn parse(hhmm: &str) -> Option<u32> {
        let (h, m) = hhmm.trim().split_once(':')?;
        let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
        (h < 24 && m < 60).then_some(h * 60 + m)
    }

    /// Whether `minute_of_day` (local) falls into the quiet window; handles windows across midnight.
    pub fn contains(&self, minute_of_day: u32) -> bool {
        if !self.enabled {
            return false;
        }
        let (Some(from), Some(to)) = (Self::parse(&self.from), Self::parse(&self.to)) else {
            return false;
        };
        if from == to {
            return false;
        }
        if from < to {
            (from..to).contains(&minute_of_day)
        } else {
            minute_of_day >= from || minute_of_day < to
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_across_midnight() {
        let q = QuietHours { enabled: true, from: "23:00".into(), to: "07:00".into() };
        assert!(q.contains(23 * 60));
        assert!(q.contains(3 * 60));
        assert!(!q.contains(7 * 60));
        assert!(!q.contains(12 * 60));
    }

    #[test]
    fn quiet_hours_same_day() {
        let q = QuietHours { enabled: true, from: "12:30".into(), to: "13:00".into() };
        assert!(q.contains(12 * 60 + 45));
        assert!(!q.contains(13 * 60));
    }

    #[test]
    fn partial_config_keeps_defaults() {
        let cfg: Config = toml::from_str("[display]\nbrightness = 100\n").unwrap();
        assert_eq!(cfg.display.brightness, 100);
        assert_eq!(cfg.display.rotation, 1);
        assert!(cfg.providers.claude);
        assert_eq!(cfg.language, Language::En);
        assert_eq!(cfg.theme, Theme::System);
        assert_eq!(cfg.display.gauges, Gauges::Left);
        assert!(!cfg.fuel.has_place());
        assert_eq!(cfg.fuel.radius_km, 5.0);
    }

    #[test]
    fn old_auto_language_reads_as_english() {
        let cfg: Config = toml::from_str("language = \"auto\"\n").unwrap();
        assert_eq!(cfg.language, Language::En);
    }
}
