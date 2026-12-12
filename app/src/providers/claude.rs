//! Claude (Claude Code / Claude subscription).
//!
//! Reuses the OAuth login Claude Code keeps in `~/.claude/.credentials.json`
//! (`$CLAUDE_CONFIG_DIR` respected; macOS: Keychain item "Claude Code-credentials")
//! and reads `GET https://api.anthropic.com/api/oauth/usage`, the same endpoint
//! Claude Code's `/usage` uses. No model request is ever sent.
//!
//! Claude Code renews its token only while it runs. When the token has expired
//! we renew it exactly like Claude Code (single-use refresh token) and write the
//! new pair back into the same file, re-reading it before the write so a renewal
//! Claude Code finished in the meantime always wins.

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{Context, anyhow};
use serde_json::Value;

use super::{FetchError, Provider, Usage, Window};

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const PROFILE_URL: &str = "https://api.anthropic.com/api/oauth/profile";
const TOKEN_URL: &str = "https://platform.claude.com/v1/oauth/token";
const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const OAUTH_BETA: &str = "oauth-2025-04-20";
const PROFILE_TTL: Duration = Duration::from_secs(3600);
const RENEW_RETRY: Duration = Duration::from_secs(300);

static RENEW_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default)]
pub struct Claude {
    profile: Option<(Instant, Option<String>)>,
    last_failed_renewal: Option<(String, Instant)>,
}

struct Credentials {
    access_token: String,
    refresh_token: Option<String>,
    expires_at_ms: Option<i64>,
    plan: Option<String>,
    /// Where the login came from; only file logins are renewed here.
    file: Option<PathBuf>,
}

impl Credentials {
    fn expired(&self) -> bool {
        self.access_token.is_empty()
            || self.expires_at_ms.is_some_and(|ms| ms <= chrono::Utc::now().timestamp_millis() + 30_000)
    }
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::paths::home().join(".claude"))
}

fn credentials_file() -> PathBuf {
    config_dir().join(".credentials.json")
}

fn plan_name(subscription: Option<&str>, tier: Option<&str>) -> Option<String> {
    let sub = subscription?.trim().to_lowercase();
    if sub.is_empty() {
        return None;
    }
    let mut name = match sub.as_str() {
        "pro" => "Pro".to_string(),
        "max" => "Max".to_string(),
        "team" => "Team".to_string(),
        "enterprise" => "Enterprise".to_string(),
        other => {
            let mut s = other.to_string();
            if let Some(f) = s.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            s
        }
    };
    if let Some(tier) = tier {
        for mult in ["20x", "5x"] {
            if tier.contains(mult) {
                name = format!("{name} {mult}");
            }
        }
    }
    Some(name)
}

fn parse_credentials(file: &Value, path: Option<PathBuf>) -> anyhow::Result<Credentials> {
    let oauth = file
        .get("claudeAiOauth")
        .context("Claude login has no OAuth session; run `claude` and sign in")?;
    let s = |k: &str| oauth.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    let access_token = s("accessToken").unwrap_or_default().to_string();
    let refresh_token = s("refreshToken").map(str::to_string);
    anyhow::ensure!(
        !access_token.is_empty() || refresh_token.is_some(),
        "Claude login is empty; run `claude` and sign in"
    );
    Ok(Credentials {
        access_token,
        refresh_token,
        expires_at_ms: oauth.get("expiresAt").and_then(Value::as_i64),
        plan: plan_name(s("subscriptionType"), s("rateLimitTier")),
        file: path,
    })
}

fn read_file(path: &PathBuf) -> anyhow::Result<Value> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parse {}", path.display()))
}

#[cfg(target_os = "macos")]
fn keychain_credentials() -> anyhow::Result<Credentials> {
    let out = std::process::Command::new("security")
        .args(["find-generic-password", "-s", "Claude Code-credentials", "-w"])
        .output()
        .context("run `security`")?;
    anyhow::ensure!(out.status.success(), "no Claude login in the Keychain");
    let value: Value = serde_json::from_slice(&out.stdout).context("parse Keychain login")?;
    parse_credentials(&value, None)
}

fn load_credentials() -> anyhow::Result<Credentials> {
    let path = credentials_file();
    match read_file(&path) {
        Ok(value) => parse_credentials(&value, Some(path)),
        #[cfg(target_os = "macos")]
        Err(_) => keychain_credentials(),
        #[cfg(not(target_os = "macos"))]
        Err(e) => Err(e.context("no Claude login found; install Claude Code and sign in")),
    }
}

