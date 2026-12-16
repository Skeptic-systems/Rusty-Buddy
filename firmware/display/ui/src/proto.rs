//! The serial protocol: newline-delimited JSON over USB (see firmware/src/main.cpp for
//! the full list). `apply` reads one line from the app into the state; the firmware then
//! tells the UI what changed. Missing or mistyped fields fall back to defaults, like
//! ArduinoJson's `doc["x"] | default` did, so an older or newer app never breaks the display.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use serde_json::{Map, Value, json};

use crate::state::*;

/// What a line from the app asks for. State, fuel and time are already in the state
/// when this comes back; the rest is for the firmware to act on.
#[derive(Debug, PartialEq)]
pub enum Msg {
    Hello,
    State,
    Ping,
    /// The PC goes to sleep / shuts down (false) or is back (true).
    Power(bool),
    Fuel,
    Map(MapMsg),
    Time,
    /// Live bridge: send screen changes for the next 10 s (true) or stop.
    Mirror(bool),
    /// A tap from the app's live view.
    Tap(i32, i32),
    Cfg(Cfg),
}

/// A station map answer (see `map::MapAnswer`).
#[derive(Debug, PartialEq, Default)]
pub struct MapMsg {
    pub id: String,
    pub err: String,
    pub hx: i32,
    pub hy: i32,
    pub sx: i32,
    pub sy: i32,
    pub mpx: i32,
    pub lines: String,
}

/// Settings from the app; only what the message carries is set.
#[derive(Debug, PartialEq, Default)]
pub struct Cfg {
    pub bri: Option<i32>,
    pub timeout: Option<i32>,
    pub rot: Option<i32>,
    pub lang: Option<Lang>,
    pub left: Option<bool>,
    pub dbg: Option<bool>,
    /// Index into `pal::ALL`; themes this firmware does not know are left out.
    pub theme: Option<usize>,
}

fn get<'a>(o: &'a Value, k: &str) -> &'a Value {
    o.get(k).unwrap_or(&Value::Null)
}
fn s(o: &Value, k: &str, def: &str) -> String {
    get(o, k).as_str().unwrap_or(def).to_string()
}
fn i(o: &Value, k: &str, def: i64) -> i64 {
    get(o, k).as_i64().unwrap_or(def)
}
fn b(o: &Value, k: &str, def: bool) -> bool {
    get(o, k).as_bool().unwrap_or(def)
}
fn arr<'a>(o: &'a Value, k: &str) -> &'a [Value] {
    get(o, k).as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn color(o: &Value, k: &str) -> u32 {
    u32::from_str_radix(
        get(o, k)
            .as_str()
            .unwrap_or("B0A090")
            .trim_start_matches('#'),
        16,
    )
    .unwrap_or(0xB0A090)
}
/// The last `N` values, right-aligned (the last one is always "now" or "today").
fn right_aligned<const N: usize>(v: &[Value]) -> [i32; N] {
    let mut out = [0; N];
    for (d, slot) in out.iter_mut().enumerate() {
        let src = v.len() as isize - N as isize + d as isize;
        if src >= 0 {
            *slot = v[src as usize].as_i64().unwrap_or(0) as i32;
        }
    }
    out
}

