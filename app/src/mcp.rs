//! MCP server (`rusty-buddy --mcp`): lets Claude Code, Codex and other MCP clients
//! read and run the time tracking, and read what the display shows (usage limits,
//! costs, fuel prices).
//!
//! Model Context Protocol over stdio: one JSON-RPC 2.0 message per line on stdin,
//! answers on stdout. Nothing else may go to stdout; logs go to the log file.
//! Changes land in timesheet.json; the tray app picks them up within a second and
//! updates the display.

use std::io::{BufRead, Write};

use anyhow::{Context, bail};
use serde_json::{Value, json};

use crate::{
    config::Config,
    timesheet::{self, Bill, Customer, Entry, Sheet},
};

const PROTOCOL: &str = "2025-06-18";
const NAME: &str = "rusty-buddy";

pub fn run() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(batch)) => {
                let answers: Vec<Value> = batch.iter().filter_map(handle).collect();
                (!answers.is_empty()).then_some(Value::Array(answers))
            }
            Ok(msg) => handle(&msg),
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {e}")}})),
        };
        if let Some(r) = reply {
            let mut bytes = serde_json::to_vec(&r).unwrap_or_default();
            bytes.push(b'\n');
            if out.write_all(&bytes).and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

/// Answers one message; notifications (no id) get none.
fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg["method"].as_str().unwrap_or("");
    let result: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": NAME, "title": "Rusty Buddy", "version": env!("CARGO_PKG_VERSION")},
            "instructions": INSTRUCTIONS,
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
            log::info!("mcp tool {name}");
            Ok(match call(name, &args) {
                Ok(v) => json!({
                    "content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}],
                    "structuredContent": if v.is_object() { v.clone() } else { json!({"result": v}) },
                    "isError": false,
                }),
                Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
            })
        }
        m if m.starts_with("notifications/") => return None,
        "resources/list" => Ok(json!({"resources": []})),
        "prompts/list" => Ok(json!({"prompts": []})),
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    let id = id?;
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err((code, message)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
    })
}

const INSTRUCTIONS: &str = "Rusty Buddy is a desk display with a time tracker. Customers are referred to by \
id or name. Times are local; write them as '2026-12-12 14:30', '14:30' (today) or RFC 3339. \
Billing (time_bill) takes all open times of a customer off the open list into a bill; time_undo_bill \
puts them back. The display shows changes within a second.";

fn tools() -> Value {
    let customer = json!({"type": "string", "description": "Customer id or name"});
    let icon = json!({"type": "string", "enum": timesheet::icon_names(), "description": "Hand-drawn icon shown on the display"});
    let t = |name: &str, title: &str, desc: &str, props: Value, required: &[&str], read_only: bool| {
        json!({
            "name": name,
            "title": title,
            "description": desc,
            "inputSchema": {"type": "object", "properties": props, "required": required},
            "annotations": {"readOnlyHint": read_only, "destructiveHint": false, "openWorldHint": false},
        })
    };
    json!([
        t("time_status", "Timer status", "What runs right now, and today's and this week's tracked time per customer.", json!({}), &[], true),
        t("time_list_customers", "List customers", "All customers with their open (unbilled) time, today's time and last bill.",
          json!({"include_archived": {"type": "boolean"}}), &[], true),
        t("time_create_customer", "Create customer", "Adds a customer.",
          json!({"name": {"type": "string"}, "icon": icon, "note": {"type": "string"}}), &["name"], false),
        t("time_update_customer", "Update customer", "Changes a customer's name, icon, note or archived flag.",
          json!({"customer": customer, "name": {"type": "string"}, "icon": icon, "note": {"type": "string"}, "archived": {"type": "boolean"}}),
          &["customer"], false),
        t("time_delete_customer", "Delete customer", "Removes a customer. Refuses while it has open times unless force is true (they are dropped then). Customers with bills are archived instead.",
          json!({"customer": customer, "force": {"type": "boolean"}}), &["customer"], false),
        t("time_start", "Start timer", "Starts the timer for a customer. A timer running for another customer is stopped and recorded first.",
          json!({"customer": customer, "note": {"type": "string", "description": "What the time is for"}}), &["customer"], false),
        t("time_stop", "Stop timer", "Stops the running timer and records the time.",
          json!({"note": {"type": "string", "description": "Added to the recorded time's note"}}), &[], false),
        t("time_list_entries", "List times", "Recorded times, newest first. Open times by default; include_billed adds those in bills.",
          json!({"customer": customer, "from": {"type": "string"}, "to": {"type": "string"}, "include_billed": {"type": "boolean"}, "limit": {"type": "integer"}}),
          &[], true),
        t("time_add_entry", "Add time", "Records a time afterwards: start plus end, or start plus minutes.",
          json!({"customer": customer, "start": {"type": "string"}, "end": {"type": "string"}, "minutes": {"type": "number"}, "note": {"type": "string"}}),
          &["customer", "start"], false),
        t("time_update_entry", "Change time", "Changes an open time's start, end, note or customer.",
          json!({"entry": {"type": "string"}, "customer": customer, "start": {"type": "string"}, "end": {"type": "string"}, "note": {"type": "string"}}),
          &["entry"], false),
        t("time_delete_entry", "Delete time", "Deletes an open time.", json!({"entry": {"type": "string"}}), &["entry"], false),
        t("time_bill", "Bill customer", "Bills a customer: all open times go into a bill (rounded up as set in the app) and the open time starts from zero.",
          json!({"customer": customer, "note": {"type": "string", "description": "e.g. the invoice number"}}), &["customer"], false),
        t("time_undo_bill", "Undo bill", "Puts a bill's times back on the open list.", json!({"bill": {"type": "string"}}), &["bill"], false),
        t("time_list_bills", "List bills", "Bills, newest first, with their times.",
          json!({"customer": customer, "limit": {"type": "integer"}}), &[], true),
        t("rusty_buddy_status", "Display status", "What the Rusty Buddy display shows: Claude Code / Codex usage limits, estimated API costs and fuel prices.",
          json!({}), &[], true),
    ])
}

