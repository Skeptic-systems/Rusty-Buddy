//! Estimated API cost of the local Claude Code and Codex sessions.
//!
//! Both tools write every request into JSONL logs on disk:
//!   Claude Code: `~/.claude/projects/**/*.jsonl` (assistant lines carry `message.usage`)
//!   Codex:       `~/.codex/sessions/**/rollout-*.jsonl` (`token_count` events carry running totals)
//! We read them incrementally (only the bytes appended since the last scan), add up
//! tokens per day and model, and price them with LiteLLM's public price list
//! (fetched once a day, cached on disk) or the built-in table below.
//!
//! The result is what the same usage would cost at API list prices. Subscribers
//! pay a flat fee; the numbers show how much value they got out of it.

use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use chrono::{DateTime, Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How many days the summary covers.
pub const DAYS: usize = 30;
const PRICES_URL: &str = "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";
const PRICES_MAX_AGE: Duration = Duration::from_secs(24 * 3600);

// ------------------------------------------------------------------ prices --

/// USD per token.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write_5m: f64,
    pub cache_write_1h: f64,
}

impl Price {
    /// From $ per million tokens; cache writes default to 1.25x / 2x input.
    const fn mtok(input: f64, output: f64, cache_read: f64) -> Price {
        Price {
            input: input / 1e6,
            output: output / 1e6,
            cache_read: cache_read / 1e6,
            cache_write_5m: input * 1.25 / 1e6,
            cache_write_1h: input * 2.0 / 1e6,
        }
    }
}

/// Fallback when LiteLLM's list is unreachable. Longest matching prefix wins.
const BUILTIN: &[(&str, Price)] = &[
    ("claude-fable-5-2", Price::mtok(8.0, 40.0, 0.20)),
    ("claude-mythos-5-2", Price::mtok(8.0, 40.0, 0.20)),
    ("claude-fable-5-1", Price::mtok(10.0, 50.0, 0.25)),
    ("claude-mythos-5-1", Price::mtok(10.0, 50.0, 0.25)),
    ("claude-fable", Price::mtok(10.0, 50.0, 1.0)),
    ("claude-mythos", Price::mtok(10.0, 50.0, 1.0)),
    ("claude-opus-5-5", Price::mtok(4.0, 20.0, 0.20)),
    ("claude-opus-5", Price::mtok(5.0, 25.0, 0.50)),
    ("claude-opus-4-8", Price::mtok(5.0, 25.0, 0.50)),
    ("claude-opus-4-7", Price::mtok(5.0, 25.0, 0.50)),
    ("claude-opus-4-6", Price::mtok(5.0, 25.0, 0.50)),
    ("claude-opus-4-5", Price::mtok(5.0, 25.0, 0.50)),
    ("claude-opus-4", Price::mtok(15.0, 75.0, 1.50)),
    ("claude-sonnet-5-5", Price::mtok(2.0, 10.0, 0.10)),
    ("claude-sonnet-5", Price::mtok(2.0, 10.0, 0.20)),
    ("claude-sonnet-4", Price::mtok(3.0, 15.0, 0.30)),
    ("claude-3-7-sonnet", Price::mtok(3.0, 15.0, 0.30)),
    ("claude-haiku-5-5", Price::mtok(0.10, 0.50, 0.01)),
    ("claude-haiku-4-5", Price::mtok(1.0, 5.0, 0.10)),
    ("claude-3-5-haiku", Price::mtok(0.80, 4.0, 0.08)),
    ("gpt-5.6", Price::mtok(5.0, 30.0, 0.50)),
    ("gpt-5.5", Price::mtok(5.0, 30.0, 0.50)),
    ("gpt-5.4-mini", Price::mtok(0.75, 4.5, 0.075)),
    ("gpt-5.4", Price::mtok(2.5, 15.0, 0.25)),
    ("gpt-5.3", Price::mtok(1.75, 14.0, 0.175)),
    ("gpt-5.2", Price::mtok(1.75, 14.0, 0.175)),
    ("gpt-5.1-codex-mini", Price::mtok(0.25, 2.0, 0.025)),
    ("gpt-5-mini", Price::mtok(0.25, 2.0, 0.025)),
    ("gpt-5-nano", Price::mtok(0.05, 0.40, 0.005)),
    ("gpt-5", Price::mtok(1.25, 10.0, 0.125)),
    ("codex-mini", Price::mtok(1.5, 6.0, 0.375)),
    ("o4-mini", Price::mtok(1.1, 4.4, 0.275)),
    ("o3", Price::mtok(2.0, 8.0, 0.50)),
    ("gpt-4.1", Price::mtok(2.0, 8.0, 0.50)),
];

