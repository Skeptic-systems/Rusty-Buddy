//! Time tracking: customers, the running timer, recorded times and bills.
//!
//! Everything lives in one JSON file next to the config (`timesheet.json`). Three
//! processes write it: the tray app (start/stop on the display), the settings window
//! and the MCP server (`--mcp`). Each change takes a lock file, reads the newest
//! state, changes it and swaps the file in one step, so no change gets lost. The tray
//! app watches the file and sends the new state to the display.
//!
//! Billing ("Abrechnen") takes a customer's open times off the list and keeps them in
//! a bill, so the totals start from zero while the bill still says what was billed
//! (and can be undone).

use std::{
    fs::File,
    path::{Path, PathBuf},
    time::SystemTime,
};

use anyhow::{Context, bail};
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};

/// Customers shown on the display (the rest only in the app).
pub const DISPLAY_CUSTOMERS: usize = 12;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub customers: Vec<Customer>,
    /// Times not billed yet, oldest first.
    pub entries: Vec<Entry>,
    pub running: Option<Running>,
    /// Newest last.
    pub bills: Vec<Bill>,
    /// The customer the display shows when nothing runs (the last one used).
    pub last_customer: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Customer {
    pub id: String,
    pub name: String,
    /// Icon name from the shared icon set (see `ICON_NAMES`).
    pub icon: String,
    pub note: String,
    /// Hidden from the display and lists, kept for its bills.
    pub archived: bool,
    pub created: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub customer: String,
    /// Unix seconds.
    pub start: i64,
    pub end: i64,
    pub note: String,
    /// Where it was recorded: "display", "app", "mcp".
    pub source: String,
}

