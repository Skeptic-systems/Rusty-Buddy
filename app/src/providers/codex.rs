//! OpenAI Codex (ChatGPT plan).
//!
//! Fast path: the ChatGPT login in `$CODEX_HOME/auth.json` (default `~/.codex`)
//! and `GET https://chatgpt.com/backend-api/wham/usage`, the endpoint Codex
//! itself uses for `/status`.
//! Fallback (expired/missing token, keyring-stored logins): ask the installed
//! Codex CLI through `codex app-server` (JSON-RPC `account/rateLimits/read`).
//! The app-server renews the login on its own, so we never touch Codex tokens.

use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::Stdio,
    sync::mpsc,
    time::Duration,
};

use anyhow::{Context, anyhow, bail};
use base64::Engine;
use serde_json::{Value, json};

use super::{FetchError, Provider, Usage, Window};

const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const APP_SERVER_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Default)]
pub struct Codex;

pub fn home() -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::paths::home().join(".codex"))
}

fn auth_file() -> PathBuf {
    home().join("auth.json")
}

struct Auth {
    access_token: Option<String>,
    account_id: Option<String>,
    id_token: Option<String>,
}

fn load_auth() -> Option<Auth> {
    let bytes = std::fs::read(auth_file()).ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let t = &v["tokens"];
    let s = |k: &str| t[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    Some(Auth { access_token: s("access_token"), account_id: s("account_id"), id_token: s("id_token") })
}

fn jwt_claims(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn jwt_expired(token: &str) -> bool {
    jwt_claims(token)
        .and_then(|c| c["exp"].as_i64())
        .is_some_and(|exp| exp <= chrono::Utc::now().timestamp() + 30)
}

fn account_from_id_token(token: &str) -> Option<String> {
    let c = jwt_claims(token)?;
    ["name", "email"]
        .iter()
        .find_map(|k| c[*k].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string))
}

fn nice_plan(plan: &str) -> String {
    match plan.to_lowercase().as_str() {
        "plus" => "Plus".into(),
        "pro" => "Pro".into(),
        "team" => "Team".into(),
        "business" => "Business".into(),
        "enterprise" => "Enterprise".into(),
        "edu" => "Edu".into(),
        "free" => "Free".into(),
        other => {
            let mut s = other.to_string();
            if let Some(f) = s.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            s
        }
    }
}

fn window_id(secs: Option<u64>, fallback: &str) -> String {
    match secs {
        Some(18_000) => "five_hour".into(),
        Some(604_800) => "seven_day".into(),
        _ => fallback.into(),
    }
}

/// `wham/usage`: `rate_limit.primary_window = {used_percent, limit_window_seconds, reset_at}`.
pub fn parse_wham(v: &Value) -> anyhow::Result<Usage> {
    let rl = v.get("rate_limit").context("Codex usage has no rate_limit")?;
    let mut windows = Vec::new();
    for (key, fallback) in [("primary_window", "primary"), ("secondary_window", "secondary")] {
        let Some(w) = rl.get(key).filter(|w| w.is_object()) else { continue };
        let secs = w["limit_window_seconds"].as_u64();
        windows.push(Window {
            id: window_id(secs, fallback),
            used_percent: w["used_percent"].as_f64().map(|u| u.clamp(0.0, 100.0)),
            resets_at: w["reset_at"].as_i64(),
            duration_mins: secs.map(|s| (s / 60) as u32),
        });
    }
    if let Some(extra) = v.get("additional_rate_limits").and_then(Value::as_array) {
        for entry in extra {
            let name = entry["limit_name"].as_str().unwrap_or("extra");
            let w = entry.pointer("/rate_limit/primary_window").or_else(|| entry.get("primary_window"));
            if let Some(w) = w.filter(|w| w.is_object()) {
                let secs = w["limit_window_seconds"].as_u64();
                windows.push(Window {
                    id: format!("{}_{}", window_id(secs, "window"), name.replace(['-', ' '], "_")),
                    used_percent: w["used_percent"].as_f64().map(|u| u.clamp(0.0, 100.0)),
                    resets_at: w["reset_at"].as_i64(),
                    duration_mins: secs.map(|s| (s / 60) as u32),
                });
            }
        }
    }
    anyhow::ensure!(!windows.is_empty(), "Codex reported no usage windows");
    Ok(Usage {
        plan: v["plan_type"].as_str().map(nice_plan),
        account: v["email"].as_str().map(str::to_string),
        windows,
    })
}

/// app-server: `result.rateLimits.primary = {usedPercent, resetsAt, windowDurationMins}`.
pub fn parse_app_server(v: &Value) -> anyhow::Result<Usage> {
    let rl = v.pointer("/result/rateLimits").context("app-server returned no rateLimits")?;
    let mut windows = Vec::new();
    for (key, fallback) in [("primary", "primary"), ("secondary", "secondary")] {
        let Some(w) = rl.get(key).filter(|w| w.is_object()) else { continue };
        let mins = w["windowDurationMins"].as_u64();
        windows.push(Window {
            id: window_id(mins.map(|m| m * 60), fallback),
            used_percent: w["usedPercent"].as_f64().map(|u| u.clamp(0.0, 100.0)),
            resets_at: w["resetsAt"].as_i64(),
            duration_mins: mins.map(|m| m as u32),
        });
    }
    anyhow::ensure!(!windows.is_empty(), "Codex reported no usage windows");
    Ok(Usage { plan: rl["planType"].as_str().map(nice_plan), account: None, windows })
}

fn codex_executable() -> Option<PathBuf> {
    if let Ok(p) = which::which("codex") {
        return Some(p);
    }
    // npm global installs are not always on PATH for GUI sessions.
    let home = crate::paths::home();
    let candidates: Vec<PathBuf> = if cfg!(windows) {
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home.join("AppData/Roaming"));
        vec![appdata.join("npm/codex.cmd")]
    } else {
        vec![
            home.join(".local/bin/codex"),
            home.join(".npm-global/bin/codex"),
            home.join(".bun/bin/codex"),
            PathBuf::from("/usr/local/bin/codex"),
            PathBuf::from("/opt/homebrew/bin/codex"),
        ]
    };
    candidates.into_iter().find(|p| p.exists())
}