// ------------------------------------------------------------------- calls --

fn s<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty())
}

fn need<'a>(args: &'a Value, key: &str) -> anyhow::Result<&'a str> {
    s(args, key).with_context(|| format!("\"{key}\" is missing"))
}

fn call(name: &str, args: &Value) -> anyhow::Result<Value> {
    let cfg = Config::load();
    let ctx = Ctx { cfg: &cfg, now: timesheet::now() };
    match name {
        "time_status" => {
            let sheet = Sheet::load();
            Ok(ctx.status(&sheet))
        }
        "time_list_customers" => {
            let sheet = Sheet::load();
            let all = args["include_archived"].as_bool().unwrap_or(false);
            let list: Vec<Value> = sheet.customers.iter().filter(|c| all || !c.archived).map(|c| ctx.customer(&sheet, c)).collect();
            Ok(json!({"customers": list}))
        }
        "time_create_customer" => {
            let name = need(args, "name")?;
            let c = Sheet::update(|sh| {
                sh.add_customer(name, s(args, "icon").unwrap_or("person"), s(args, "note").unwrap_or(""))
            })?;
            Ok(json!({"created": ctx.customer(&Sheet::load(), &c)}))
        }
        "time_update_customer" => {
            let key = need(args, "customer")?;
            let id = Sheet::update(|sh| {
                let id = sh.find_customer(key)?.id.clone();
                if let Some(n) = s(args, "name")
                    && sh.customers.iter().any(|c| c.id != id && c.name.eq_ignore_ascii_case(n))
                {
                    bail!("there is already a customer \"{n}\"");
                }
                let c = sh.customers.iter_mut().find(|c| c.id == id).context("customer vanished")?;
                if let Some(n) = s(args, "name") {
                    c.name = n.to_string();
                }
                if let Some(i) = s(args, "icon") {
                    c.icon = timesheet::icon_or_default(i).to_string();
                }
                if let Some(n) = args.get("note").and_then(Value::as_str) {
                    c.note = n.trim().to_string();
                }
                if let Some(a) = args["archived"].as_bool() {
                    c.archived = a;
                }
                Ok(id)
            })?;
            let sheet = Sheet::load();
            Ok(json!({"updated": sheet.customer(&id).map(|c| ctx.customer(&sheet, c))}))
        }
        "time_delete_customer" => {
            let key = need(args, "customer")?;
            let force = args["force"].as_bool().unwrap_or(false);
            let name = Sheet::update(|sh| {
                let c = sh.find_customer(key)?.clone();
                sh.delete_customer(&c.id, force)?;
                Ok(c.name)
            })?;
            Ok(json!({"deleted": name}))
        }
        "time_start" => {
            let key = need(args, "customer")?;
            let note = s(args, "note").unwrap_or("");
            let stopped = Sheet::update(|sh| {
                let id = sh.find_customer(key)?.id.clone();
                sh.start(&id, ctx.now, note, "mcp")
            })?;
            let sheet = Sheet::load();
            Ok(json!({"stopped_before": stopped.map(|e| ctx.entry(&sheet, &e)), "status": ctx.status(&sheet)}))
        }
        "time_stop" => {
            let e = Sheet::update(|sh| sh.stop(ctx.now, s(args, "note")))?;
            let sheet = Sheet::load();
            Ok(json!({"recorded": e.map(|e| ctx.entry(&sheet, &e)), "status": ctx.status(&sheet)}))
        }
        "time_list_entries" => {
            let sheet = Sheet::load();
            let customer = s(args, "customer").map(|k| sheet.find_customer(k).map(|c| c.id.clone())).transpose()?;
            let from = s(args, "from").map(timesheet::parse_time).transpose()?;
            let to = s(args, "to").map(timesheet::parse_time).transpose()?;
            let mut list: Vec<(&Entry, Option<&Bill>)> = sheet.entries.iter().map(|e| (e, None)).collect();
            if args["include_billed"].as_bool().unwrap_or(false) {
                list.extend(sheet.bills.iter().flat_map(|b| b.entries.iter().map(move |e| (e, Some(b)))));
            }
            list.retain(|(e, _)| {
                customer.as_ref().is_none_or(|c| *c == e.customer)
                    && from.is_none_or(|f| e.end > f)
                    && to.is_none_or(|t| e.start < t)
            });
            list.sort_by_key(|(e, _)| std::cmp::Reverse(e.start));
            let limit = args["limit"].as_u64().unwrap_or(100) as usize;
            let total: i64 = list.iter().map(|(e, _)| e.seconds()).sum();
            let entries: Vec<Value> = list
                .iter()
                .take(limit)
                .map(|(e, b)| {
                    let mut v = ctx.entry(&sheet, e);
                    v["billed_in"] = json!(b.map(|b| b.id.clone()));
                    v
                })
                .collect();
            Ok(json!({"entries": entries, "count": list.len(), "total_seconds": total, "total": timesheet::hm(total)}))
        }
        "time_add_entry" => {
            let key = need(args, "customer")?;
            let start = timesheet::parse_time(need(args, "start")?)?;
            let end = match (s(args, "end"), args.get("minutes").and_then(Value::as_f64)) {
                (Some(e), _) => timesheet::parse_time(e)?,
                (None, Some(m)) => start + (m * 60.0).round() as i64,
                (None, None) => bail!("give \"end\" or \"minutes\""),
            };
            let e = Sheet::update(|sh| {
                let id = sh.find_customer(key)?.id.clone();
                sh.add_entry(&id, start, end, s(args, "note").unwrap_or(""), "mcp")
            })?;
            Ok(json!({"added": ctx.entry(&Sheet::load(), &e)}))
        }
        "time_update_entry" => {
            let id = need(args, "entry")?;
            let start = s(args, "start").map(timesheet::parse_time).transpose()?;
            let end = s(args, "end").map(timesheet::parse_time).transpose()?;
            let e = Sheet::update(|sh| {
                let customer = s(args, "customer").map(|k| sh.find_customer(k).map(|c| c.id.clone())).transpose()?;
                let e = sh.entries.iter_mut().find(|e| e.id == id).with_context(|| format!("no open time with id {id}"))?;
                if let Some(v) = start {
                    e.start = v;
                }
                if let Some(v) = end {
                    e.end = v;
                }
                if let Some(c) = customer {
                    e.customer = c;
                }
                if let Some(n) = args.get("note").and_then(Value::as_str) {
                    e.note = n.trim().to_string();
                }
                if e.end <= e.start {
                    bail!("the end must be after the start");
                }
                let e = e.clone();
                sh.entries.sort_by_key(|e| e.start);
                Ok(e)
            })?;
            Ok(json!({"updated": ctx.entry(&Sheet::load(), &e)}))
        }
        "time_delete_entry" => {
            let id = need(args, "entry")?;
            let e = Sheet::update(|sh| sh.delete_entry(id))?;
            Ok(json!({"deleted": ctx.entry(&Sheet::load(), &e)}))
        }
        "time_bill" => {
            let key = need(args, "customer")?;
            let bill = Sheet::update(|sh| {
                let id = sh.find_customer(key)?.id.clone();
                sh.bill(&id, cfg.time.rounding_min, s(args, "note").unwrap_or(""))
            })?;
            Ok(json!({"bill": ctx.bill(&Sheet::load(), &bill, true)}))
        }
        "time_undo_bill" => {
            let id = need(args, "bill")?;
            let bill = Sheet::update(|sh| sh.undo_bill(id))?;
            Ok(json!({"undone": ctx.bill(&Sheet::load(), &bill, false)}))
        }
        "time_list_bills" => {
            let sheet = Sheet::load();
            let customer = s(args, "customer").map(|k| sheet.find_customer(k).map(|c| c.id.clone())).transpose()?;
            let limit = args["limit"].as_u64().unwrap_or(20) as usize;
            let bills: Vec<Value> = sheet
                .bills
                .iter()
                .rev()
                .filter(|b| customer.as_ref().is_none_or(|c| *c == b.customer))
                .take(limit)
                .map(|b| ctx.bill(&sheet, b, true))
                .collect();
            Ok(json!({"bills": bills}))
        }
        "rusty_buddy_status" => Ok(display_status()),
        _ => bail!("unknown tool {name}"),
    }
}