impl Claude {
    /// Renews an expired file login. Returns fresh credentials.
    fn renew(&mut self, http: &ureq::Agent, creds: &Credentials) -> Result<Credentials, FetchError> {
        let (Some(path), Some(refresh)) = (creds.file.clone(), creds.refresh_token.clone()) else {
            return Err(FetchError::Auth("Claude login expired. Open Claude Code once to renew it.".into()));
        };
        if let Some((token, at)) = &self.last_failed_renewal
            && *token == refresh
            && at.elapsed() < RENEW_RETRY
        {
            return Err(FetchError::Auth("Claude login expired; renewal will be retried shortly.".into()));
        }
        let _guard = RENEW_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        // Claude Code may have renewed it meanwhile.
        let current = read_file(&path)?;
        let current_creds = parse_credentials(&current, Some(path.clone()))?;
        if current_creds.refresh_token.as_deref() != Some(refresh.as_str()) && !current_creds.expired() {
            return Ok(current_creds);
        }

        let scopes = current["claudeAiOauth"]["scopes"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        let mut body = serde_json::json!({
            "grant_type": "refresh_token",
            "refresh_token": refresh,
            "client_id": CLIENT_ID,
        });
        if !scopes.is_empty() {
            body["scope"] = Value::String(scopes);
        }
        let mut resp = http
            .post(TOKEN_URL)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send(body.to_string())?;
        let status = resp.status().as_u16();
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        match status {
            200..=299 => {}
            429 => return Err(FetchError::RateLimited(super::retry_after(&resp))),
            400 | 401 if text.contains("invalid_grant") => {
                self.last_failed_renewal = Some((refresh, Instant::now()));
                return Err(FetchError::Auth("Claude no longer accepts this login. Run `claude` and sign in again.".into()));
            }
            _ => {
                self.last_failed_renewal = Some((refresh, Instant::now()));
                return Err(FetchError::Other(anyhow!("Claude login renewal failed (HTTP {status})")));
            }
        }
        let renewed: Value = serde_json::from_str(&text).context("parse renewal response")?;
        let access = renewed["access_token"].as_str().filter(|t| !t.is_empty()).context("renewal returned no token")?;
        let expires_in = renewed["expires_in"].as_i64().unwrap_or(3600);

        // Re-read right before writing: never clobber a renewal Claude Code just made.
        let mut file = read_file(&path)?;
        if file["claudeAiOauth"]["refreshToken"].as_str() != Some(refresh.as_str()) {
            log::info!("Claude Code renewed the login first; keeping its tokens");
            return Ok(parse_credentials(&file, Some(path))?);
        }
        let oauth = file["claudeAiOauth"].as_object_mut().context("login lost its OAuth block")?;
        let now_ms = chrono::Utc::now().timestamp_millis();
        oauth.insert("accessToken".into(), access.into());
        oauth.insert("expiresAt".into(), (now_ms + expires_in * 1000).into());
        if let Some(rt) = renewed["refresh_token"].as_str().filter(|t| !t.is_empty()) {
            oauth.insert("refreshToken".into(), rt.into());
        }
        if let Some(secs) = renewed["refresh_token_expires_in"].as_i64() {
            oauth.insert("refreshTokenExpiresAt".into(), (now_ms + secs * 1000).into());
        }
        if let Some(scope) = renewed["scope"].as_str().filter(|s| !s.trim().is_empty()) {
            oauth.insert("scopes".into(), scope.split_whitespace().map(Value::from).collect());
        }
        let text = serde_json::to_string_pretty(&file).context("encode login")?;
        crate::paths::write_atomic(&path, text.as_bytes()).context("save renewed Claude login")?;
        log::info!("Claude login renewed");
        Ok(parse_credentials(&file, Some(path))?)
    }

    fn account_name(&mut self, http: &ureq::Agent, token: &str) -> Option<String> {
        if let Some((at, name)) = &self.profile
            && at.elapsed() < PROFILE_TTL
        {
            return name.clone();
        }
        let name = (|| -> Option<String> {
            let mut resp = http
                .get(PROFILE_URL)
                .header("Authorization", &format!("Bearer {token}"))
                .header("anthropic-beta", OAUTH_BETA)
                .header("Accept", "application/json")
                .call()
                .ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let v: Value = resp.body_mut().read_json().ok()?;
            let acc = &v["account"];
            ["display_name", "full_name", "email"]
                .iter()
                .find_map(|k| acc[*k].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string))
        })();
        self.profile = Some((Instant::now(), name.clone()));
        name
    }