/// Reads one line from the app. Returns None for lines that are not JSON or not known.
pub fn apply(line: &str, st: &mut AppState, millis: u32) -> Option<Msg> {
    let doc: Value = serde_json::from_str(line).ok()?;
    let t = get(&doc, "t").as_str().unwrap_or("");
    Some(match t {
        "hello" => Msg::Hello,
        "state" => {
            apply_clock(&doc, st, millis);
            apply_state(&doc, st);
            Msg::State
        }
        "ping" => {
            apply_clock(&doc, st, millis);
            Msg::Ping
        }
        "power" => Msg::Power(b(&doc, "on", true)),
        "fuel" => {
            apply_fuel(&doc, &mut st.fuel);
            Msg::Fuel
        }
        "map" => Msg::Map(MapMsg {
            id: s(&doc, "id", ""),
            err: s(&doc, "err", ""),
            hx: i(&doc, "hx", 0) as i32,
            hy: i(&doc, "hy", 0) as i32,
            sx: i(&doc, "sx", 0) as i32,
            sy: i(&doc, "sy", 0) as i32,
            mpx: i(&doc, "mpx", 0) as i32,
            lines: s(&doc, "r", ""),
        }),
        "time" => {
            apply_clock(&doc, st, millis);
            apply_time(&doc, &mut st.time);
            Msg::Time
        }
        "mirror" => Msg::Mirror(b(&doc, "on", false)),
        "tap" => Msg::Tap(i(&doc, "x", 0) as i32, i(&doc, "y", 0) as i32),
        "cfg" => Msg::Cfg(Cfg {
            bri: get(&doc, "bri").as_i64().map(|v| v as i32),
            timeout: get(&doc, "timeout").as_i64().map(|v| v as i32),
            rot: get(&doc, "rot").as_i64().map(|v| v as i32),
            lang: get(&doc, "lang")
                .as_str()
                .map(|l| if l == "de" { Lang::De } else { Lang::En }),
            left: get(&doc, "left").as_bool(),
            dbg: get(&doc, "dbg").as_bool(),
            theme: get(&doc, "theme").as_str().and_then(crate::pal::index_of),
        }),
        _ => return None,
    })
}

fn apply_clock(doc: &Value, st: &mut AppState, millis: u32) {
    if let Some(now) = get(doc, "now").as_i64()
        && now > 1_600_000_000
    {
        st.epoch_base = now - (millis / 1000) as i64;
        st.clock_valid = true;
    }
    if let Some(tz) = get(doc, "tz").as_i64() {
        st.tz_offset = tz as i32;
    }
}

fn apply_state(doc: &Value, st: &mut AppState) {
    let mut providers = Vec::new();
    for jp in arr(doc, "providers").iter().take(MAX_PROVIDERS) {
        let id = s(jp, "id", "");
        providers.push(Provider {
            name: s(jp, "name", &id),
            plan: s(jp, "plan", ""),
            account: s(jp, "account", ""),
            error: s(jp, "err", ""),
            color: color(jp, "color"),
            ok: b(jp, "ok", true),
            updated: i(jp, "upd", 0),
            cost30: get(jp, "c30").as_i64().map(|v| v as i32).unwrap_or(-1),
            windows: arr(jp, "win")
                .iter()
                .take(MAX_WINDOWS)
                .map(|jw| UsageWindow {
                    label: s(jw, "l", ""),
                    used: get(jw, "u")
                        .as_i64()
                        .map(|u| u.clamp(0, 100) as i32)
                        .unwrap_or(-1),
                    reset: i(jw, "r", 0),
                })
                .collect(),
            id,
        });
    }
    let same_layout = providers.len() == st.providers.len()
        && providers
            .iter()
            .zip(&st.providers)
            .all(|(a, b)| a.id == b.id);

    let jc = get(doc, "cost");
    let c = &mut st.cost;
    c.valid = jc.is_object();
    if c.valid {
        c.today = i(jc, "t", 0) as i32;
        c.week = i(jc, "w", 0) as i32;
        c.month = i(jc, "m", 0) as i32;
        let x = arr(jc, "x");
        for (k, label) in c.x_labels.iter_mut().enumerate() {
            *label = x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        }
        c.series = arr(jc, "s")
            .iter()
            .take(MAX_PROVIDERS)
            .map(|js| CostSeries {
                name: s(js, "n", ""),
                color: color(js, "c"),
                month: i(js, "m", 0) as i32,
                days: right_aligned::<COST_DAYS>(arr(js, "v")),
            })
            .collect();
    }
    st.providers = providers;
    st.have_data = true;
    st.data_rev = st.data_rev.wrapping_add(1);
    if !same_layout {
        st.layout_rev = st.layout_rev.wrapping_add(1);
    }
}

fn apply_fuel(doc: &Value, f: &mut FuelData) {
    f.received = true;
    f.set = b(doc, "set", false);
    f.err = s(doc, "err", "");
    f.place = s(doc, "place", "");
    f.petrol = s(doc, "pet", "E5");
    f.radius = i(doc, "r", 5) as i32;
    f.updated = i(doc, "upd", 0);
    f.st = arr(doc, "s")
        .iter()
        .take(MAX_STATIONS)
        .map(|js| Station {
            id: s(js, "id", ""),
            name: s(js, "n", ""),
            street: s(js, "a", ""),
            dist: i(js, "d", 0) as i32,
            open: b(js, "o", true),
            diesel: i(js, "di", 0) as i32,
            petrol: i(js, "b", 0) as i32,
        })
        .collect();
    let h = get(doc, "h");
    f.hist_diesel = right_aligned::<FUEL_SLOTS>(arr(h, "di"));
    f.hist_petrol = right_aligned::<FUEL_SLOTS>(arr(h, "b"));
}