struct Ctx<'a> {
    cfg: &'a Config,
    now: i64,
}

impl Ctx<'_> {
    fn name(&self, sheet: &Sheet, id: &str) -> String {
        sheet.customer(id).map_or_else(|| id.to_string(), |c| c.name.clone())
    }

    fn customer(&self, sheet: &Sheet, c: &Customer) -> Value {
        let open = sheet.open_seconds(&c.id, self.now);
        let today = sheet.seconds_between(Some(&c.id), timesheet::day_start(self.now), i64::MAX, self.now);
        json!({
            "id": c.id,
            "name": c.name,
            "icon": c.icon,
            "note": c.note,
            "archived": c.archived,
            "running": sheet.running.as_ref().is_some_and(|r| r.customer == c.id),
            "open_seconds": open,
            "open": timesheet::hm(open),
            "open_entries": sheet.entries.iter().filter(|e| e.customer == c.id).count(),
            "open_billed_would_be": timesheet::hm(timesheet::round_up(open, self.cfg.time.rounding_min)),
            "today_seconds": today,
            "last_bill": sheet.last_bill(&c.id).map(|b| self.bill(sheet, b, false)),
        })
    }

    fn entry(&self, sheet: &Sheet, e: &Entry) -> Value {
        json!({
            "id": e.id,
            "customer": self.name(sheet, &e.customer),
            "customer_id": e.customer,
            "start": timesheet::local_text(e.start),
            "end": timesheet::local_text(e.end),
            "seconds": e.seconds(),
            "duration": timesheet::hm(e.seconds()),
            "note": e.note,
            "source": e.source,
        })
    }

    fn bill(&self, sheet: &Sheet, b: &Bill, with_entries: bool) -> Value {
        let mut v = json!({
            "id": b.id,
            "customer": self.name(sheet, &b.customer),
            "billed_at": timesheet::local_text(b.at),
            "recorded": timesheet::hm(b.seconds),
            "billed": timesheet::hm(b.billed_seconds),
            "billed_seconds": b.billed_seconds,
            "rounded_up_to_minutes": b.rounding_min,
            "note": b.note,
            "entry_count": b.entries.len(),
        });
        if with_entries {
            v["entries"] = json!(b.entries.iter().map(|e| self.entry(sheet, e)).collect::<Vec<_>>());
        }
        v
    }

    fn status(&self, sheet: &Sheet) -> Value {
        let day = timesheet::day_start(self.now);
        let week = timesheet::week_start(self.now);
        let per: Vec<Value> = sheet
            .active_customers()
            .filter_map(|c| {
                let today = sheet.seconds_between(Some(&c.id), day, i64::MAX, self.now);
                let w = sheet.seconds_between(Some(&c.id), week, i64::MAX, self.now);
                (w > 0).then(|| json!({"customer": c.name, "today": timesheet::hm(today), "week": timesheet::hm(w)}))
            })
            .collect();
        json!({
            "running": sheet.running.as_ref().map(|r| json!({
                "customer": self.name(sheet, &r.customer),
                "customer_id": r.customer,
                "since": timesheet::local_text(r.start),
                "elapsed": timesheet::hm(self.now - r.start),
                "elapsed_seconds": self.now - r.start,
                "note": r.note,
            })),
            "today": timesheet::hm(sheet.seconds_between(None, day, i64::MAX, self.now)),
            "this_week": timesheet::hm(sheet.seconds_between(None, week, i64::MAX, self.now)),
            "per_customer": per,
        })
    }
}