impl Entry {
    pub fn seconds(&self) -> i64 {
        (self.end - self.start).max(0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Running {
    pub customer: String,
    pub start: i64,
    pub note: String,
    pub source: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bill {
    pub id: String,
    pub customer: String,
    pub at: i64,
    /// Sum of the times as recorded.
    pub seconds: i64,
    /// What was billed after rounding.
    pub billed_seconds: i64,
    pub rounding_min: u32,
    pub note: String,
    /// The times this bill covers (for undo and the record).
    pub entries: Vec<Entry>,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn new_id(prefix: &str) -> String {
    let n = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    // base 36 of the nanoseconds, plus the pid so two processes never collide
    let mut v = n ^ ((std::process::id() as u128) << 64);
    let mut s = String::new();
    while v > 0 {
        let d = (v % 36) as u32;
        s.push(char::from_digit(d, 36).unwrap_or('0'));
        v /= 36;
    }
    format!("{prefix}{}", &s[..s.len().min(10)])
}

pub fn file() -> PathBuf {
    crate::paths::config_dir().join("timesheet.json")
}

fn lock_file() -> PathBuf {
    crate::paths::config_dir().join("timesheet.lock")
}

pub fn modified() -> Option<SystemTime> {
    std::fs::metadata(file()).and_then(|m| m.modified()).ok()
}

impl Sheet {
    pub fn load() -> Self {
        Self::load_from(&file())
    }

    fn load_from(path: &Path) -> Self {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                log::warn!("timesheet.json is unreadable ({e}); keeping a copy and starting empty");
                let _ = std::fs::copy(path, path.with_extension("json.broken"));
                Sheet::default()
            }),
            Err(_) => Sheet::default(),
        }
    }

    fn save_to(&self, path: &Path) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        crate::paths::write_atomic(path, &bytes)?;
        Ok(())
    }

    /// Reads the newest state, applies `change` and writes it back, all under the lock.
    /// Nothing is written when `change` fails.
    pub fn update<T>(change: impl FnOnce(&mut Sheet) -> anyhow::Result<T>) -> anyhow::Result<T> {
        let lock = File::options().create(true).truncate(false).write(true).open(lock_file())?;
        lock.lock().context("timesheet lock")?;
        let path = file();
        let mut sheet = Self::load_from(&path);
        let before = sheet.clone();
        let out = change(&mut sheet)?;
        if sheet != before {
            sheet.save_to(&path)?;
        }
        drop(lock);
        Ok(out)
    }

    // ------------------------------------------------------------ lookups --
    pub fn customer(&self, id: &str) -> Option<&Customer> {
        self.customers.iter().find(|c| c.id == id)
    }

    /// Finds a customer by id or by name (case-insensitive, also a unique prefix).
    pub fn find_customer(&self, key: &str) -> anyhow::Result<&Customer> {
        let key = key.trim();
        if let Some(c) = self.customers.iter().find(|c| c.id == key) {
            return Ok(c);
        }
        let lower = key.to_lowercase();
        if let Some(c) = self.customers.iter().find(|c| c.name.to_lowercase() == lower) {
            return Ok(c);
        }
        let matches: Vec<&Customer> =
            self.customers.iter().filter(|c| c.name.to_lowercase().starts_with(&lower)).collect();
        match matches.as_slice() {
            [one] => Ok(one),
            [] => bail!("no customer \"{key}\""),
            _ => bail!("\"{key}\" matches several customers: {}", matches.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")),
        }
    }

    pub fn active_customers(&self) -> impl Iterator<Item = &Customer> {
        self.customers.iter().filter(|c| !c.archived)
    }

    /// Open (not billed) seconds of a customer, the running timer included.
    pub fn open_seconds(&self, customer: &str, now: i64) -> i64 {
        let done: i64 = self.entries.iter().filter(|e| e.customer == customer).map(Entry::seconds).sum();
        done + self.running_seconds(customer, now)
    }

    fn running_seconds(&self, customer: &str, now: i64) -> i64 {
        self.running.as_ref().filter(|r| r.customer == customer).map_or(0, |r| (now - r.start).max(0))
    }

    /// Seconds of a customer that fall into `[from, to)`, billed ones included.
    pub fn seconds_between(&self, customer: Option<&str>, from: i64, to: i64, now: i64) -> i64 {
        let overlap = |s: i64, e: i64| (e.min(to) - s.max(from)).max(0);
        let wanted = |c: &str| customer.is_none_or(|k| k == c);
        let open: i64 = self.entries.iter().filter(|e| wanted(&e.customer)).map(|e| overlap(e.start, e.end)).sum();
        let billed: i64 = self
            .bills
            .iter()
            .flat_map(|b| b.entries.iter())
            .filter(|e| wanted(&e.customer))
            .map(|e| overlap(e.start, e.end))
            .sum();
        let run = self.running.as_ref().filter(|r| wanted(&r.customer)).map_or(0, |r| overlap(r.start, now));
        open + billed + run
    }

    pub fn last_bill(&self, customer: &str) -> Option<&Bill> {
        self.bills.iter().rev().find(|b| b.customer == customer)
    }

    // ------------------------------------------------------------ changes --
    pub fn add_customer(&mut self, name: &str, icon: &str, note: &str) -> anyhow::Result<Customer> {
        let name = name.trim();
        if name.is_empty() {
            bail!("a customer needs a name");
        }
        if self.customers.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
            bail!("there is already a customer \"{name}\"");
        }
        let c = Customer {
            id: new_id("c"),
            name: name.to_string(),
            icon: icon_or_default(icon).to_string(),
            note: note.trim().to_string(),
            archived: false,
            created: now(),
        };
        self.customers.push(c.clone());
        Ok(c)
    }

    /// Removes a customer. With open times it refuses unless `force`; bills stay.
    pub fn delete_customer(&mut self, id: &str, force: bool) -> anyhow::Result<()> {
        let open = self.entries.iter().filter(|e| e.customer == id).count();
        if open > 0 && !force {
            bail!("the customer still has {open} open times; bill them first or delete with force");
        }
        if self.running.as_ref().is_some_and(|r| r.customer == id) {
            self.running = None;
        }
        self.entries.retain(|e| e.customer != id);
        if self.bills.iter().any(|b| b.customer == id) {
            // Keep the record readable: archive instead of dropping the name.
            if let Some(c) = self.customers.iter_mut().find(|c| c.id == id) {
                c.archived = true;
            }
        } else {
            self.customers.retain(|c| c.id != id);
        }
        if self.last_customer.as_deref() == Some(id) {
            self.last_customer = None;
        }
        Ok(())
    }

    /// Starts the timer for a customer. A timer that runs for someone else stops first.
    pub fn start(&mut self, customer: &str, at: i64, note: &str, source: &str) -> anyhow::Result<Option<Entry>> {
        if self.customer(customer).is_none() {
            bail!("unknown customer");
        }
        if let Some(r) = &self.running
            && r.customer == customer
        {
            return Ok(None);
        }
        let stopped = self.stop(at, None)?;
        self.running = Some(Running { customer: customer.into(), start: at, note: note.trim().into(), source: source.into() });
        self.last_customer = Some(customer.into());
        Ok(stopped)
    }

    /// Stops the timer and records its time. Shorter than a few seconds is a mistap.
    pub fn stop(&mut self, at: i64, note: Option<&str>) -> anyhow::Result<Option<Entry>> {
        let Some(r) = self.running.take() else { return Ok(None) };
        if at - r.start < 5 {
            return Ok(None);
        }
        let mut text = r.note.clone();
        if let Some(n) = note.map(str::trim).filter(|n| !n.is_empty()) {
            text = if text.is_empty() { n.to_string() } else { format!("{text}; {n}") };
        }
        let e = Entry { id: new_id("e"), customer: r.customer.clone(), start: r.start, end: at, note: text, source: r.source };
        self.entries.push(e.clone());
        self.last_customer = Some(r.customer);
        Ok(Some(e))
    }

    pub fn add_entry(&mut self, customer: &str, start: i64, end: i64, note: &str, source: &str) -> anyhow::Result<Entry> {
        if self.customer(customer).is_none() {
            bail!("unknown customer");
        }
        if end <= start {
            bail!("the end must be after the start");
        }
        if end - start > 7 * 86400 {
            bail!("one time can be at most a week long");
        }
        let e = Entry { id: new_id("e"), customer: customer.into(), start, end, note: note.trim().into(), source: source.into() };
        self.entries.push(e.clone());
        self.entries.sort_by_key(|e| e.start);
        Ok(e)
    }

    pub fn delete_entry(&mut self, id: &str) -> anyhow::Result<Entry> {
        let Some(i) = self.entries.iter().position(|e| e.id == id) else { bail!("no open time with id {id}") };
        Ok(self.entries.remove(i))
    }

    /// Bills all open times of a customer (the running timer is stopped first).
    pub fn bill(&mut self, customer: &str, rounding_min: u32, note: &str) -> anyhow::Result<Bill> {
        let Some(c) = self.customer(customer).cloned() else { bail!("unknown customer") };
        let at = now();
        if self.running.as_ref().is_some_and(|r| r.customer == customer) {
            self.stop(at, None)?;
        }
        let (mine, rest): (Vec<Entry>, Vec<Entry>) =
            std::mem::take(&mut self.entries).into_iter().partition(|e| e.customer == customer);
        self.entries = rest;
        if mine.is_empty() {
            bail!("{} has no open times", c.name);
        }
        let seconds: i64 = mine.iter().map(Entry::seconds).sum();
        let billed_seconds = round_up(seconds, rounding_min);
        let bill = Bill {
            id: new_id("b"),
            customer: customer.into(),
            at,
            seconds,
            billed_seconds,
            rounding_min,
            note: note.trim().into(),
            entries: mine,
        };
        self.bills.push(bill.clone());
        Ok(bill)
    }

    /// Puts a bill's times back on the open list.
    pub fn undo_bill(&mut self, id: &str) -> anyhow::Result<Bill> {
        let Some(i) = self.bills.iter().position(|b| b.id == id) else { bail!("no bill with id {id}") };
        let bill = self.bills.remove(i);
        if let Some(c) = self.customers.iter_mut().find(|c| c.id == bill.customer) {
            c.archived = false;
        }
        self.entries.extend(bill.entries.iter().cloned());
        self.entries.sort_by_key(|e| e.start);
        Ok(bill)
    }
}

pub fn round_up(seconds: i64, minutes: u32) -> i64 {
    if minutes == 0 || seconds <= 0 {
        return seconds.max(0);
    }
    let step = minutes as i64 * 60;
    (seconds + step - 1) / step * step
}

/// "2:05 h" style: hours and minutes.
pub fn hm(seconds: i64) -> String {
    let m = seconds.max(0) / 60;
    format!("{}:{:02} h", m / 60, m % 60)
}

/// Start of the local day that contains `t`, and of the week (Monday).
pub fn day_start(t: i64) -> i64 {
    let d = Local.timestamp_opt(t, 0).single().unwrap_or_else(Local::now).date_naive();
    local_ts(d, NaiveTime::MIN)
}

pub fn week_start(t: i64) -> i64 {
    let d = Local.timestamp_opt(t, 0).single().unwrap_or_else(Local::now).date_naive();
    let monday = d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64);
    local_ts(monday, NaiveTime::MIN)
}

