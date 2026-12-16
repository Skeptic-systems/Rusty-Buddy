//! The tray app's brain: polls providers, decides whether the display should be
//! on, feeds the device link, watches config/IPC, checks for updates and
//! publishes status for the tray menu and the settings window.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant, SystemTime},
};

use chrono::Timelike;
use serde_json::{Value, json};

use crate::{
    config::{Config, Language, Petrol},
    costs::{self, CostSummary},
    device::{self, DeviceSettings},
    fuel::{self, FuelError, Station},
    i18n::tr,
    map,
    ipc::Request,
    platform::PowerEvent,
    providers::{self, FetchError, Provider, Usage},
    status::{DeviceStatus, FlashStatus, FuelStatus, ProviderStatus, Status, UpdateStatus},
    timesheet::{self, Sheet},
    update,
};

const UPDATE_EVERY: Duration = Duration::from_secs(6 * 3600);
const FIRST_UPDATE_CHECK: Duration = Duration::from_secs(20);
const REDETECT_EVERY: Duration = Duration::from_secs(300);
const MIN_MANUAL_GAP: Duration = Duration::from_secs(20);
const COST_SCAN_EVERY: Duration = Duration::from_secs(5 * 60);
const FIRST_COST_SCAN: Duration = Duration::from_secs(4);
/// Days of cost history sent to the display.
const DEVICE_COST_DAYS: usize = 14;
/// Fuel prices: one reading every five minutes, like Tankerkönig asks of home displays.
const FUEL_EVERY: Duration = Duration::from_secs(5 * 60);
/// After "too many requests", wait longer.
const FUEL_BUSY_RETRY: Duration = Duration::from_secs(15 * 60);

pub enum Msg {
    Power(PowerEvent, Option<Sender<()>>),
    Device(device::Event),
    Request(Request),
    Fetched { index: usize, result: Result<Usage, FetchError> },
    UpdateChecked(Result<Option<update::Release>, String>),
    UpdateInstalled(Result<(), String>),
    FlashProgress(f32, String),
    FlashDone(Result<(), String>),
    Costs(CostSummary),
    Fuel { source: String, result: Result<Vec<Station>, FuelError> },
    /// A station map is ready (or failed); `key` names it in the cache.
    Map { key: String, id: String, result: Result<Value, String> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraySummary {
    pub lang: Language,
    pub tooltip: String,
    pub provider_lines: Vec<String>,
    pub device_line: String,
    pub update: Option<String>,
    pub display_on: bool,
    /// "Costs · $231 (30 days)", opens the cost page.
    pub cost_line: Option<String>,
    /// "⏱ Acme · since 09:12" while a timer runs.
    pub time_line: Option<String>,
}

pub enum UiEvent {
    Summary(TraySummary),
    OpenSettings,
    Exit,
}

struct Slot {
    provider: Arc<Mutex<Box<dyn Provider>>>,
    id: &'static str,
    name: &'static str,
    color: u32,
    detected: bool,
    usage: Option<Usage>,
    ok: bool,
    error: Option<FetchError>,
    updated_at: Option<i64>,
    in_flight: bool,
    next_poll: Instant,
    last_poll: Option<Instant>,
    failures: u32,
}

pub fn spawn(ui: impl Fn(UiEvent) + Send + 'static) -> Sender<Msg> {
    let (tx, rx) = mpsc::channel();
    let engine_tx = tx.clone();
    std::thread::Builder::new()
        .name("engine".into())
        .spawn(move || Engine::new(engine_tx, rx, Box::new(ui)).run())
        .expect("spawn engine");
    tx
}

struct Engine {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ui: Box<dyn Fn(UiEvent) + Send>,
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    http: ureq::Agent,
    device: Sender<device::Cmd>,
    slots: Vec<Slot>,
    dev: DeviceStatus,
    connected_fw: Option<String>,
    // power inputs
    suspended: bool,
    shutting_down: bool,
    monitor_off: bool,
    manual_off: bool,
    display_on: Option<bool>,
    // updates
    update: UpdateStatus,
    release: Option<update::Release>,
    notified_version: Option<String>,
    next_update_check: Instant,
    update_requested: bool,
    // flashing
    flash: FlashStatus,
    auto_flash_tried: Option<String>,
    notified_unflashed: bool,
    last_status: Option<Status>,
    last_summary: Option<TraySummary>,
    last_detect: Instant,
    // costs
    costs: Arc<Mutex<costs::Tracker>>,
    cost_summary: Option<CostSummary>,
    cost_scanning: bool,
    next_cost_scan: Instant,
    // fuel prices
    fuel_stations: Vec<Station>,
    fuel_error: Option<FuelError>,
    fuel_updated: Option<i64>,
    fuel_in_flight: bool,
    fuel_next: Instant,
    /// Place, radius and key the current readings belong to.
    fuel_source: String,
    fuel_history: fuel::History,
    map_tiles: Arc<Mutex<Option<map::Tiles>>>,
    map_cache: HashMap<String, Value>,
    /// Live bridge: on until this moment unless the settings window asks again.
    mirror_until: Option<Instant>,
    // time tracking
    sheet: Sheet,
    sheet_mtime: Option<SystemTime>,
    /// Local day the display's "today" totals belong to.
    sheet_day: i64,
    // setup
    paired: bool,
    opened_for_setup: bool,
    opened_for_permission: bool,
}

fn paired_marker() -> std::path::PathBuf {
    crate::paths::data_dir().join("display-paired")
}

/// Text for the display. Firmware from 0.1.5 on has Latin-1 glyphs (ä, ö, ü, ß, é ...);
/// older firmware only ASCII, so umlauts are spelled out there.
fn display_text(s: &str, latin1: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            c if latin1 && ('\u{A0}'..='\u{FF}').contains(&c) => out.push(c),
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'Ä' => out.push_str("Ae"),
            'Ö' => out.push_str("Oe"),
            'Ü' => out.push_str("Ue"),
            'ß' => out.push_str("ss"),
            '·' | '–' | '—' => out.push('-'),
            '…' => out.push_str("..."),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => {}
        }
    }
    out
}