/// The tray app's last published status, trimmed to what a person would read off the display.
fn display_status() -> Value {
    let Some(st) = crate::status::Status::read() else {
        return json!({"error": "the Rusty Buddy tray app has not written a status yet (is it running?)"});
    };
    let lang = Config::load().effective_language();
    let usage: Vec<Value> = st
        .providers
        .iter()
        .filter(|p| p.detected && p.enabled)
        .map(|p| {
            json!({
                "tool": p.name,
                "plan": p.usage.as_ref().and_then(|u| u.plan.clone()),
                "limits": p.usage.as_ref().map(|u| u.windows.iter().map(|w| json!({
                    "window": crate::providers::window_label(w, lang),
                    "used_percent": w.used_percent.map(|v| v.round()),
                    "resets_at": w.resets_at.map(timesheet::local_text),
                })).collect::<Vec<_>>()),
                "error": p.error,
            })
        })
        .collect();
    let costs = st.costs.as_ref().filter(|c| !c.is_empty()).map(|c| {
        json!({
            "note": "what the same usage would cost through the API, in USD",
            "today": (c.last(1) * 100.0).round() / 100.0,
            "last_7_days": (c.last(7) * 100.0).round() / 100.0,
            "last_30_days": (c.last(30) * 100.0).round() / 100.0,
        })
    });
    json!({
        "display_connected": st.device.connected,
        "usage": usage,
        "costs": costs,
        "fuel": {"active": st.fuel.active, "stations": st.fuel.stations, "error": st.fuel.error},
    })
}