/// Last resort for models newer than both lists: price like the family's flagship.
fn family_price(model: &str) -> Option<Price> {
    let m = model;
    let p = if m.contains("fable") || m.contains("mythos") {
        Price::mtok(10.0, 50.0, 1.0)
    } else if m.contains("opus") {
        Price::mtok(5.0, 25.0, 0.5)
    } else if m.contains("sonnet") {
        Price::mtok(3.0, 15.0, 0.3)
    } else if m.contains("haiku") {
        Price::mtok(1.0, 5.0, 0.1)
    } else if m.starts_with("gpt-") || m.contains("codex") {
        Price::mtok(1.25, 10.0, 0.125)
    } else {
        return None;
    };
    Some(p)
}

/// `claude-sonnet-4-20250514` -> `claude-sonnet-4`, `openai/gpt-5-2025-08-07` -> `gpt-5`.
fn normalize(model: &str) -> String {
    let mut m = model.trim().to_lowercase();
    for prefix in ["anthropic/", "openai/", "anthropic.", "us.anthropic.", "global.anthropic."] {
        if let Some(rest) = m.strip_prefix(prefix) {
            m = rest.to_string();
        }
    }
    if let Some(i) = m.find('[') {
        m.truncate(i);
    }
    if let Some(i) = m.find('@') {
        m.truncate(i);
    }
    // Trailing dates: -20250514 or -2025-08-07
    let bytes = m.as_bytes();
    let len = bytes.len();
    if len > 9 && bytes[len - 9] == b'-' && bytes[len - 8..].iter().all(u8::is_ascii_digit) {
        m.truncate(len - 9);
    } else if len > 11
        && bytes[len - 11] == b'-'
        && bytes[len - 10..len - 6].iter().all(u8::is_ascii_digit)
        && bytes[len - 6] == b'-'
        && bytes[len - 3] == b'-'
    {
        m.truncate(len - 11);
    }
    m
}