/// What a fuel reading depends on; a change means the old prices are for another place.
fn fuel_source(cfg: &Config) -> String {
    let f = &cfg.fuel;
    if !f.has_place() {
        return String::new();
    }
    format!("{:.5}/{:.5}/{:.1}/{}", f.lat, f.lng, f.radius_km, f.api_key.trim())
}

fn notify(summary: &str, body: &str) {
    let (summary, body) = (summary.to_string(), body.to_string());
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new().appname("Rusty Buddy").summary(&summary).body(&body).show();
    });
}

impl Engine {
    fn new(tx: Sender<Msg>, rx: Receiver<Msg>, ui: Box<dyn Fn(UiEvent) + Send>) -> Self {
        let cfg = Config::load();
        let dev_tx = tx.clone();
        let device = device::spawn(move |e| {
            let _ = dev_tx.send(Msg::Device(e));
        });
        let now = Instant::now();
        let slots = providers::all()
            .into_iter()
            .map(|p| Slot {
                id: p.id(),
                name: p.name(),
                color: p.color(),
                detected: p.detect(),
                provider: Arc::new(Mutex::new(p)),
                usage: None,
                ok: true,
                error: None,
                updated_at: None,
                in_flight: false,
                next_poll: now,
                last_poll: None,
                failures: 0,
            })
            .collect();
        let mut engine = Self {
            tx,
            rx,
            ui,
            cfg_mtime: Config::modified_time(),
            cfg,
            http: providers::http_agent(),
            device,
            slots,
            dev: DeviceStatus::default(),
            connected_fw: None,
            suspended: false,
            shutting_down: false,
            monitor_off: false,
            manual_off: false,
            display_on: None,
            update: UpdateStatus::default(),
            release: None,
            notified_version: None,
            next_update_check: now + FIRST_UPDATE_CHECK,
            update_requested: false,
            flash: FlashStatus::default(),
            auto_flash_tried: None,
            notified_unflashed: false,
            last_status: None,
            last_summary: None,
            last_detect: now,
            costs: Arc::new(Mutex::new(costs::Tracker::new())),
            cost_summary: None,
            cost_scanning: false,
            next_cost_scan: now + FIRST_COST_SCAN,
            fuel_stations: Vec::new(),
            fuel_error: None,
            fuel_updated: None,
            fuel_in_flight: false,
            fuel_next: now,
            fuel_source: String::new(),
            fuel_history: fuel::History::load(),
            map_tiles: Arc::new(Mutex::new(None)),
            map_cache: HashMap::new(),
            mirror_until: None,
            sheet: Sheet::load(),
            sheet_mtime: timesheet::modified(),
            sheet_day: timesheet::day_start(timesheet::now()),
            paired: paired_marker().exists(),
            opened_for_setup: false,
            opened_for_permission: false,
        };
        // Write the defaults once so the file is discoverable and editable.
        if engine.cfg_mtime.is_none() {
            let _ = engine.cfg.save();
            engine.cfg_mtime = Config::modified_time();
        }
        engine.apply_config(true);
        engine
    }

    fn lang(&self) -> Language {
        self.cfg.effective_language()
    }