fn apply_time(doc: &Value, t: &mut TimeData) {
    t.received = true;
    t.c = arr(doc, "c")
        .iter()
        .take(MAX_CUSTOMERS)
        .map(|jc| {
            let lb = arr(jc, "lb");
            Customer {
                id: s(jc, "id", ""),
                name: s(jc, "n", ""),
                icon: i(jc, "i", 0) as u8,
                open: i(jc, "o", 0) as i32,
                today: i(jc, "d", 0) as i32,
                bill_at: lb.first().and_then(Value::as_i64).unwrap_or(0),
                bill_secs: lb.get(1).and_then(Value::as_i64).unwrap_or(0) as i32,
            }
        })
        .collect();
    let run = get(doc, "run");
    t.run_id = s(run, "c", "");
    t.run_start = i(run, "s", 0);
    t.last = s(doc, "last", "");
}

// ------------------------------------------------------------- to the app --

fn line(v: Value) -> String {
    let mut out = v.to_string();
    out.push('\n');
    out
}

/// What the display says about itself when the app says hello.
pub struct HelloInfo<'a> {
    pub ver: &'a str,
    pub proto: i32,
    pub w: i32,
    pub h: i32,
    pub rot: i32,
    pub bri: i32,
    pub timeout: i32,
    pub lang: Lang,
    pub left: bool,
    pub dbg: bool,
    pub theme: &'a str,
}

pub fn hello(h: &HelloInfo) -> String {
    line(json!({
        "t": "hello", "fw": "rusty-buddy", "ver": h.ver, "proto": h.proto,
        "board": "freenove-fnk0104b", "w": h.w, "h": h.h, "rot": h.rot, "bri": h.bri,
        "timeout": h.timeout, "lang": if h.lang == Lang::De { "de" } else { "en" },
        "left": h.left, "dbg": h.dbg, "theme": h.theme,
    }))
}

pub fn map_request(id: &str, w: i32, h: i32) -> String {
    line(json!({ "t": "map", "id": id, "w": w, "h": h }))
}

pub fn time_action(start: bool, customer: &str) -> String {
    let mut m = Map::new();
    m.insert("t".into(), "time".into());
    m.insert("do".into(), if start { "start" } else { "stop" }.into());
    if start {
        m.insert("c".into(), customer.into());
    }
    line(Value::Object(m))
}