fn local_ts(d: NaiveDate, t: NaiveTime) -> i64 {
    Local.from_local_datetime(&d.and_time(t)).earliest().map_or(0, |x| x.timestamp())
}

/// Reads a time a person or an AI wrote: RFC 3339, "2026-12-12 14:30", "2026-12-12T14:30",
/// "14:30" (today) or a plain unix timestamp.
pub fn parse_time(s: &str) -> anyhow::Result<i64> {
    let s = s.trim();
    if let Ok(n) = s.parse::<i64>() {
        return Ok(n);
    }
    if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
        return Ok(t.timestamp());
    }
    for f in ["%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%d.%m.%Y %H:%M"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(s, f) {
            return Local.from_local_datetime(&t).earliest().map(|x| x.timestamp()).context("time does not exist locally");
        }
    }
    if let Ok(t) = NaiveTime::parse_from_str(s, "%H:%M") {
        return Ok(local_ts(Local::now().date_naive(), t));
    }
    bail!("cannot read the time \"{s}\" (use 2026-12-12 14:30, 14:30 or RFC 3339)")
}

pub fn local_text(t: i64) -> String {
    Local.timestamp_opt(t, 0).single().map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

// ------------------------------------------------------------------ icons --

const ICON_SOURCE: &str = include_str!("../../firmware/src/time_icons.inc");

/// One drawing step of an icon, in a 100 x 100 box.
#[derive(Debug, Clone, PartialEq)]
pub struct IconCmd {
    pub op: char,
    pub v: Vec<f32>,
}

pub struct Icon {
    pub name: &'static str,
    pub cmds: Vec<IconCmd>,
}

fn icon_lines() -> impl Iterator<Item = (&'static str, &'static str)> {
    let body = ICON_SOURCE.trim().trim_start_matches("R\"RBICONS(").trim_end_matches(")RBICONS\"");
    body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| {
        let (name, cmds) = l.split_once(':')?;
        Some((name.trim(), cmds.trim()))
    })
}

