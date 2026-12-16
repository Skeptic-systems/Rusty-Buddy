//! Serial link to the display.
//!
//! A background thread finds the display (Espressif USB VID 0x303A, or the port
//! from the config), checks it runs Rusty Buddy with a `hello` handshake, then
//! streams usage snapshots and heartbeats. It reconnects on its own after
//! unplugging, reboots and firmware updates.

use std::{
    io::{BufRead, BufReader, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::{Value, json};
use serialport::{SerialPort, SerialPortType};

pub const ESPRESSIF_VID: u16 = 0x303A;
const HEARTBEAT: Duration = Duration::from_secs(20);
const RESCAN: Duration = Duration::from_secs(3);
const HANDSHAKE: Duration = Duration::from_millis(3500);

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Hello {
    #[serde(default)]
    pub ver: String,
    #[serde(default)]
    pub board: String,
    #[serde(default)]
    pub rot: Option<u8>,
    #[serde(default)]
    pub bri: Option<u8>,
    #[serde(default)]
    pub timeout: Option<u32>,
    #[serde(default)]
    pub lang: Option<String>,
    /// Touch debug overlay; missing on firmware before 0.1.1.
    #[serde(default)]
    pub dbg: Option<bool>,
    /// Gauges show what is left; missing on firmware before 0.1.7.
    #[serde(default)]
    pub left: Option<bool>,
    /// Theme id; missing on firmware before 0.3.0 (which has no themes).
    #[serde(default)]
    pub theme: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceSettings {
    pub brightness: u8,
    pub rotation: u8,
    pub idle_timeout_secs: u32,
    pub lang: &'static str,
    pub touch_debug: bool,
    pub show_left: bool,
    /// Theme id (see theme.rs).
    pub theme: &'static str,
}

pub enum Cmd {
    /// Latest usage snapshot (a `state` message without clock fields).
    State(Value),
    /// Latest fuel prices (a `fuel` message); firmware before 0.1.9 ignores it.
    Fuel(Value),
    /// Latest customers and timer (a `time` message); firmware before 0.1.15 ignores it.
    Time(Value),
    /// A one-off message for the display (a station map), not kept for reconnects.
    Send(Value),
    /// Live bridge on or off (the display mirrors its screen while on).
    Mirror(bool),
    Power(bool),
    /// Power change that must be on the wire before the caller continues (shutdown).
    PowerSync(bool, Sender<()>),
    Settings(DeviceSettings),
    PreferredPort(String),
    /// Release the serial port (for flashing) until `Resume`.
    Pause(Sender<()>),
    Resume,
}

#[derive(Debug, Clone)]
pub enum Event {
    Connected { port: String, hello: Hello },
    Disconnected { error: Option<String> },
    RefreshRequested,
    /// The display wants the sketch map of a station, `w` x `h` pixels.
    MapRequested { id: String, w: u32, h: u32 },
    /// The big button of the Time app: start the timer for `customer`, or stop it.
    TimeAction { start: bool, customer: String },
    /// Espressif ports that did not answer the handshake (stock firmware).
    Unflashed(Vec<String>),
    PermissionDenied(bool),
}

pub fn spawn(events: impl Fn(Event) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("device".into())
        .spawn(move || Link::new(rx, Box::new(events)).run())
        .expect("spawn device thread");
    tx
}

struct Link {
    rx: Receiver<Cmd>,
    emit: Box<dyn Fn(Event) + Send>,
    state: Option<Value>,
    fuel: Option<Value>,
    time: Option<Value>,
    power: bool,
    settings: Option<DeviceSettings>,
    preferred_port: String,
    paused: bool,
    last_unflashed: Vec<String>,
    last_denied: bool,
    mirror: bool,
    frame: crate::mirror::Frame,
}

/// The display's live bridge lease lasts 10 s; renew it well before.
const MIRROR_RENEW: Duration = Duration::from_secs(3);

struct Conn {
    port: Box<dyn SerialPort>,
    name: String,
    lines: Receiver<Value>,
    stop: Arc<AtomicBool>,
}

impl Drop for Conn {
    fn drop(&mut self) {
        // The reader thread holds a clone of the port handle; it must let go too,
        // or Windows keeps the COM port locked for the next open (and for flashing).
        self.stop.store(true, Ordering::Relaxed);
    }
}

enum Outcome {
    Lost(Option<String>),
    Pause(Sender<()>),
}

/// Ports worth probing: Espressif USB devices, plus the configured one.
pub fn candidate_ports(preferred: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !preferred.trim().is_empty() {
        out.push(preferred.trim().to_string());
    }
    if let Ok(ports) = serialport::available_ports() {
        for p in ports {
            if let SerialPortType::UsbPort(info) = &p.port_type
                && info.vid == ESPRESSIF_VID
                && !out.contains(&p.port_name)
            {
                out.push(p.port_name);
            }
        }
    }
    // Linux exposes both /dev/ttyACM0 and /dev/serial/by-id links; keep real devices only.
    out.retain(|p| !p.contains("/by-id/"));
    // macOS lists every port twice; /dev/tty.* waits for a carrier on open, /dev/cu.* does not.
    if cfg!(target_os = "macos") {
        out.retain(|p| !p.starts_with("/dev/tty."));
    }
    out
}

fn open(name: &str) -> serialport::Result<Box<dyn SerialPort>> {
    let mut port = serialport::new(name, 115_200)
        .timeout(Duration::from_millis(200))
        .dtr_on_open(true)
        .open()?;
    // USB-Serial-JTAG resets the chip on RTS=1/DTR=0; keep RTS low.
    let _ = port.write_request_to_send(false);
    let _ = port.write_data_terminal_ready(true);
    Ok(port)
}

fn send_line(port: &mut dyn SerialPort, value: &Value) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    port.write_all(&line)?;
    port.flush()
}

fn clock_fields(v: &mut Value) {
    let now = chrono::Local::now();
    v["now"] = json!(now.timestamp());
    v["tz"] = json!(now.offset().local_minus_utc());
}

impl Link {
    fn new(rx: Receiver<Cmd>, emit: Box<dyn Fn(Event) + Send>) -> Self {
        Self {
            rx,
            emit,
            state: None,
            fuel: None,
            time: None,
            power: true,
            settings: None,
            preferred_port: String::new(),
            paused: false,
            last_unflashed: Vec::new(),
            last_denied: false,
            mirror: false,
            frame: crate::mirror::Frame::new(),
        }
    }

    /// Applies a command while no display is connected. Returns false when the
    /// channel is gone (app exiting).
    fn absorb(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::State(v) => self.state = Some(v),
            Cmd::Fuel(v) => self.fuel = Some(v),
            Cmd::Time(v) => self.time = Some(v),
            Cmd::Send(_) => {}
            Cmd::Mirror(on) => self.mirror = on,
            Cmd::Power(on) => self.power = on,
            Cmd::PowerSync(on, ack) => {
                self.power = on;
                let _ = ack.send(());
            }
            Cmd::Settings(s) => self.settings = Some(s),
            Cmd::PreferredPort(p) => self.preferred_port = p,
            Cmd::Pause(ack) => {
                self.paused = true;
                let _ = ack.send(());
            }
            Cmd::Resume => self.paused = false,
        }
    }

    fn run(mut self) {
        loop {
            if !self.paused
                && let Some(conn) = self.discover()
            {
                match self.serve(conn) {
                    Outcome::Lost(error) => (self.emit)(Event::Disconnected { error }),
                    Outcome::Pause(ack) => {
                        (self.emit)(Event::Disconnected { error: None });
                        self.paused = true;
                        let _ = ack.send(());
                    }
                }
            }
            // Idle until the next scan, still taking commands.
            let deadline = Instant::now() + RESCAN;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                match self.rx.recv_timeout(left) {
                    Ok(cmd) => self.absorb(cmd),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                if Instant::now() >= deadline && !self.paused {
                    break;
                }
            }
        }
    }

    fn discover(&mut self) -> Option<Conn> {
        let mut unflashed = Vec::new();
        let mut denied = false;
        for name in candidate_ports(&self.preferred_port) {
            match open(&name) {
                Ok(port) => match handshake(port, &name) {
                    Ok((conn, hello)) => {
                        self.report_probe(Vec::new(), false);
                        log::info!("display found on {name}: firmware {} ({})", hello.ver, hello.board);
                        (self.emit)(Event::Connected { port: name, hello: hello.clone() });
                        return Some(self.greet(conn, &hello));
                    }
                    Err(e) => {
                        log::debug!("{name}: no Rusty Buddy handshake ({e})");
                        unflashed.push(name);
                    }
                },
                Err(e) => {
                    log::debug!("{name}: cannot open ({e})");
                    if matches!(e.kind, serialport::ErrorKind::Io(std::io::ErrorKind::PermissionDenied))
                        || e.description.to_lowercase().contains("permission")
                    {
                        denied = true;
                    }
                }
            }
        }
        self.report_probe(unflashed, denied);
        None
    }

    fn report_probe(&mut self, unflashed: Vec<String>, denied: bool) {
        if unflashed != self.last_unflashed {
            self.last_unflashed = unflashed.clone();
            (self.emit)(Event::Unflashed(unflashed));
        }
        if denied != self.last_denied {
            self.last_denied = denied;
            (self.emit)(Event::PermissionDenied(denied));
        }
    }

    /// Brings a fresh connection up to date: settings, power, data.
    fn greet(&mut self, mut conn: Conn, hello: &Hello) -> Conn {
        if let Some(s) = &self.settings {
            let mut cfg = json!({"t": "cfg"});
            if hello.bri != Some(s.brightness) {
                cfg["bri"] = json!(s.brightness);
            }
            if hello.timeout != Some(s.idle_timeout_secs) {
                cfg["timeout"] = json!(s.idle_timeout_secs);
            }
            // Rotation and language make the display restart; only send real changes.
            if hello.rot.is_some() && hello.rot != Some(s.rotation) {
                cfg["rot"] = json!(s.rotation);
            }
            if hello.lang.is_some() && hello.lang.as_deref() != Some(s.lang) {
                cfg["lang"] = json!(s.lang);
            }
            // A theme change restarts the display too.
            if hello.theme.is_some() && hello.theme.as_deref() != Some(s.theme) {
                cfg["theme"] = json!(s.theme);
            }
            if hello.dbg.unwrap_or(false) != s.touch_debug {
                cfg["dbg"] = json!(s.touch_debug);
            }
            if hello.left != Some(s.show_left) {
                cfg["left"] = json!(s.show_left);
            }
            if cfg.as_object().is_some_and(|o| o.len() > 1) {
                let _ = send_line(conn.port.as_mut(), &cfg);
            }
        }
        let _ = send_line(conn.port.as_mut(), &json!({"t": "power", "on": self.power}));
        if let Some(state) = &self.state {
            let mut v = state.clone();
            clock_fields(&mut v);
            let _ = send_line(conn.port.as_mut(), &v);
        }
        if let Some(fuel) = &self.fuel {
            let _ = send_line(conn.port.as_mut(), fuel);
        }
        if let Some(time) = &self.time {
            let mut v = time.clone();
            clock_fields(&mut v);
            let _ = send_line(conn.port.as_mut(), &v);
        }
        if self.mirror {
            let _ = send_line(conn.port.as_mut(), &json!({"t": "mirror", "on": true}));
        }
        conn
    }

    fn serve(&mut self, mut conn: Conn) -> Outcome {
        let mut last_sent = Instant::now();
        let mut mirror_renewed = Instant::now();
        loop {
            // Messages from the display.
            loop {
                match conn.lines.try_recv() {
                    Ok(v) => {
                        if v["t"] == "fb" {
                            self.frame.apply(&v);
                        } else if v["t"] == "refresh" {
                            (self.emit)(Event::RefreshRequested);
                        } else if v["t"] == "map" {
                            if let Some(id) = v["id"].as_str() {
                                let dim = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
                                (self.emit)(Event::MapRequested { id: id.to_string(), w: dim("w"), h: dim("h") });
                            }
                        } else if v["t"] == "time" {
                            let start = v["do"] == "start";
                            let customer = v["c"].as_str().unwrap_or("").to_string();
                            (self.emit)(Event::TimeAction { start, customer });
                        } else if v["t"] == "touch" {
                            log::info!("touch: x {} y {} (raw {} {})", v["x"], v["y"], v["rx"], v["ry"]);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        return Outcome::Lost(Some(format!("{} disconnected", conn.name)));
                    }
                }
            }

            self.frame.save_if_due();

            let mut out: Vec<Value> = Vec::new();
            let mut ack: Option<Sender<()>> = None;
            // While mirroring, look at the display's lines more often.
            let wait = Duration::from_millis(if self.mirror { 25 } else { 250 });
            match self.rx.recv_timeout(wait) {
                Ok(Cmd::State(v)) => {
                    self.state = Some(v.clone());
                    let mut v = v;
                    clock_fields(&mut v);
                    out.push(v);
                }
                Ok(Cmd::Fuel(v)) => {
                    self.fuel = Some(v.clone());
                    out.push(v);
                }
                Ok(Cmd::Time(v)) => {
                    self.time = Some(v.clone());
                    let mut v = v;
                    clock_fields(&mut v);
                    out.push(v);
                }
                Ok(Cmd::Send(v)) => out.push(v),
                Ok(Cmd::Mirror(on)) => {
                    self.mirror = on;
                    mirror_renewed = Instant::now();
                    out.push(json!({"t": "mirror", "on": on}));
                }
                Ok(Cmd::Power(on)) => {
                    self.power = on;
                    out.push(json!({"t": "power", "on": on}));
                }
                Ok(Cmd::PowerSync(on, a)) => {
                    self.power = on;
                    out.push(json!({"t": "power", "on": on}));
                    ack = Some(a);
                }
                Ok(Cmd::Settings(s)) => {
                    let changed = self.settings.as_ref() != Some(&s);
                    let old = self.settings.replace(s.clone());
                    if changed {
                        let mut cfg = json!({
                            "t": "cfg", "bri": s.brightness, "timeout": s.idle_timeout_secs, "dbg": s.touch_debug,
                            "left": s.show_left
                        });
                        if old.as_ref().map(|o| o.rotation) != Some(s.rotation) && old.is_some() {
                            cfg["rot"] = json!(s.rotation);
                        }
                        if old.as_ref().map(|o| o.lang) != Some(s.lang) && old.is_some() {
                            cfg["lang"] = json!(s.lang);
                        }
                        if old.as_ref().map(|o| o.theme) != Some(s.theme) && old.is_some() {
                            cfg["theme"] = json!(s.theme);
                        }
                        out.push(cfg);
                    }
                }
                Ok(Cmd::PreferredPort(p)) => {
                    let switch = !p.is_empty() && p != conn.name;
                    self.preferred_port = p;
                    if switch {
                        return Outcome::Lost(None);
                    }
                }
                Ok(Cmd::Pause(a)) => return Outcome::Pause(a),
                Ok(Cmd::Resume) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Outcome::Lost(None),
            }
            if self.mirror && mirror_renewed.elapsed() >= MIRROR_RENEW {
                mirror_renewed = Instant::now();
                out.push(json!({"t": "mirror", "on": true}));
            }
            if out.is_empty() && last_sent.elapsed() >= HEARTBEAT {
                let mut ping = json!({"t": "ping"});
                clock_fields(&mut ping);
                out.push(ping);
            }
            for msg in &out {
                if let Err(e) = send_line(conn.port.as_mut(), msg) {
                    if let Some(a) = ack.take() {
                        let _ = a.send(());
                    }
                    return Outcome::Lost(Some(format!("write to {} failed: {e}", conn.name)));
                }
                last_sent = Instant::now();
            }
            if let Some(a) = ack {
                let _ = a.send(());
            }
        }
    }
}

/// Sends `hello` until the display answers with Rusty Buddy's hello.
fn handshake(port: Box<dyn SerialPort>, name: &str) -> anyhow::Result<(Conn, Hello)> {
    let reader = port.try_clone()?;
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<Value>();
    let reader_stop = stop.clone();
    std::thread::Builder::new().name(format!("rx {name}")).spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut buf = Vec::new();
        while !reader_stop.load(Ordering::Relaxed) {
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => break,
                Ok(_) if buf.ends_with(b"\n") => {
                    let text = String::from_utf8_lossy(&buf);
                    let text = text.trim();
                    // Boot logs and other noise are not JSON; skip them.
                    if text.starts_with('{')
                        && let Ok(v) = serde_json::from_str::<Value>(text)
                        && tx.send(v).is_err()
                    {
                        break;
                    }
                    buf.clear();
                }
                // A timeout can split a line; keep the partial bytes in `buf`.
                Ok(_) => {}
                Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {}
                Err(_) => break,
            }
            if buf.len() > 64 * 1024 {
                buf.clear();
            }
        }
    })?;

    let mut conn = Conn { port, name: name.to_string(), lines: rx, stop };
    let deadline = Instant::now() + HANDSHAKE;
    let mut next_hello = Instant::now();
    while Instant::now() < deadline {
        if Instant::now() >= next_hello {
            // Leading newline terminates whatever half line the device might hold.
            conn.port.write_all(b"\n{\"t\":\"hello\"}\n")?;
            conn.port.flush()?;
            next_hello = Instant::now() + Duration::from_millis(700);
        }
        match conn.lines.recv_timeout(Duration::from_millis(100)) {
            Ok(v) if v["t"] == "hello" && v["fw"] == "rusty-buddy" => {
                let hello: Hello = serde_json::from_value(v).unwrap_or_default();
                return Ok((conn, hello));
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => anyhow::bail!("port closed"),
        }
    }
    // Dropping the connection stops the reader thread and releases the port.
    anyhow::bail!("no answer")
}