/// Whether two log model names refer to the same model.
pub fn same_model(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PriceCache {
    fetched_at: i64,
    prices: HashMap<String, Price>,
}

#[derive(Default)]
pub struct Pricing {
    remote: HashMap<String, Price>,
    fetched_at: i64,
    loaded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PriceSource {
    List,
    Family,
}

impl Pricing {
    fn cache_file() -> PathBuf {
        crate::paths::data_dir().join("prices.json")
    }

    fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Ok(bytes) = std::fs::read(Self::cache_file())
            && let Ok(cache) = serde_json::from_slice::<PriceCache>(&bytes)
        {
            self.remote = cache.prices;
            self.fetched_at = cache.fetched_at;
        }
    }

    /// Refreshes LiteLLM's list when the cached copy is older than a day.
    pub fn refresh(&mut self, http: &ureq::Agent) {
        self.ensure_loaded();
        let now = crate::providers::now_unix();
        if now - self.fetched_at < PRICES_MAX_AGE.as_secs() as i64 {
            return;
        }
        // Even when it fails: try again in a day, not on every scan.
        self.fetched_at = now;
        match fetch_prices(http) {
            Ok(prices) if !prices.is_empty() => {
                log::info!("loaded {} model prices", prices.len());
                self.remote = prices;
                let cache = PriceCache { fetched_at: now, prices: self.remote.clone() };
                if let Ok(bytes) = serde_json::to_vec(&cache) {
                    let _ = crate::paths::write_atomic(&Self::cache_file(), &bytes);
                }
            }
            Ok(_) => {}
            Err(e) => log::warn!("price list: {e:#}"),
        }
    }

    pub fn lookup(&self, model: &str) -> Option<(Price, PriceSource)> {
        let norm = normalize(model);
        for key in [model.to_lowercase(), norm.clone()] {
            if let Some(p) = self.remote.get(&key) {
                return Some((*p, PriceSource::List));
            }
        }
        if let Some((_, p)) =
            BUILTIN.iter().filter(|(k, _)| norm.starts_with(k)).max_by_key(|(k, _)| k.len())
        {
            return Some((*p, PriceSource::List));
        }
        family_price(&norm).map(|p| (p, PriceSource::Family))
    }
}

fn fetch_prices(http: &ureq::Agent) -> anyhow::Result<HashMap<String, Price>> {
    let mut resp = http.get(PRICES_URL).call()?;
    anyhow::ensure!(resp.status().is_success(), "HTTP {}", resp.status());
    let all: HashMap<String, Value> = resp.body_mut().with_config().limit(32 * 1024 * 1024).read_json()?;
    let mut out = HashMap::new();
    for (key, v) in all {
        let provider = v.get("litellm_provider").and_then(Value::as_str).unwrap_or("");
        if provider != "anthropic" && provider != "openai" {
            continue;
        }
        let f = |name: &str| v.get(name).and_then(Value::as_f64);
        let (Some(input), Some(output)) = (f("input_cost_per_token"), f("output_cost_per_token")) else {
            continue;
        };
        let write_5m = f("cache_creation_input_token_cost").unwrap_or(input * 1.25);
        out.insert(
            key.to_lowercase(),
            Price {
                input,
                output,
                cache_read: f("cache_read_input_token_cost").unwrap_or(input * 0.1),
                cache_write_5m: write_5m,
                cache_write_1h: f("cache_creation_input_token_cost_above_1hr").unwrap_or(input * 2.0),
            },
        );
    }
    Ok(out)
}

// ------------------------------------------------------------------ tokens --

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Tokens {
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write_5m: u64,
    cache_write_1h: u64,
}

impl Tokens {
    fn add(&mut self, o: &Tokens) {
        self.input += o.input;
        self.output += o.output;
        self.cache_read += o.cache_read;
        self.cache_write_5m += o.cache_write_5m;
        self.cache_write_1h += o.cache_write_1h;
    }

    fn total(&self) -> u64 {
        self.input + self.output + self.cache_read + self.cache_write_5m + self.cache_write_1h
    }

    fn is_empty(&self) -> bool {
        self.total() == 0
    }

    fn cost(&self, p: &Price) -> f64 {
        self.input as f64 * p.input
            + self.output as f64 * p.output
            + self.cache_read as f64 * p.cache_read
            + self.cache_write_5m as f64 * p.cache_write_5m
            + self.cache_write_1h as f64 * p.cache_write_1h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Tool {
    Claude,
    Codex,
}

#[derive(Default)]
struct FileState {
    offset: u64,
    /// Codex: model of the current turn and the last running total.
    model: String,
    total: Option<[u64; 4]>,
}

/// Keeps per-file read positions so later scans only parse new lines.
#[derive(Default)]
pub struct Tracker {
    files: HashMap<PathBuf, FileState>,
    /// (tool, local day, model) -> tokens. Fast-mode requests get " fast" appended to the model.
    days: HashMap<(Tool, NaiveDate, String), Tokens>,
    /// Claude Code logs the same API response several times (once per content block,
    /// again when a session is resumed); message id + request id identify it.
    seen: HashSet<u64>,
    pub pricing: Pricing,
}

// ----------------------------------------------------------------- summary --

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CostSummary {
    pub generated_at: i64,
    /// Local days, oldest first, `DAYS` entries, "YYYY-MM-DD".
    pub days: Vec<String>,
    pub providers: Vec<ProviderCost>,
    /// Models priced by a family guess because no list knew them.
    pub estimated_models: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderCost {
    pub id: String,
    pub name: String,
    pub color: u32,
    /// USD per day, aligned with `CostSummary::days`.
    pub daily: Vec<f64>,
    pub daily_tokens: Vec<u64>,
    /// Over all `DAYS`, most expensive first.
    pub models: Vec<ModelCost>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelCost {
    pub model: String,
    pub cost: f64,
    pub tokens: u64,
}

impl ProviderCost {
    /// Sum of the last `n` days (today included).
    pub fn last(&self, n: usize) -> f64 {
        self.daily.iter().rev().take(n).sum()
    }
}

impl CostSummary {
    pub fn last(&self, n: usize) -> f64 {
        self.providers.iter().map(|p| p.last(n)).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.providers.iter().all(|p| p.daily_tokens.iter().all(|t| *t == 0))
    }
}

/// Which tools to report, with their display name and colour.
pub struct Wanted {
    pub id: &'static str,
    pub name: &'static str,
    pub color: u32,
}

// ---------------------------------------------------------------- scanning --

fn claude_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(dirs) = std::env::var("CLAUDE_CONFIG_DIR") {
        for d in dirs.split([',', if cfg!(windows) { ';' } else { ':' }]).filter(|d| !d.trim().is_empty()) {
            roots.push(PathBuf::from(d.trim()).join("projects"));
        }
    }
    let home = crate::paths::home();
    roots.push(home.join(".claude").join("projects"));
    roots.push(home.join(".config").join("claude").join("projects"));
    roots.dedup();
    roots
}

fn codex_roots() -> Vec<PathBuf> {
    let base = std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".codex"));
    vec![base.join("sessions"), base.join("archived_sessions")]
}

fn collect_jsonl(dir: &Path, newer_than: SystemTime, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let path = entry.path();
        if ft.is_dir() {
            collect_jsonl(&path, newer_than, out, depth + 1);
        } else if ft.is_file()
            && path.extension().is_some_and(|e| e == "jsonl")
            && entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= newer_than)
        {
            out.push(path);
        }
    }
}

