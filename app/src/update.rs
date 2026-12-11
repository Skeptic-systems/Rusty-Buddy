//! Self-update from GitHub Releases.
//!
//! The latest release is compared with this build. Each release carries one
//! binary per platform (`rusty-buddy-<os>-<arch>[.exe]`); its SHA-256 comes from
//! GitHub's asset digest or a `<asset>.sha256` file next to it. The new binary
//! replaces the running one in place, then the app restarts itself.
//!
//! While the repository is private, set RUSTY_BUDDY_GITHUB_TOKEN to a token with
//! read access; public releases need no token.

use std::io::Read;

use anyhow::{Context, bail};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const OWNER: &str = "Skeptic-systems";
pub const REPO: &str = "Rusty-Buddy";

pub fn repo_url() -> String {
    format!("https://github.com/{OWNER}/{REPO}")
}

#[derive(Debug, Clone, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GhAsset {
    name: String,
    url: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Release {
    pub version: Version,
    pub url: String,
    binary: Option<GhAsset>,
    checksum_file: Option<GhAsset>,
}

impl Release {
    pub fn installable(&self) -> bool {
        self.binary.is_some()
    }
}

pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("valid crate version")
}

pub fn asset_name() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        _ => "linux",
    };
    let ext = if cfg!(windows) { ".exe" } else { "" };
    format!("rusty-buddy-{os}-{}{ext}", std::env::consts::ARCH)
}

fn token() -> Option<String> {
    std::env::var("RUSTY_BUDDY_GITHUB_TOKEN").ok().filter(|t| !t.trim().is_empty())
}

fn get(http: &ureq::Agent, url: &str, accept: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    let mut req = http.get(url).header("Accept", accept).header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(t) = token() {
        req = req.header("Authorization", &format!("Bearer {t}"));
    }
    req
}

/// Newest release that is newer than this build, if any.
pub fn check(http: &ureq::Agent) -> anyhow::Result<Option<Release>> {
    let url = format!("https://api.github.com/repos/{OWNER}/{REPO}/releases/latest");
    let mut resp = get(http, &url, "application/vnd.github+json").call()?;
    match resp.status().as_u16() {
        200 => {}
        404 => return Ok(None), // no release yet (or private repo without token)
        403 | 429 => bail!("GitHub rate limit reached; will retry later"),
        s => bail!("GitHub answered HTTP {s}"),
    }
    let gh: GhRelease = resp.body_mut().read_json().context("parse GitHub release")?;
    if gh.draft || gh.prerelease {
        return Ok(None);
    }
    let Ok(version) = Version::parse(gh.tag_name.trim_start_matches('v')) else {
        bail!("release tag {} is not a version", gh.tag_name);
    };
    if version <= current_version() {
        return Ok(None);
    }
    let name = asset_name();
    let binary = gh.assets.iter().find(|a| a.name == name).cloned();
    let checksum_file = gh.assets.iter().find(|a| a.name == format!("{name}.sha256")).cloned();
    Ok(Some(Release { version, url: gh.html_url, binary, checksum_file }))
}

fn download(http: &ureq::Agent, asset: &GhAsset, limit: u64) -> anyhow::Result<Vec<u8>> {
    // With a token, private assets must come through the API URL.
    let url = if token().is_some() { &asset.url } else { &asset.browser_download_url };
    let mut resp = get(http, url, "application/octet-stream").call()?;
    if !resp.status().is_success() {
        bail!("download of {} failed (HTTP {})", asset.name, resp.status());
    }
    let mut bytes = Vec::new();
    resp.body_mut().with_config().limit(limit).reader().read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn expected_sha256(http: &ureq::Agent, release: &Release) -> anyhow::Result<String> {
    if let Some(d) = release.binary.as_ref().and_then(|a| a.digest.as_deref())
        && let Some(hex) = d.strip_prefix("sha256:")
    {
        return Ok(hex.to_lowercase());
    }
    let file = release.checksum_file.as_ref().context("release has no checksum for this platform")?;
    let text = String::from_utf8(download(http, file, 4096)?)?;
    let hex = text.split_whitespace().next().context("empty checksum file")?;
    Ok(hex.to_lowercase())
}

/// Downloads, verifies and swaps in the new binary. The caller restarts the app.
pub fn install(http: &ureq::Agent, release: &Release) -> anyhow::Result<()> {
    let asset = release.binary.as_ref().context("no download for this platform")?;
    let expected = expected_sha256(http, release)?;
    let bytes = download(http, asset, 300 * 1024 * 1024)?;
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual != expected {
        bail!("checksum mismatch for {} (expected {expected}, got {actual})", asset.name);
    }
    let exe = std::env::current_exe()?;
    let staged = exe.with_extension("update");
    std::fs::write(&staged, &bytes).context("write update")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
    }
    let result = self_replace::self_replace(&staged).context("replace the running program");
    let _ = std::fs::remove_file(&staged);
    result?;
    log::info!("updated to {}", release.version);
    Ok(())
}

/// Starts the freshly installed binary; the caller exits right after.
pub fn restart() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    // On Linux the path of a replaced binary may carry " (deleted)".
    let exe = std::path::PathBuf::from(exe.to_string_lossy().trim_end_matches(" (deleted)").to_string());
    std::process::Command::new(exe).arg("--after-update").spawn()?;
    Ok(())
}