pub fn icons() -> &'static [Icon] {
    static ICONS: std::sync::OnceLock<Vec<Icon>> = std::sync::OnceLock::new();
    ICONS.get_or_init(|| {
        icon_lines()
            .map(|(name, cmds)| Icon {
                name,
                cmds: cmds
                    .split_whitespace()
                    .filter_map(|tok| {
                        let op = tok.chars().next()?;
                        let v = tok[op.len_utf8()..].split(',').filter_map(|n| n.parse().ok()).collect();
                        Some(IconCmd { op, v })
                    })
                    .collect(),
            })
            .collect()
    })
}

pub fn icon_names() -> Vec<&'static str> {
    icons().iter().map(|i| i.name).collect()
}

pub fn icon_index(name: &str) -> usize {
    icons().iter().position(|i| i.name == name).unwrap_or(0)
}

pub fn icon_or_default(name: &str) -> &'static str {
    icons().iter().find(|i| i.name == name.trim()).map_or("person", |i| i.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet_with(names: &[&str]) -> Sheet {
        let mut s = Sheet::default();
        for n in names {
            s.add_customer(n, "person", "").unwrap();
        }
        s
    }

    #[test]
    fn icons_parse() {
        let names = icon_names();
        assert!(names.len() >= 16, "{names:?}");
        assert_eq!(names[0], "person");
        for i in icons() {
            assert!(!i.cmds.is_empty(), "{} has no strokes", i.name);
            for c in &i.cmds {
                assert!("LTPFWOBCDA".contains(c.op), "{}: unknown op {}", i.name, c.op);
                assert!(c.v.iter().all(|v| (-1.0..=460.0).contains(v)), "{}: {:?}", i.name, c.v);
            }
        }
    }

    #[test]
    fn start_stop_bill_undo() {
        let mut s = sheet_with(&["Acme", "Beta"]);
        let a = s.customers[0].id.clone();
        let b = s.customers[1].id.clone();
        s.start(&a, 1000, "", "test").unwrap();
        // switching customers stops the first timer
        let stopped = s.start(&b, 1000 + 3600, "", "test").unwrap().unwrap();
        assert_eq!(stopped.seconds(), 3600);
        assert_eq!(s.open_seconds(&b, 1000 + 3600 + 60), 60);
        s.stop(1000 + 3600 + 1800, Some("call")).unwrap();
        assert!(s.running.is_none());
        s.add_entry(&a, 10_000, 10_000 + 600, "fix", "test").unwrap();
        assert_eq!(s.open_seconds(&a, 0), 4200);

        let bill = s.bill(&a, 15, "").unwrap();
        assert_eq!(bill.seconds, 4200);
        assert_eq!(bill.billed_seconds, 4500); // 70 min -> 75 min
        assert_eq!(s.open_seconds(&a, 0), 0);
        assert_eq!(s.open_seconds(&b, 0), 1800);
        s.undo_bill(&bill.id).unwrap();
        assert_eq!(s.open_seconds(&a, 0), 4200);
    }

    #[test]
    fn mistaps_are_not_recorded() {
        let mut s = sheet_with(&["Acme"]);
        let a = s.customers[0].id.clone();
        s.start(&a, 100, "", "display").unwrap();
        assert!(s.stop(102, None).unwrap().is_none());
        assert!(s.entries.is_empty());
    }

    #[test]
    fn find_by_name() {
        let s = sheet_with(&["Acme GmbH", "Acorn", "Beta"]);
        assert_eq!(s.find_customer("acme gmbh").unwrap().name, "Acme GmbH");
        assert_eq!(s.find_customer("Be").unwrap().name, "Beta");
        assert!(s.find_customer("Ac").is_err());
    }

    #[test]
    fn rounding() {
        assert_eq!(round_up(61, 1), 120);
        assert_eq!(round_up(900, 15), 900);
        assert_eq!(round_up(901, 15), 1800);
        assert_eq!(round_up(901, 0), 901);
        assert_eq!(hm(3 * 3600 + 5 * 60 + 59), "3:05 h");
    }

    #[test]
    fn parse_times() {
        assert_eq!(parse_time("1700000000").unwrap(), 1_700_000_000);
        assert_eq!(parse_time("2026-12-12T10:00:00+01:00").unwrap(), 1_797_066_000);
        assert!(parse_time("14:30").is_ok());
        assert!(parse_time("2026-12-12 14:30").is_ok());
        assert!(parse_time("soon").is_err());
    }
}