fn local_day(ts: &str) -> Option<NaiveDate> {
    DateTime::parse_from_rfc3339(ts).ok().map(|t| t.with_timezone(&Local).date_naive())
}

fn u(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

impl Tracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads everything new in the logs. Cheap after the first call.
    pub fn scan(&mut self) {
        let today = Local::now().date_naive();
        let first_day = today.checked_sub_days(Days::new(DAYS as u64 - 1)).unwrap_or(today);
        // A file untouched for longer than the window holds nothing we show.
        let newer_than = SystemTime::now() - Duration::from_secs((DAYS as u64 + 2) * 86400);

        let mut files: Vec<(Tool, PathBuf)> = Vec::new();
        for (tool, roots) in [(Tool::Claude, claude_roots()), (Tool::Codex, codex_roots())] {
            let mut found = Vec::new();
            for root in roots {
                collect_jsonl(&root, newer_than, &mut found, 0);
            }
            found.sort();
            found.dedup();
            files.extend(found.into_iter().map(|p| (tool, p)));
        }

        // A file that shrank was rewritten; start over so nothing counts twice.
        let shrank = files.iter().any(|(_, p)| {
            let len = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            self.files.get(p).is_some_and(|s| len < s.offset)
        });
        if shrank {
            log::info!("a session log was rewritten; recounting costs");
            self.files.clear();
            self.days.clear();
            self.seen.clear();
        }

        for (tool, path) in files {
            if let Err(e) = self.read_file(tool, &path, first_day) {
                log::debug!("cost scan {}: {e}", path.display());
            }
        }
        self.days.retain(|(_, day, _), _| *day >= first_day);
    }

    fn read_file(&mut self, tool: Tool, path: &Path, first_day: NaiveDate) -> std::io::Result<()> {
        let len = std::fs::metadata(path)?.len();
        let mut state = self.files.remove(path).unwrap_or_default();
        if len == state.offset {
            self.files.insert(path.to_path_buf(), state);
            return Ok(());
        }
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(state.offset))?;
        let mut reader = BufReader::with_capacity(256 * 1024, file);
        let mut line = Vec::with_capacity(4096);
        loop {
            line.clear();
            let n = reader.read_until(b'\n', &mut line)?;
            // Stop at a half-written last line; it is read again next time.
            if n == 0 || line.last() != Some(&b'\n') {
                break;
            }
            state.offset += n as u64;
            match tool {
                Tool::Claude => self.claude_line(&line, first_day),
                Tool::Codex => self.codex_line(&line, &mut state, first_day),
            }
        }
        self.files.insert(path.to_path_buf(), state);
        Ok(())
    }

    fn claude_line(&mut self, line: &[u8], first_day: NaiveDate) {
        if !contains(line, b"\"usage\"") || !contains(line, b"\"assistant\"") {
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else { return };
        if v.get("type").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(msg) = v.get("message") else { return };
        let Some(usage) = msg.get("usage") else { return };
        let model = msg.get("model").and_then(Value::as_str).unwrap_or("");
        if model.is_empty() || model.starts_with('<') {
            return; // "<synthetic>" placeholders cost nothing
        }
        let Some(day) = v.get("timestamp").and_then(Value::as_str).and_then(local_day) else { return };
        let msg_id = msg.get("id").and_then(Value::as_str).unwrap_or("");
        let req_id = v.get("requestId").and_then(Value::as_str).unwrap_or("");
        if !msg_id.is_empty() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (msg_id, req_id).hash(&mut h);
            if !self.seen.insert(h.finish()) {
                return;
            }
        }
        if day < first_day {
            return;
        }
        let creation = u(usage, "cache_creation_input_tokens");
        let (w5, w1) = match usage.get("cache_creation") {
            Some(c) if c.is_object() => {
                let (a, b) = (u(c, "ephemeral_5m_input_tokens"), u(c, "ephemeral_1h_input_tokens"));
                if a + b == 0 { (creation, 0) } else { (a, b) }
            }
            _ => (creation, 0),
        };
        let tokens = Tokens {
            input: u(usage, "input_tokens"),
            output: u(usage, "output_tokens"),
            cache_read: u(usage, "cache_read_input_tokens"),
            cache_write_5m: w5,
            cache_write_1h: w1,
        };
        if tokens.is_empty() {
            return;
        }
        let fast = usage.get("speed").and_then(Value::as_str) == Some("fast");
        let key = if fast { format!("{model} fast") } else { model.to_string() };
        self.days.entry((Tool::Claude, day, key)).or_default().add(&tokens);
    }

    fn codex_line(&mut self, line: &[u8], state: &mut FileState, first_day: NaiveDate) {
        let is_tokens = contains(line, b"\"token_count\"");
        if !is_tokens && !contains(line, b"\"turn_context\"") {
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else { return };
        let Some(payload) = v.get("payload") else { return };
        if v.get("type").and_then(Value::as_str) == Some("turn_context") {
            if let Some(m) = payload.get("model").and_then(Value::as_str) {
                state.model = m.to_string();
            }
            return;
        }
        if payload.get("type").and_then(Value::as_str) != Some("token_count") {
            return;
        }
        let Some(info) = payload.get("info").filter(|i| i.is_object()) else { return };
        let read = |o: Option<&Value>| {
            o.map(|o| {
                [u(o, "input_tokens"), u(o, "cached_input_tokens"), u(o, "output_tokens"), u(o, "cache_write_input_tokens")]
            })
        };
        let total = read(info.get("total_token_usage"));
        let last = read(info.get("last_token_usage"));
        // Running totals are robust against repeated events (rate-limit updates
        // repeat the same numbers); fall back to the per-turn numbers after a reset.
        let delta = match (total, state.total) {
            (Some(t), Some(prev)) if t.iter().zip(prev.iter()).all(|(a, b)| a >= b) => {
                [t[0] - prev[0], t[1] - prev[1], t[2] - prev[2], t[3] - prev[3]]
            }
            (Some(t), None) => t,
            _ => last.unwrap_or_default(),
        };
        if total.is_some() {
            state.total = total;
        }
        if delta.iter().all(|x| *x == 0) {
            return;
        }
        let Some(day) = v.get("timestamp").and_then(Value::as_str).and_then(local_day) else { return };
        if day < first_day {
            return;
        }
        let [input, cached, output, written] = delta;
        let tokens = Tokens {
            // OpenAI counts cached and freshly cached tokens inside input_tokens.
            input: input.saturating_sub(cached).saturating_sub(written),
            output,
            cache_read: cached,
            cache_write_5m: written,
            cache_write_1h: 0,
        };
        let model = if state.model.is_empty() { "gpt-5".to_string() } else { state.model.clone() };
        self.days.entry((Tool::Codex, day, model)).or_default().add(&tokens);
    }

    pub fn summary(&self, wanted: &[Wanted]) -> CostSummary {
        let today = Local::now().date_naive();
        let days: Vec<NaiveDate> =
            (0..DAYS).rev().filter_map(|back| today.checked_sub_days(Days::new(back as u64))).collect();
        let index: HashMap<NaiveDate, usize> = days.iter().enumerate().map(|(i, d)| (*d, i)).collect();
        let mut estimated = HashSet::new();
        let mut providers = Vec::new();
        for w in wanted {
            let tool = match w.id {
                "claude" => Tool::Claude,
                "codex" => Tool::Codex,
                _ => continue,
            };
            let mut p = ProviderCost {
                id: w.id.into(),
                name: w.name.into(),
                color: w.color,
                daily: vec![0.0; days.len()],
                daily_tokens: vec![0; days.len()],
                models: Vec::new(),
            };
            let mut models: HashMap<String, ModelCost> = HashMap::new();
            for ((t, day, model), tokens) in &self.days {
                if *t != tool {
                    continue;
                }
                let Some(&i) = index.get(day) else { continue };
                let (name, fast) = match model.strip_suffix(" fast") {
                    Some(m) => (m, true),
                    None => (model.as_str(), false),
                };
                let cost = match self.pricing.lookup(name) {
                    Some((price, source)) => {
                        if source == PriceSource::Family {
                            estimated.insert(name.to_string());
                        }
                        tokens.cost(&price) * if fast { 2.0 } else { 1.0 }
                    }
                    None => {
                        estimated.insert(name.to_string());
                        0.0
                    }
                };
                p.daily[i] += cost;
                p.daily_tokens[i] += tokens.total();
                let entry = models.entry(normalize(name)).or_insert_with(|| ModelCost {
                    model: normalize(name),
                    ..Default::default()
                });
                entry.cost += cost;
                entry.tokens += tokens.total();
            }
            p.models = models.into_values().collect();
            p.models.sort_by(|a, b| b.cost.total_cmp(&a.cost));
            providers.push(p);
        }
        let mut estimated_models: Vec<String> = estimated.into_iter().collect();
        estimated_models.sort();
        CostSummary {
            generated_at: crate::providers::now_unix(),
            days: days.iter().map(|d| d.format("%Y-%m-%d").to_string()).collect(),
            providers,
            estimated_models,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_model_names() {
        assert_eq!(normalize("claude-sonnet-4-20250514"), "claude-sonnet-4");
        assert_eq!(normalize("openai/gpt-5-2025-08-07"), "gpt-5");
        assert_eq!(normalize("claude-opus-5-5[1m]"), "claude-opus-5-5");
        assert_eq!(normalize("gpt-5.6-sol"), "gpt-5.6-sol");
    }

    #[test]
    fn builtin_prefers_longest_prefix() {
        let p = Pricing { loaded: true, ..Default::default() };
        let (opus55, _) = p.lookup("claude-opus-5-5").unwrap();
        assert!((opus55.input * 1e6 - 4.0).abs() < 1e-9);
        let (opus4, _) = p.lookup("claude-opus-4-20250514").unwrap();
        assert!((opus4.input * 1e6 - 15.0).abs() < 1e-9);
        let (_, src) = p.lookup("claude-sonnet-9").unwrap();
        assert_eq!(src, PriceSource::Family);
        assert!(p.lookup("llama-3").is_none());
    }

    #[test]
    fn counts_claude_lines_once() {
        let mut t = Tracker::new();
        let day = Local::now().date_naive();
        let ts = Local::now().to_rfc3339();
        let line = format!(
            r#"{{"type":"assistant","timestamp":"{ts}","requestId":"r1","message":{{"id":"m1","model":"claude-opus-5-5","usage":{{"input_tokens":1000000,"output_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}}}}"#
        );
        let first = day.checked_sub_days(Days::new(5)).unwrap();
        t.claude_line(line.as_bytes(), first);
        t.claude_line(line.as_bytes(), first);
        t.pricing.loaded = true;
        let s = t.summary(&[Wanted { id: "claude", name: "Claude", color: 0 }]);
        assert!((s.last(1) - 4.0).abs() < 1e-6, "{}", s.last(1));
    }

    #[test]
    fn codex_uses_running_totals() {
        let mut t = Tracker::new();
        t.pricing.loaded = true;
        let ts = Local::now().to_rfc3339();
        let first = Local::now().date_naive().checked_sub_days(Days::new(5)).unwrap();
        let mut st = FileState::default();
        let ctx = format!(r#"{{"timestamp":"{ts}","type":"turn_context","payload":{{"model":"gpt-5"}}}}"#);
        let ev = |inp: u64, out: u64| {
            format!(
                r#"{{"timestamp":"{ts}","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{inp},"cached_input_tokens":0,"output_tokens":{out}}},"last_token_usage":{{"input_tokens":0,"cached_input_tokens":0,"output_tokens":0}}}}}}}}"#
            )
        };
        t.codex_line(ctx.as_bytes(), &mut st, first);
        t.codex_line(ev(1_000_000, 0).as_bytes(), &mut st, first);
        t.codex_line(ev(1_000_000, 0).as_bytes(), &mut st, first); // repeated event
        t.codex_line(ev(2_000_000, 100_000).as_bytes(), &mut st, first);
        let s = t.summary(&[Wanted { id: "codex", name: "Codex", color: 0 }]);
        // 2M input * 1.25 + 0.1M output * 10 = 2.5 + 1.0
        assert!((s.last(1) - 3.5).abs() < 1e-6, "{}", s.last(1));
    }
}