    fn run(mut self) {
        let mut last_ipc = Instant::now();
        let mut last_cfg = Instant::now();
        loop {
            match self.rx.recv_timeout(Duration::from_millis(250)) {
                Ok(msg) => self.handle(msg),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if last_ipc.elapsed() >= Duration::from_millis(400) {
                last_ipc = Instant::now();
                for req in crate::ipc::take() {
                    self.handle(Msg::Request(req));
                }
            }
            if last_cfg.elapsed() >= Duration::from_secs(1) {
                last_cfg = Instant::now();
                let mtime = Config::modified_time();
                if mtime != self.cfg_mtime {
                    self.cfg_mtime = mtime;
                    self.cfg = Config::load();
                    log::info!("config reloaded");
                    self.apply_config(false);
                }
                // Times changed in the settings window or through MCP, or a new day began.
                let sheet_mtime = timesheet::modified();
                let day = timesheet::day_start(timesheet::now());
                if sheet_mtime != self.sheet_mtime || day != self.sheet_day {
                    self.sheet_mtime = sheet_mtime;
                    self.sheet_day = day;
                    self.sheet = Sheet::load();
                    self.push_time();
                }
            }
            self.schedule_fetches();
            self.maybe_scan_costs();
            self.maybe_read_fuel();
            if self.mirror_until.is_some_and(|t| Instant::now() >= t) {
                log::info!("live bridge off");
                self.mirror_until = None;
                let _ = self.device.send(device::Cmd::Mirror(false));
            }
            self.maybe_check_update();
            self.update_power();
            self.publish();
        }
    }

    fn apply_config(&mut self, startup: bool) {
        if let Err(e) = crate::install::set_autostart(self.cfg.autostart) {
            log::warn!("autostart: {e:#}");
        }
        let d = &self.cfg.display;
        let _ = self.device.send(device::Cmd::Settings(DeviceSettings {
            brightness: d.brightness,
            rotation: d.rotation,
            idle_timeout_secs: d.idle_timeout_secs,
            lang: if self.lang() == Language::De { "de" } else { "en" },
            touch_debug: d.touch_debug,
            show_left: d.gauges == crate::config::Gauges::Left,
            theme: self.cfg.theme.id(),
        }));
        let _ = self.device.send(device::Cmd::PreferredPort(d.port.clone()));
        if !startup {
            // Enabled providers may have changed; refresh the display right away.
            self.push_state();
        }
        // Place, radius or key changed: read again now. Otherwise (petrol type,
        // language) the display only needs the same data again.
        if fuel_source(&self.cfg) != self.fuel_source {
            self.fuel_source = fuel_source(&self.cfg);
            self.fuel_stations.clear();
            self.fuel_error = None;
            self.fuel_updated = None;
            self.fuel_next = Instant::now();
        }
        self.push_fuel();
        self.push_time();
    }

    // ------------------------------------------------------------ messages --
    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Power(ev, ack) => self.on_power(ev, ack),
            Msg::Device(ev) => self.on_device(ev),
            Msg::Request(req) => self.on_request(req),
            Msg::Fetched { index, result } => self.on_fetched(index, result),
            Msg::UpdateChecked(result) => self.on_update_checked(result),
            Msg::UpdateInstalled(result) => {
                self.update.installing = false;
                match result {
                    Ok(()) => {
                        // The new version reconnects within seconds; leave the display as it is.
                        if update::restart().is_ok() {
                            self.shutting_down = true;
                            (self.ui)(UiEvent::Exit);
                        }
                    }
                    Err(e) => self.update.error = Some(e),
                }
            }
            Msg::FlashProgress(p, m) => {
                self.flash.progress = p;
                self.flash.message = m;
            }
            Msg::FlashDone(result) => {
                self.flash.active = false;
                match result {
                    Ok(()) => {
                        self.flash.finished_ok = true;
                        self.flash.message = "done".into();
                        self.dev.unflashed_ports.clear();
                    }
                    Err(e) => {
                        log::warn!("flashing failed: {e}");
                        self.flash.error = Some(e);
                    }
                }
                let _ = self.device.send(device::Cmd::Resume);
            }
            Msg::Costs(summary) => {
                self.cost_scanning = false;
                self.cost_summary = Some(summary);
                self.push_state();
            }
            Msg::Fuel { source, result } => self.on_fuel(source, result),
            Msg::Map { key, id, result } => self.on_map(key, id, result),
        }
    }

    fn on_power(&mut self, ev: PowerEvent, ack: Option<Sender<()>>) {
        log::info!("power event: {ev:?}");
        match ev {
            PowerEvent::Suspend => {
                self.suspended = true;
                self.shutdown_display(true);
            }
            PowerEvent::Shutdown => {
                self.shutting_down = true;
                self.shutdown_display(true);
            }
            PowerEvent::Resume => {
                self.suspended = false;
                self.monitor_off = false;
                // Data is stale after sleeping; read everything again.
                for s in &mut self.slots {
                    s.next_poll = Instant::now() + Duration::from_secs(5);
                    s.failures = 0;
                }
            }
            PowerEvent::MonitorOff => self.monitor_off = true,
            PowerEvent::MonitorOn => self.monitor_off = false,
        }
        self.update_power();
        if let Some(ack) = ack {
            let _ = ack.send(());
        }
    }

    /// Turns the display off and waits until the command is on the wire.
    fn shutdown_display(&mut self, wait: bool) {
        let (tx, rx) = mpsc::channel();
        let _ = self.device.send(device::Cmd::PowerSync(false, tx));
        self.display_on = Some(false);
        if wait {
            let _ = rx.recv_timeout(Duration::from_millis(1500));
        }
    }

    fn on_device(&mut self, ev: device::Event) {
        match ev {
            device::Event::Connected { port, hello } => {
                self.dev.connected = true;
                self.dev.port = Some(port.clone());
                self.dev.firmware = Some(hello.ver.clone());
                self.dev.board = Some(hello.board.clone());
                self.dev.last_error = None;
                self.dev.unflashed_ports.retain(|p| *p != port);
                let had_latin1 = self.display_latin1();
                self.connected_fw = Some(hello.ver.clone());
                if self.display_latin1() != had_latin1 {
                    self.push_state();
                    self.push_fuel();
                    self.push_time();
                }
                self.flash.finished_ok = false;
                if !self.paired {
                    self.paired = true;
                    let _ = std::fs::write(paired_marker(), b"1");
                }
                if self.cfg.updates.auto_firmware
                    && crate::flash::is_outdated(&hello.ver)
                    && self.auto_flash_tried.as_deref() != Some(hello.ver.as_str())
                {
                    log::info!("display firmware {} is outdated; updating", hello.ver);
                    self.auto_flash_tried = Some(hello.ver);
                    self.start_flash(port);
                }
            }
            device::Event::Disconnected { error } => {
                self.dev.connected = false;
                self.dev.last_error = error;
            }
            device::Event::RefreshRequested => self.refresh_all(),
            device::Event::MapRequested { id, w, h } => self.request_map(id, w, h),
            device::Event::TimeAction { start, customer } => self.time_action(start, &customer, "display"),
            device::Event::Unflashed(ports) => {
                if !ports.is_empty() && crate::flash::embedded_image().is_some() {
                    if !self.paired && !self.opened_for_setup {
                        // First setup: bring the window up so it is one click away.
                        self.opened_for_setup = true;
                        (self.ui)(UiEvent::OpenSettings);
                    } else if !self.notified_unflashed {
                        self.notified_unflashed = true;
                        let lang = self.lang();
                        notify(tr(lang, "New display found"), tr(lang, "Open the settings to install the Rusty Buddy firmware."));
                    }
                }
                self.dev.unflashed_ports = ports;
            }
            device::Event::PermissionDenied(d) => {
                if d && !self.opened_for_permission {
                    // Linux needs a one-time udev rule; the window explains it and has the button.
                    self.opened_for_permission = true;
                    (self.ui)(UiEvent::OpenSettings);
                }
                self.dev.permission_denied = d;
            }
        }
    }

    fn on_request(&mut self, req: Request) {
        if !matches!(req, Request::Mirror) {
            log::debug!("request: {req:?}");
        }
        match req {
            Request::Mirror => {
                if self.mirror_until.is_none() {
                    log::info!("live bridge on");
                    let _ = self.device.send(device::Cmd::Mirror(true));
                }
                self.mirror_until = Some(Instant::now() + Duration::from_secs(8));
            }
            Request::Tap { x, y } => {
                let _ = self.device.send(device::Cmd::Send(json!({"t": "tap", "x": x, "y": y})));
            }
            Request::TimeStop => self.time_action(false, "", "app"),
            Request::OpenSettings => (self.ui)(UiEvent::OpenSettings),
            Request::Refresh => self.refresh_all(),
            Request::FlashFirmware { port } => self.start_flash(port),
            Request::CheckUpdate => {
                self.update_requested = true;
                self.next_update_check = Instant::now();
            }
            Request::InstallUpdate => self.install_update(),
            Request::InstallUdevRule => {
                std::thread::spawn(|| {
                    if let Err(e) = crate::install::install_udev_rule() {
                        log::warn!("udev rule: {e:#}");
                    }
                });
            }
            Request::SetDisplay { on } => self.manual_off = !on,
            Request::Quit => {
                // Keeps update_power() from switching it back on before the process ends.
                self.shutting_down = true;
                self.shutdown_display(true);
                (self.ui)(UiEvent::Exit);
            }
        }
    }

    fn refresh_all(&mut self) {
        let now = Instant::now();
        // Rescan the logs too, unless that happened within the last minute.
        let scanned_recently = self.next_cost_scan > now + COST_SCAN_EVERY - Duration::from_secs(60);
        if !self.cost_scanning && !scanned_recently {
            self.next_cost_scan = now;
        }
        for s in &mut self.slots {
            if s.last_poll.is_none_or(|t| t.elapsed() >= MIN_MANUAL_GAP) {
                s.next_poll = now;
            }
        }
        self.push_state();
        self.push_fuel();
    }

    // ------------------------------------------------------------- polling --
    fn enabled(&self, id: &str) -> bool {
        match id {
            "claude" => self.cfg.providers.claude,
            "codex" => self.cfg.providers.codex,
            _ => true,
        }
    }

    fn schedule_fetches(&mut self) {
        if self.suspended || self.shutting_down {
            return;
        }
        if self.last_detect.elapsed() >= REDETECT_EVERY {
            self.last_detect = Instant::now();
            for s in &mut self.slots {
                if !s.detected {
                    s.detected = s.provider.lock().map(|p| p.detect()).unwrap_or(false);
                    if s.detected {
                        log::info!("{} detected", s.name);
                        s.next_poll = Instant::now();
                    }
                }
            }
        }
        let now = Instant::now();
        for index in 0..self.slots.len() {
            let enabled = self.enabled(self.slots[index].id);
            let s = &mut self.slots[index];
            if !s.detected || !enabled || s.in_flight || now < s.next_poll {
                continue;
            }
            s.in_flight = true;
            s.last_poll = Some(now);
            let provider = s.provider.clone();
            let http = self.http.clone();
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let result = match provider.lock() {
                    Ok(mut p) => p.fetch(&http),
                    Err(_) => Err(FetchError::Other(anyhow::anyhow!("provider poisoned"))),
                };
                let _ = tx.send(Msg::Fetched { index, result });
            });
        }
    }

    fn on_fetched(&mut self, index: usize, result: Result<Usage, FetchError>) {
        let interval = Duration::from_secs(self.cfg.poll_interval_secs);
        let Some(s) = self.slots.get_mut(index) else { return };
        s.in_flight = false;
        match result {
            Ok(usage) => {
                // Poll again shortly after the next window reset, or at the normal interval.
                let now = providers::now_unix();
                let next_reset = usage
                    .windows
                    .iter()
                    .filter_map(|w| w.resets_at)
                    .filter(|r| *r > now)
                    .min()
                    .map(|r| Duration::from_secs((r - now) as u64 + 20));
                s.next_poll = Instant::now() + next_reset.map_or(interval, |r| r.min(interval));
                s.usage = Some(usage);
                s.ok = true;
                s.error = None;
                s.updated_at = Some(now);
                s.failures = 0;
            }
            Err(e) => {
                s.failures = s.failures.saturating_add(1);
                let backoff = match &e {
                    // Respect the server's hint, but back off further with every 429 in a row:
                    // retrying on a short Retry-After keeps the limit alive. Sooner while we have
                    // nothing to show.
                    FetchError::RateLimited(hint) => {
                        let (base, cap) = if s.usage.is_none() {
                            (Duration::from_secs(60), Duration::from_secs(600))
                        } else {
                            (interval, Duration::from_secs(1800))
                        };
                        let grown = base * 2u32.saturating_pow((s.failures - 1).min(6));
                        let server = Duration::from_secs(hint.unwrap_or(0));
                        grown.min(cap).max(server).clamp(Duration::from_secs(30), Duration::from_secs(1800))
                    }
                    FetchError::Auth(_) | FetchError::NoLogin(_) => Duration::from_secs(300),
                    FetchError::Other(_) => {
                        (Duration::from_secs(30) * 2u32.saturating_pow(s.failures)).min(interval)
                    }
                };
                log::warn!("{}: {e} (retry in {}s)", s.name, backoff.as_secs());
                s.next_poll = Instant::now() + backoff;
                // A rate limit is transient; keep showing the last good numbers as fine.
                s.ok = matches!(e, FetchError::RateLimited(_)) && s.usage.is_some();
                s.error = Some(e);
            }
        }
        self.push_state();
    }

    fn display_latin1(&self) -> bool {
        self.connected_fw
            .as_deref()
            .and_then(|v| semver::Version::parse(v).ok())
            .is_some_and(|v| v >= semver::Version::new(0, 1, 5))
    }

    fn short_error(&self, e: &FetchError, have_usage: bool) -> &'static str {
        let lang = self.lang();
        match e {
            FetchError::Auth(_) => tr(lang, "Login expired"),
            FetchError::NoLogin(_) => tr(lang, "Not signed in"),
            // Keep showing the last numbers; with none yet, say why the card is empty.
            FetchError::RateLimited(_) if !have_usage => tr(lang, "Busy, retrying"),
            FetchError::RateLimited(_) => "",
            FetchError::Other(err) => {
                let text = format!("{err:#}").to_lowercase();
                if text.contains("dns") || text.contains("connect") || text.contains("timed out") || text.contains("io:") {
                    tr(lang, "Offline")
                } else {
                    tr(lang, "Error")
                }
            }
        }
    }

    /// The tools the display and the tray menu show: the detected, enabled ones,
    /// minus those installed but never signed in to (e.g. only Claude is used,
    /// Codex just sits on the PATH). If no tool has a login, all are shown, so the
    /// display says why it is empty.
    fn shown_slots(&self) -> Vec<&Slot> {
        let candidates: Vec<&Slot> = self.slots.iter().filter(|s| s.detected && self.enabled(s.id)).collect();
        let no_login = |s: &Slot| s.usage.is_none() && matches!(s.error, Some(FetchError::NoLogin(_)));
        if candidates.iter().all(|s| no_login(s)) {
            return candidates;
        }
        candidates.into_iter().filter(|s| !no_login(s)).collect()
    }

    fn device_state(&self) -> Value {
        let lang = self.lang();
        let latin1 = self.display_latin1();
        let now = providers::now_unix();
        let providers: Vec<Value> = self
            .shown_slots()
            .into_iter()
            .map(|s| {
                let windows: Vec<Value> = s
                    .usage
                    .as_ref()
                    .map(|u| {
                        u.windows
                            .iter()
                            .take(5)
                            .map(|w| {
                                // A window whose reset time passed is empty until the next reading.
                                let reset_passed = w.resets_at.is_some_and(|r| r <= now);
                                json!({
                                    "l": display_text(&providers::window_label(w, lang), latin1),
                                    "u": if reset_passed { Some(0) } else { w.used_percent.map(|u| u.round() as i64) },
                                    "r": if reset_passed { 0 } else { w.resets_at.unwrap_or(0) },
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let usage = s.usage.as_ref();
                json!({
                    "id": s.id,
                    "name": s.name,
                    "plan": display_text(usage.and_then(|u| u.plan.as_deref()).unwrap_or(""), latin1),
                    "account": display_text(usage.and_then(|u| u.account.as_deref()).unwrap_or(""), latin1),
                    "color": format!("{:06X}", s.color),
                    "ok": s.ok,
                    "err": display_text(s.error.as_ref().map(|e| self.short_error(e, s.usage.is_some())).unwrap_or(""), latin1),
                    "upd": s.updated_at.unwrap_or(0),
                    "win": windows,
                    "c30": self
                        .cost_summary
                        .as_ref()
                        .and_then(|c| c.providers.iter().find(|p| p.id == s.id))
                        .filter(|p| p.daily_tokens.iter().any(|t| *t > 0))
                        .map(|p| (p.last(costs::DAYS) * 100.0).round() as i64),
                })
            })
            .collect();
        let mut state = json!({"t": "state", "providers": providers});
        if let Some(cost) = self.device_costs() {
            state["cost"] = cost;
        }
        state
    }

    fn push_state(&mut self) {
        let _ = self.device.send(device::Cmd::State(self.device_state()));
    }

    // ---------------------------------------------------------------- costs --
    fn maybe_scan_costs(&mut self) {
        if self.cost_scanning || self.suspended || self.shutting_down || Instant::now() < self.next_cost_scan {
            return;
        }
        self.next_cost_scan = Instant::now() + COST_SCAN_EVERY;
        self.cost_scanning = true;
        let wanted: Vec<costs::Wanted> = self
            .slots
            .iter()
            .filter(|s| self.enabled(s.id))
            .map(|s| costs::Wanted { id: s.id, name: s.name, color: s.color })
            .collect();
        let tracker = self.costs.clone();
        let http = self.http.clone();
        let tx = self.tx.clone();
        std::thread::Builder::new()
            .name("costs".into())
            .spawn(move || {
                let started = Instant::now();
                let summary = match tracker.lock() {
                    Ok(mut t) => {
                        t.pricing.refresh(&http);
                        t.scan();
                        t.summary(&wanted)
                    }
                    Err(_) => CostSummary::default(),
                };
                log::debug!("cost scan took {:?}", started.elapsed());
                let _ = tx.send(Msg::Costs(summary));
            })
            .ok();
    }

    /// Compact cost block for the display: integer cents, last `DEVICE_COST_DAYS` days.
    fn device_costs(&self) -> Option<Value> {
        let latin1 = self.display_latin1();
        let c = self.cost_summary.as_ref()?;
        if c.is_empty() {
            return None;
        }
        let cents = |usd: f64| (usd * 100.0).round() as i64;
        let n = DEVICE_COST_DAYS.min(c.days.len());
        let series: Vec<Value> = c
            .providers
            .iter()
            .filter(|p| p.daily_tokens.iter().any(|t| *t > 0))
            .take(4)
            .map(|p| {
                let v: Vec<i64> = p.daily[p.daily.len() - n..].iter().map(|d| cents(*d)).collect();
                json!({"n": p.name, "c": format!("{:06X}", p.color), "v": v, "m": cents(p.last(costs::DAYS))})
            })
            .collect();
        let lang = self.lang();
        let label = |i: usize| -> String {
            let Some(day) = c.days.get(c.days.len() - n + i) else { return String::new() };
            let Ok(d) = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d") else { return String::new() };
            if lang == Language::De { d.format("%d.%m.").to_string() } else { d.format("%b %-d").to_string() }
        };
        Some(json!({
            "t": cents(c.last(1)),
            "w": cents(c.last(7)),
            "m": cents(c.last(costs::DAYS)),
            "x": [label(0), label(n / 2), display_text(tr(lang, "Today"), latin1)],
            "s": series,
        }))
    }

    // ----------------------------------------------------------------- fuel --
    fn maybe_read_fuel(&mut self) {
        let f = &self.cfg.fuel;
        if !f.has_place() || self.fuel_in_flight || self.suspended || self.shutting_down || Instant::now() < self.fuel_next {
            return;
        }
        self.fuel_in_flight = true;
        let (lat, lng, radius, key) = (f.lat, f.lng, f.radius_km, f.api_key.clone());
        let source = self.fuel_source.clone();
        let http = self.http.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = fuel::stations(&http, &key, lat, lng, radius);
            let _ = tx.send(Msg::Fuel { source, result });
        });
    }

    fn on_fuel(&mut self, source: String, result: Result<Vec<Station>, FuelError>) {
        self.fuel_in_flight = false;
        if source != self.fuel_source {
            // The settings changed while this was on its way; the new reading is due now.
            return;
        }
        // Not on round times, as Tankerkönig asks: 5 minutes plus a few random seconds.
        let jitter = Duration::from_secs(7 + (SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0) % 47) as u64);
        match result {
            Ok(stations) => {
                let now = providers::now_unix();
                self.fuel_history.record(&self.cfg.fuel.place, now, &stations);
                self.fuel_history.save();
                self.fuel_stations = stations;
                self.fuel_error = None;
                self.fuel_updated = Some(now);
                self.fuel_next = Instant::now() + FUEL_EVERY + jitter;
            }
            Err(e) => {
                if e != FuelError::NoKey {
                    log::warn!("fuel prices: {e}");
                }
                self.fuel_next = Instant::now() + if e == FuelError::Busy { FUEL_BUSY_RETRY } else { FUEL_EVERY } + jitter;
                self.fuel_error = Some(e);
            }
        }
        self.push_fuel();
    }

    /// The `fuel` message: up to ten stations with diesel and the chosen petrol
    /// price (tenths of a cent), and the cheapest price around over the last day.
    fn device_fuel(&self) -> Value {
        let lang = self.lang();
        let latin1 = self.display_latin1();
        let f = &self.cfg.fuel;
        let petrol: fn(&Station) -> Option<f64> = match f.petrol {
            Petrol::E5 => |s| s.e5,
            Petrol::E10 => |s| s.e10,
        };
        let err = match &self.fuel_error {
            _ if !f.has_place() => "",
            None if self.fuel_updated.is_some() && self.fuel_stations.is_empty() => tr(lang, "No station nearby"),
            None => "",
            Some(FuelError::Busy) => tr(lang, "Busy, retrying"),
            Some(FuelError::NoKey) => tr(lang, "No API key"),
            Some(FuelError::BadKey(_)) => tr(lang, "API key invalid"),
            Some(FuelError::Other(_)) => tr(lang, "Offline"),
        };
        let stations: Vec<Value> = fuel::pick(&self.fuel_stations, petrol)
            .iter()
            .map(|s| {
                json!({
                    "n": display_text(&s.short, latin1),
                    "a": display_text(&s.street, latin1),
                    "d": (s.dist_km * 10.0).round() as i64,
                    "o": s.open,
                    "id": s.id,
                    "di": fuel::milli(s.diesel),
                    "b": fuel::milli(petrol(s)),
                })
            })
            .collect();
        let now = providers::now_unix();
        let place = f.place.split(',').next().unwrap_or("").trim();
        json!({
            "t": "fuel",
            "set": f.has_place(),
            "err": display_text(err, latin1),
            "place": display_text(place, latin1),
            "pet": if f.petrol == Petrol::E10 { "E10" } else { "E5" },
            "r": f.radius_km.round() as i64,
            "upd": self.fuel_updated.unwrap_or(0),
            "s": stations,
            "h": {
                "di": self.fuel_history.slots(now, |p| p.diesel),
                "b": match f.petrol {
                    Petrol::E5 => self.fuel_history.slots(now, |p| p.e5),
                    Petrol::E10 => self.fuel_history.slots(now, |p| p.e10),
                },
            },
        })
    }

    fn push_fuel(&mut self) {
        let _ = self.device.send(device::Cmd::Fuel(self.device_fuel()));
    }

    /// The display asked for a station's sketch map: answer from the cache, or
    /// draw it on a worker thread (tiles come from the disk cache or OpenFreeMap).
    fn request_map(&mut self, id: String, w: u32, h: u32) {
        let f = &self.cfg.fuel;
        let station = self.fuel_stations.iter().find(|s| s.id == id);
        let Some(st) = station.filter(|s| f.has_place() && (s.lat != 0.0 || s.lng != 0.0)) else {
            self.send_map(&id, Err("unknown station".into()));
            return;
        };
        let key = format!("{id}/{w}x{h}/{:.5},{:.5}", f.lat, f.lng);
        if let Some(v) = self.map_cache.get(&key).cloned() {
            self.send_map(&id, Ok(v));
            return;
        }
        let (home, at) = ((f.lat, f.lng), (st.lat, st.lng));
        let tiles = self.map_tiles.clone();
        let http = self.http.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut guard = tiles.lock().unwrap_or_else(|e| e.into_inner());
            let tiles = guard.get_or_insert_with(map::Tiles::new);
            let started = Instant::now();
            let result = map::render(tiles, &http, home, at, w, h).map_err(|e| e.to_string());
            match &result {
                Ok(v) => log::info!("map for {id}: {} bytes in {:?}", v["r"].as_str().map_or(0, str::len), started.elapsed()),
                Err(e) => log::warn!("map for {id}: {e}"),
            }
            let _ = tx.send(Msg::Map { key, id, result });
        });
    }

    fn on_map(&mut self, key: String, id: String, result: Result<Value, String>) {
        if let Ok(v) = &result {
            if self.map_cache.len() > 24 {
                self.map_cache.clear();
            }
            self.map_cache.insert(key, v.clone());
        }
        self.send_map(&id, result);
    }

    fn send_map(&self, id: &str, result: Result<Value, String>) {
        let msg = match result {
            Ok(mut v) => {
                v["t"] = json!("map");
                v["id"] = json!(id);
                v
            }
            Err(_) => json!({"t": "map", "id": id, "err": display_text(tr(self.lang(), "Offline"), self.display_latin1())}),
        };
        let _ = self.device.send(device::Cmd::Send(msg));
    }

    // ----------------------------------------------------------------- time --
    fn time_action(&mut self, start: bool, customer: &str, source: &str) {
        let at = timesheet::now();
        let result = Sheet::update(|s| if start { s.start(customer, at, "", source) } else { s.stop(at, None) });
        match result {
            Ok(recorded) => {
                if let Some(e) = recorded {
                    log::info!("time: recorded {} for {}", timesheet::hm(e.seconds()), e.customer);
                }
                log::info!("time: {} {customer}", if start { "start" } else { "stop" });
            }
            Err(e) => log::warn!("time: {e:#}"),
        }
        self.sheet = Sheet::load();
        self.sheet_mtime = timesheet::modified();
        self.push_time();
    }

    /// The `time` message: customers with their open and today's seconds (finished
    /// times only; the display adds the running timer itself), and the running timer.
    fn device_time(&self) -> Value {
        let latin1 = self.display_latin1();
        let s = &self.sheet;
        let now = timesheet::now();
        let day = timesheet::day_start(now);
        let mut shown: Vec<&timesheet::Customer> = s.active_customers().collect();
        // The running and the last customer must be on the display even with many customers.
        let keep: Vec<&str> = s.running.iter().map(|r| r.customer.as_str()).chain(s.last_customer.as_deref()).collect();
        for k in keep {
            if let Some(i) = shown.iter().position(|c| c.id == k)
                && i >= timesheet::DISPLAY_CUSTOMERS
            {
                let c = shown.remove(i);
                shown.insert(0, c);
            }
        }
        shown.truncate(timesheet::DISPLAY_CUSTOMERS);
        let customers: Vec<Value> = shown
            .iter()
            .map(|c| {
                let running = s.running.as_ref().filter(|r| r.customer == c.id);
                let run_open = running.map_or(0, |r| (now - r.start).max(0));
                let run_today = running.map_or(0, |r| (now - r.start.max(day)).max(0));
                let name: String = display_text(&c.name, latin1).chars().take(20).collect();
                let mut v = json!({
                    "id": c.id,
                    "n": name,
                    "i": timesheet::icon_index(&c.icon),
                    "o": s.open_seconds(&c.id, now) - run_open,
                    "d": s.seconds_between(Some(&c.id), day, i64::MAX, now) - run_today,
                });
                if let Some(b) = s.last_bill(&c.id) {
                    v["lb"] = json!([b.at, b.billed_seconds]);
                }
                v
            })
            .collect();
        json!({
            "t": "time",
            "c": customers,
            "run": s.running.as_ref().map(|r| json!({"c": r.customer, "s": r.start})),
            "last": s.last_customer.clone().unwrap_or_default(),
        })
    }

    fn push_time(&mut self) {
        let _ = self.device.send(device::Cmd::Time(self.device_time()));
    }

    // ---------------------------------------------------------------- power --
    fn off_reason(&self) -> Option<&'static str> {
        let lang = self.lang();
        if self.suspended || self.shutting_down {
            return Some(tr(lang, "PC asleep"));
        }
        if self.manual_off {
            return Some(tr(lang, "turned off by you"));
        }
        if self.cfg.display.follow_monitor_power && self.monitor_off {
            return Some(tr(lang, "monitors off"));
        }
        let now = chrono::Local::now();
        if self.cfg.display.quiet_hours.contains(now.hour() * 60 + now.minute()) {
            return Some(tr(lang, "quiet hours"));
        }
        None
    }

    fn update_power(&mut self) {
        let on = self.off_reason().is_none();
        if self.display_on != Some(on) {
            self.display_on = Some(on);
            log::info!("display {}", if on { "on" } else { "off" });
            let _ = self.device.send(device::Cmd::Power(on));
            if on {
                self.push_state();
            }
        }
    }

    // -------------------------------------------------------------- updates --
    fn maybe_check_update(&mut self) {
        if self.update.checking || Instant::now() < self.next_update_check {
            return;
        }
        self.next_update_check = Instant::now() + UPDATE_EVERY;
        let explicit = std::mem::take(&mut self.update_requested);
        if !self.cfg.updates.check && !explicit {
            return;
        }
        self.update.checking = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = update::check(&http).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::UpdateChecked(r));
        });
    }

    fn on_update_checked(&mut self, result: Result<Option<update::Release>, String>) {
        self.update.checking = false;
        self.update.last_check = Some(providers::now_unix());
        match result {
            Ok(Some(rel)) => {
                let v = rel.version.to_string();
                self.update.available = Some(v.clone());
                self.update.release_url = Some(rel.url.clone());
                self.update.error = None;
                if self.notified_version.as_deref() != Some(v.as_str()) {
                    self.notified_version = Some(v.clone());
                    let lang = self.lang();
                    notify(
                        &format!("{} · v{v}", tr(lang, "Update available")),
                        tr(lang, "Open the tray menu or the settings to install it."),
                    );
                }
                self.release = Some(rel);
            }
            Ok(None) => {
                self.update.available = None;
                self.update.error = None;
                self.release = None;
            }
            Err(e) => {
                log::warn!("update check: {e}");
                self.update.error = Some(e);
            }
        }
    }

    fn install_update(&mut self) {
        let Some(rel) = self.release.clone() else {
            self.update_requested = true;
            self.next_update_check = Instant::now();
            return;
        };
        if !rel.installable()
            || crate::install::updates_externally()
            || crate::install::is_portable(&std::env::current_exe().unwrap_or_default())
        {
            // Dev builds and platforms without a binary go to the release page.
            let _ = open_url(&rel.url);
            return;
        }
        if self.update.installing {
            return;
        }
        self.update.installing = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = update::install(&http, &rel).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::UpdateInstalled(r));
        });
    }

    // ------------------------------------------------------------- flashing --
    fn start_flash(&mut self, port: String) {
        if self.flash.active {
            return;
        }
        if crate::flash::embedded_image().is_none() {
            self.flash.error = Some("this build carries no display firmware".into());
            return;
        }
        self.flash = FlashStatus { active: true, progress: 0.0, message: "connecting".into(), ..Default::default() };
        let (ack_tx, ack_rx) = mpsc::channel();
        let _ = self.device.send(device::Cmd::Pause(ack_tx));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            // Wait until the device thread let go of the port.
            let _ = ack_rx.recv_timeout(Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(700));
            let progress_tx = tx.clone();
            let mut last = Instant::now() - Duration::from_secs(1);
            let mut report = |p: f32, m: &str| {
                if last.elapsed() >= Duration::from_millis(200) || p >= 1.0 {
                    last = Instant::now();
                    let _ = progress_tx.send(Msg::FlashProgress(p, m.to_string()));
                }
            };
            log::info!("flashing display firmware on {port}");
            let r = crate::flash::flash(&port, &mut report).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::FlashDone(r));
        });
    }

    // -------------------------------------------------------------- publish --
    fn publish(&mut self) {
        let lang = self.lang();
        let status = Status {
            app_version: env!("CARGO_PKG_VERSION").into(),
            pid: std::process::id(),
            written_at: 0,
            device: self.dev.clone(),
            providers: self
                .slots
                .iter()
                .map(|s| ProviderStatus {
                    id: s.id.into(),
                    name: s.name.into(),
                    color: s.color,
                    detected: s.detected,
                    enabled: self.enabled(s.id),
                    usage: s.usage.clone(),
                    ok: s.ok,
                    error: s.error.as_ref().map(|e| e.to_string()),
                    rate_limited: matches!(s.error, Some(FetchError::RateLimited(_))),
                    updated_at: s.updated_at,
                })
                .collect(),
            update: self.update.clone(),
            flash: self.flash.clone(),
            embedded_firmware: crate::flash::embedded_version().map(str::to_string),
            display_on: self.display_on.unwrap_or(true),
            display_off_reason: self.off_reason().map(str::to_string),
            costs: self.cost_summary.clone(),
            paired: self.paired,
            fuel: FuelStatus {
                active: self.cfg.fuel.has_place(),
                loading: self.fuel_in_flight && self.fuel_updated.is_none(),
                stations: self.fuel_stations.len(),
                error: self.fuel_error.as_ref().map(|e| e.to_string()),
                updated_at: self.fuel_updated,
            },
        };
        if self.last_status.as_ref() != Some(&status) {
            let mut stamped = status.clone();
            stamped.written_at = providers::now_unix();
            stamped.write();
            self.last_status = Some(status);
        }

        let left = self.cfg.display.gauges == crate::config::Gauges::Left;
        let mut lines = Vec::new();
        for s in self.shown_slots() {
            let line = match &s.usage {
                Some(u) => {
                    let parts: Vec<String> = u
                        .windows
                        .iter()
                        .take(2)
                        .map(|w| {
                            format!(
                                "{} {}",
                                providers::window_label(w, lang),
                                w.used_percent.map_or("--".to_string(), |p| if left {
                                    format!("{:.0}% {}", (100.0 - p).clamp(0.0, 100.0), tr(lang, "left"))
                                } else {
                                    format!("{p:.0}%")
                                })
                            )
                        })
                        .collect();
                    format!("{}: {}{}", s.name, parts.join(" · "), if s.ok { "" } else { " ⚠" })
                }
                None => match &s.error {
                    Some(e) => format!("{}: {}", s.name, e),
                    None => format!("{}: …", s.name),
                },
            };
            lines.push(line);
        }
        if lines.is_empty() {
            lines.push(tr(lang, "no AI tools found").to_string());
        }
        let device_line = if self.dev.connected {
            format!("{} ({})", tr(lang, "Display: connected"), self.dev.port.clone().unwrap_or_default())
        } else if !self.dev.unflashed_ports.is_empty() {
            tr(lang, "Display: needs firmware").to_string()
        } else {
            tr(lang, "Display: not found").to_string()
        };
        let mut tooltip = format!("Rusty Buddy\n{}", lines.join("\n"));
        tooltip.truncate(120);
        let summary = TraySummary {
            lang,
            tooltip,
            provider_lines: lines,
            device_line,
            update: self.update.available.clone(),
            display_on: !self.manual_off,
            cost_line: self.cost_summary.as_ref().filter(|c| !c.is_empty()).map(|c| {
                format!("{} · {} ({})", tr(lang, "Costs"), crate::settings_ui::usd(c.last(costs::DAYS)), tr(lang, "30 days"))
            }),
            time_line: self.sheet.running.as_ref().map(|r| {
                let name = self.sheet.customer(&r.customer).map_or("?", |c| c.name.as_str());
                let since = chrono::DateTime::from_timestamp(r.start, 0)
                    .map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string())
                    .unwrap_or_default();
                format!("⏱ {name} · {} {since}", tr(lang, "since"))
            }),
        };
        if self.last_summary.as_ref() != Some(&summary) {
            (self.ui)(UiEvent::Summary(summary.clone()));
            self.last_summary = Some(summary);
        }
    }
}

pub fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = crate::providers::hidden_command("cmd");
        c.args(["/C", "start", "", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    cmd.spawn().map(|_| ())
}