// ---------------------------------------------------------- registration --
// One click in the settings window adds this server to Claude Code and Codex.

/// The command MCP clients should start.
pub fn command() -> String {
    // The AppImage itself, not its temporary mount.
    crate::install::launch_path().display().to_string()
}

fn codex_config() -> std::path::PathBuf {
    std::env::var_os("CODEX_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".codex")).join("config.toml")
}

pub fn codex_registered() -> bool {
    std::fs::read_to_string(codex_config()).is_ok_and(|t| t.contains("[mcp_servers.rusty-buddy]"))
}

/// Adds the server to `~/.codex/config.toml` (appended, the rest stays as it is).
pub fn register_codex() -> anyhow::Result<()> {
    let path = codex_config();
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.contains("[mcp_servers.rusty-buddy]") {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    let cmd = toml::Value::String(command()).to_string();
    text.push_str(&format!("\n[mcp_servers.rusty-buddy]\ncommand = {cmd}\nargs = [\"--mcp\"]\n"));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::paths::write_atomic(&path, text.as_bytes())?;
    Ok(())
}

fn claude_json() -> std::path::PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(|d| std::path::PathBuf::from(d).join(".claude.json"))
        .unwrap_or_else(|| crate::paths::home().join(".claude.json"))
}

pub fn claude_registered() -> bool {
    std::fs::read(claude_json())
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|v| v["mcpServers"].get(NAME).is_some())
}

/// Runs `claude mcp add --scope user rusty-buddy -- <exe> --mcp`, so Claude Code writes its own config.
pub fn register_claude() -> anyhow::Result<()> {
    let claude = which::which("claude").context("Claude Code (the claude command) was not found")?;
    let mut cmd = crate::providers::hidden_command(&claude);
    cmd.args(["mcp", "add", "--scope", "user", NAME, "--"]).arg(command()).arg("--mcp");
    let out = cmd.output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if !err.contains("already exists") {
            bail!("claude mcp add failed: {}", err.trim());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_and_tool_list() {
        let init = handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}})).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        let list = handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        assert!(tools.iter().any(|t| t["name"] == "time_start"));
        for t in tools {
            assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        }
        let unknown = handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "nope"})).unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
    }
}