fn read_via_app_server() -> anyhow::Result<Usage> {
    let exe = codex_executable().context("Codex CLI not found")?;
    let mut child = super::hidden_command(&exe)
        .args(["-s", "read-only", "-a", "never", "app-server"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("start {}", exe.display()))?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    let stdout = child.stdout.take().context("no stdout")?;
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    let result = (|| -> anyhow::Result<Usage> {
        let mut send = |v: Value| -> anyhow::Result<()> {
            serde_json::to_writer(&mut stdin, &v)?;
            stdin.write_all(b"\n")?;
            stdin.flush()?;
            Ok(())
        };
        let wait = |id: u64| -> anyhow::Result<Value> {
            let deadline = std::time::Instant::now() + APP_SERVER_TIMEOUT;
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                let line = rx.recv_timeout(left).map_err(|_| anyhow!("Codex app-server did not answer"))?;
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                if v["id"].as_u64() == Some(id) {
                    if let Some(err) = v.get("error") {
                        bail!("Codex app-server error: {err}");
                    }
                    return Ok(v);
                }
            }
        };
        send(json!({"id": 1, "method": "initialize", "params": {
            "clientInfo": {"name": "Rusty Buddy", "version": env!("CARGO_PKG_VERSION")},
            "capabilities": {"experimentalApi": true}
        }}))?;
        wait(1)?;
        send(json!({"method": "initialized", "params": {}}))?;
        send(json!({"id": 2, "method": "account/rateLimits/read", "params": null}))?;
        parse_app_server(&wait(2)?)
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

impl Provider for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }
    fn name(&self) -> &'static str {
        "Codex"
    }
    fn color(&self) -> u32 {
        0x20A8B0
    }

    fn detect(&self) -> bool {
        auth_file().exists() || codex_executable().is_some()
    }

    fn fetch(&mut self, http: &ureq::Agent) -> Result<Usage, FetchError> {
        let auth = load_auth();
        let account = auth.as_ref().and_then(|a| a.id_token.as_deref()).and_then(account_from_id_token);

        if let Some(Auth { access_token: Some(token), account_id, .. }) = &auth
            && !jwt_expired(token)
        {
            let mut req = http
                .get(USAGE_URL)
                .header("Authorization", &format!("Bearer {token}"))
                .header("Accept", "application/json");
            if let Some(id) = account_id {
                req = req.header("ChatGPT-Account-Id", id);
            }
            let mut resp = req.call()?;
            match resp.status().as_u16() {
                200..=299 => {
                    let v: Value = resp.body_mut().read_json().context("parse Codex usage")?;
                    let mut usage = parse_wham(&v)?;
                    usage.account = account.or(usage.account);
                    return Ok(usage);
                }
                429 => return Err(FetchError::RateLimited(super::retry_after(&resp))),
                status => log::info!("Codex usage endpoint answered HTTP {status}; asking the Codex CLI"),
            }
        }

        match read_via_app_server() {
            Ok(mut usage) => {
                usage.account = account;
                Ok(usage)
            }
            Err(e) if auth.is_none() => Err(FetchError::NoLogin(format!("No Codex login found ({e:#}). Run `codex login`."))),
            Err(e) => Err(FetchError::Other(e.context("Codex login expired and the Codex CLI could not renew it"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wham() {
        let v = json!({
            "plan_type": "plus",
            "rate_limit": {
                "primary_window": {"used_percent": 12, "limit_window_seconds": 18000, "reset_at": 1700003600},
                "secondary_window": {"used_percent": 44, "limit_window_seconds": 604800, "reset_at": 1700475600}
            },
            "additional_rate_limits": [{"limit_name": "gpt-reserve", "rate_limit": {"primary_window": {"used_percent": 0, "limit_window_seconds": 604800, "reset_at": 1700604800}}}]
        });
        let u = parse_wham(&v).unwrap();
        assert_eq!(u.plan.as_deref(), Some("Plus"));
        assert_eq!(u.windows[0].id, "five_hour");
        assert_eq!(u.windows[0].used_percent, Some(12.0));
        assert_eq!(u.windows[1].id, "seven_day");
        assert_eq!(u.windows[2].id, "seven_day_gpt_reserve");
    }

    #[test]
    fn parses_app_server() {
        let v = json!({"id": 2, "result": {"rateLimits": {
            "primary": {"usedPercent": 27, "resetsAt": 1700003600, "windowDurationMins": 300},
            "secondary": {"usedPercent": 14, "resetsAt": 1700475600, "windowDurationMins": 10080},
            "planType": "pro"
        }}});
        let u = parse_app_server(&v).unwrap();
        assert_eq!(u.plan.as_deref(), Some("Pro"));
        assert_eq!(u.windows[0].id, "five_hour");
        assert_eq!(u.windows[1].used_percent, Some(14.0));
    }
}