    fn request_usage(&self, http: &ureq::Agent, token: &str) -> Result<Result<Value, u16>, FetchError> {
        let mut resp = http
            .get(USAGE_URL)
            .header("Authorization", &format!("Bearer {token}"))
            .header("anthropic-beta", OAUTH_BETA)
            .header("Accept", "application/json")
            .call()?;
        let status = resp.status().as_u16();
        match status {
            200..=299 => Ok(Ok(resp.body_mut().read_json().context("parse Claude usage")?)),
            429 => Err(FetchError::RateLimited(super::retry_after(&resp))),
            other => Ok(Err(other)),
        }
    }
}

pub fn parse_usage(v: &Value) -> anyhow::Result<Vec<Window>> {
    let obj = v.as_object().context("Claude usage is not an object")?;
    let mut windows: Vec<Window> = obj
        .iter()
        .filter(|(k, _)| k.starts_with("five_hour") || k.starts_with("seven_day") || k.starts_with("monthly"))
        .filter_map(|(k, w)| {
            let used = w.get("utilization")?.as_f64().filter(|u| u.is_finite())?;
            Some(Window {
                id: k.clone(),
                used_percent: Some(used.clamp(0.0, 100.0)),
                resets_at: w
                    .get("resets_at")
                    .and_then(Value::as_str)
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .map(|d| d.timestamp()),
                duration_mins: w.get("window_duration_mins").and_then(Value::as_u64).map(|m| m as u32),
            })
        })
        .collect();
    let rank = |id: &str| match id {
        "five_hour" => 0,
        "seven_day" => 1,
        _ => 2,
    };
    windows.sort_by(|a, b| rank(&a.id).cmp(&rank(&b.id)).then(a.id.cmp(&b.id)));
    anyhow::ensure!(!windows.is_empty(), "Claude reported no usage windows");
    Ok(windows)
}

impl Provider for Claude {
    fn id(&self) -> &'static str {
        "claude"
    }
    fn name(&self) -> &'static str {
        "Claude"
    }
    fn color(&self) -> u32 {
        0xD97757
    }

    fn detect(&self) -> bool {
        credentials_file().exists() || which::which("claude").is_ok() || cfg!(target_os = "macos") && config_dir().exists()
    }

    fn fetch(&mut self, http: &ureq::Agent) -> Result<Usage, FetchError> {
        let mut creds = load_credentials().map_err(|e| FetchError::NoLogin(format!("{e:#}")))?;
        if creds.expired() {
            creds = self.renew(http, &creds)?;
        }
        let mut body = self.request_usage(http, &creds.access_token)?;
        if matches!(body, Err(401)) && creds.refresh_token.is_some() {
            // Token revoked before its expiry (e.g. signed in elsewhere): renew once.
            creds.expires_at_ms = Some(0);
            creds = self.renew(http, &creds)?;
            body = self.request_usage(http, &creds.access_token)?;
        }
        let body = match body {
            Ok(v) => v,
            Err(401 | 403) => {
                return Err(FetchError::Auth("Claude login rejected. Run `claude` and sign in again.".into()));
            }
            Err(status) => return Err(FetchError::Other(anyhow!("Claude usage request failed (HTTP {status})"))),
        };
        let windows = parse_usage(&body)?;
        let account = self.account_name(http, &creds.access_token);
        Ok(Usage { plan: creds.plan, account, windows })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usage_payload() {
        let v = serde_json::json!({
            "five_hour": {"utilization": 42.4, "resets_at": "2026-12-10T22:00:00+00:00"},
            "seven_day": {"utilization": 12.0, "resets_at": "2026-12-15T08:00:00Z"},
            "seven_day_opus": {"utilization": 3.0, "resets_at": null},
            "seven_day_sonnet": null,
            "extra_usage": {"is_enabled": false, "utilization": null},
        });
        let w = parse_usage(&v).unwrap();
        assert_eq!(w.len(), 3);
        assert_eq!(w[0].id, "five_hour");
        assert_eq!(w[0].used_percent, Some(42.4));
        assert!(w[0].resets_at.is_some());
        assert_eq!(w[1].id, "seven_day");
        assert_eq!(w[2].id, "seven_day_opus");
    }

    #[test]
    fn plan_names() {
        assert_eq!(plan_name(Some("max"), Some("default_claude_max_20x")).as_deref(), Some("Max 20x"));
        assert_eq!(plan_name(Some("pro"), Some("default")).as_deref(), Some("Pro"));
        assert_eq!(plan_name(None, None), None);
    }
}