pub fn touch(x: i32, y: i32, rx: i32, ry: i32) -> String {
    line(json!({ "t": "touch", "x": x, "y": y, "rx": rx, "ry": ry }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_message() {
        let mut st = AppState::default();
        let line = r#"{"t":"state","now":1796940000,"tz":3600,"providers":[
            {"id":"claude","name":"Claude","plan":"Pro","color":"D97757","upd":1796939910,"c30":22690,
             "win":[{"l":"5h","u":47,"r":1796948000},{"l":"Week","u":130},{"l":"x","u":null}]},
            {"id":"codex","ok":false,"err":"Login expired","win":[]}],
            "cost":{"t":423,"w":6027,"m":22812,"x":["Nov 28","Dec 5","Today"],
             "s":[{"n":"Claude","c":"D97757","m":22690,"v":[1,2,3]}]}}"#;
        assert_eq!(apply(line, &mut st, 5000), Some(Msg::State));
        assert!(st.clock_valid && st.have_data);
        assert_eq!(st.epoch_base, 1796940000 - 5);
        assert_eq!(st.tz_offset, 3600);
        assert_eq!(st.providers.len(), 2);
        let p = &st.providers[0];
        assert_eq!((p.color, p.cost30, p.windows.len()), (0xD97757, 22690, 3));
        assert_eq!(p.windows[1].used, 100); // clamped
        assert_eq!(p.windows[2].used, -1); // unknown
        let q = &st.providers[1];
        assert_eq!(
            (q.name.as_str(), q.ok, q.cost30, q.color),
            ("codex", false, -1, 0xB0A090)
        );
        assert!(st.cost.valid);
        assert_eq!(st.cost.series[0].days[COST_DAYS - 1], 3);
        assert_eq!(st.cost.series[0].days[COST_DAYS - 3], 1);
        assert_eq!(st.cost.series[0].days[0], 0);
        let rev = st.layout_rev;
        apply(line, &mut st, 6000);
        assert_eq!(st.layout_rev, rev, "same tools: same layout");
        apply(r#"{"t":"state","providers":[]}"#, &mut st, 7000);
        assert_eq!(st.layout_rev, rev + 1);
        assert!(!st.cost.valid);
    }

    #[test]
    fn fuel_time_and_others() {
        let mut st = AppState::default();
        let fuel = r#"{"t":"fuel","set":true,"place":"Home","pet":"E10","r":7,"upd":5,
            "s":[{"id":"a","n":"ARAL","a":"Str. 1","d":12,"o":false,"di":1659,"b":1789}],
            "h":{"di":[1,2],"b":[]}}"#;
        assert_eq!(apply(fuel, &mut st, 0), Some(Msg::Fuel));
        let f = &st.fuel;
        assert!(f.received && f.set);
        assert_eq!((f.petrol.as_str(), f.radius, f.st.len()), ("E10", 7, 1));
        assert!(!f.st[0].open);
        assert_eq!(f.hist_diesel[FUEL_SLOTS - 1], 2);
        assert_eq!(f.hist_petrol[FUEL_SLOTS - 1], 0);

        let time = r#"{"t":"time","c":[{"id":"c1","n":"Acme","i":2,"o":3600,"d":900,"lb":[1700000000,7200]}],
            "run":{"c":"c1","s":1796940000},"last":"c1"}"#;
        assert_eq!(apply(time, &mut st, 0), Some(Msg::Time));
        let t = &st.time;
        assert_eq!(
            (t.c[0].icon, t.c[0].open, t.c[0].bill_secs),
            (2, 3600, 7200)
        );
        assert_eq!((t.run_id.as_str(), t.run_start), ("c1", 1796940000));
        apply(r#"{"t":"time","c":[],"run":null}"#, &mut st, 0);
        assert!(st.time.run_id.is_empty() && st.time.c.is_empty());

        assert_eq!(
            apply(r#"{"t":"power","on":false}"#, &mut st, 0),
            Some(Msg::Power(false))
        );
        assert_eq!(
            apply(r#"{"t":"tap","x":3,"y":4}"#, &mut st, 0),
            Some(Msg::Tap(3, 4))
        );
        assert_eq!(
            apply(r#"{"t":"cfg","bri":99,"lang":"de"}"#, &mut st, 0),
            Some(Msg::Cfg(Cfg {
                bri: Some(99),
                lang: Some(Lang::De),
                ..Default::default()
            }))
        );
        assert_eq!(
            apply(r#"{"t":"cfg","theme":"panda"}"#, &mut st, 0),
            Some(Msg::Cfg(Cfg {
                theme: Some(5),
                ..Default::default()
            }))
        );
        assert_eq!(
            apply(r#"{"t":"cfg","theme":"from-the-future"}"#, &mut st, 0),
            Some(Msg::Cfg(Cfg::default()))
        );
        assert_eq!(apply("not json", &mut st, 0), None);
        assert_eq!(apply(r#"{"t":"nope"}"#, &mut st, 0), None);
        let Some(Msg::Map(m)) = apply(r#"{"t":"map","id":"a","hx":1,"r":"6Da"}"#, &mut st, 0)
        else {
            panic!()
        };
        assert_eq!((m.id.as_str(), m.hx, m.lines.as_str()), ("a", 1, "6Da"));
    }

    #[test]
    fn messages_to_the_app() {
        assert_eq!(
            time_action(false, "x"),
            "{\"do\":\"stop\",\"t\":\"time\"}\n"
        );
        assert!(time_action(true, "c\"1").contains("\"c\":\"c\\\"1\""));
        assert!(map_request("a", 1, 2).ends_with('\n'));
    }
}
