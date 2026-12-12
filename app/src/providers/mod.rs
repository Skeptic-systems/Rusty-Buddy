//! Usage providers: each one finds a locally installed AI tool, reuses its login
//! and reads the account's rate-limit windows. Nothing here spends tokens.

pub mod claude;
pub mod codex;

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// One rate-limit window, e.g. "5h" or "weekly".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Window {
    /// Stable id, e.g. "five_hour", "seven_day_opus".
    pub id: String,
    /// 0..=100, None when the provider reported the window without a value.
    pub used_percent: Option<f64>,
    /// Unix seconds.
    pub resets_at: Option<i64>,
    pub duration_mins: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub plan: Option<String>,
    pub account: Option<String>,
    /// Primary (short) window first, then the weekly one, then extras.
    pub windows: Vec<Window>,
}

/// Seconds from a `Retry-After` header (only the delta-seconds form; dates are rare here).
pub fn retry_after<B>(resp: &ureq::http::Response<B>) -> Option<u64> {
    resp.headers().get("retry-after")?.to_str().ok()?.trim().parse().ok()
}

#[derive(Debug)]
pub enum FetchError {
    /// Provider asked us to slow down (HTTP 429), optionally saying for how long (seconds).
    RateLimited(Option<u64>),
    /// Login expired or rejected and not renewable here.
    Auth(String),
    /// The tool is installed but nobody ever signed in to it on this PC.
    NoLogin(String),
    Other(anyhow::Error),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::RateLimited(_) => f.write_str("busy right now, trying again soon"),
            FetchError::Auth(m) | FetchError::NoLogin(m) => f.write_str(m),
            FetchError::Other(e) => write!(f, "{e:#}"),
        }
    }
}

impl From<anyhow::Error> for FetchError {
    fn from(e: anyhow::Error) -> Self {
        FetchError::Other(e)
    }
}

impl From<ureq::Error> for FetchError {
    fn from(e: ureq::Error) -> Self {
        FetchError::Other(anyhow::Error::new(e))
    }
}

pub trait Provider: Send {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// Accent colour on the display, 0xRRGGBB.
    fn color(&self) -> u32;
    /// True when the tool is installed or a login for it exists.
    fn detect(&self) -> bool;
    fn fetch(&mut self, http: &ureq::Agent) -> Result<Usage, FetchError>;
}

pub fn all() -> Vec<Box<dyn Provider>> {
    vec![Box::new(claude::Claude::default()), Box::new(codex::Codex)]
}

pub fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(25)))
        .http_status_as_error(false)
        .user_agent(format!("rusty-buddy/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Human label for a window, short enough for the display.
pub fn window_label(w: &Window, lang: crate::config::Language) -> String {
    use crate::config::Language::De;
    let de = lang == De;
    let model = |id: &str| -> Option<String> {
        let rest = id.strip_prefix("seven_day_").or_else(|| id.strip_prefix("five_hour_"))?;
        let mut name: String = rest.replace('_', " ");
        if let Some(first) = name.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        Some(name)
    };
    let duration = w.duration_mins.or(match w.id.as_str() {
        id if id.starts_with("five_hour") => Some(300),
        id if id.starts_with("seven_day") => Some(10080),
        _ => None,
    });
    let base = match duration {
        Some(m) if m <= 24 * 60 && m % 60 == 0 => {
            if de { format!("{} Std", m / 60) } else { format!("{}h", m / 60) }
        }
        Some(m) if m <= 24 * 60 => format!("{m} min"),
        Some(m) if (6 * 1440..=8 * 1440).contains(&m) => (if de { "Woche" } else { "Week" }).to_string(),
        Some(m) if m >= 28 * 1440 => (if de { "Monat" } else { "Month" }).to_string(),
        Some(m) => format!("{}d", m / 1440),
        None => w.id.replace('_', " "),
    };
    match model(&w.id) {
        Some(m) => format!("{m} {base}"),
        None => base,
    }
}

pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Spawns a console program without flashing a terminal window on Windows.
pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Language;

    fn w(id: &str, d: Option<u32>) -> Window {
        Window { id: id.into(), used_percent: Some(1.0), resets_at: None, duration_mins: d }
    }

    #[test]
    fn labels() {
        assert_eq!(window_label(&w("five_hour", None), Language::En), "5h");
        assert_eq!(window_label(&w("seven_day", None), Language::De), "Woche");
        assert_eq!(window_label(&w("seven_day_opus", None), Language::En), "Opus Week");
        assert_eq!(window_label(&w("primary", Some(300)), Language::De), "5 Std");
    }
}
