// Release builds on Windows are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod buddy;
mod config;
mod costs;
mod device;
mod engine;
mod flash;
mod fuel;
mod i18n;
mod icon;
mod install;
mod ipc;
mod logging;
mod map;
mod mcp;
mod mirror;
mod paths;
mod platform;
mod providers;
mod settings_ui;
mod status;
mod theme;
mod timesheet;
mod tray;
mod update;

use std::{fs::File, time::Duration};

fn usage() -> &'static str {
    "rusty-buddy            start the tray app (installs itself on first run)\n\
     rusty-buddy --settings [--page display|tools|fuel|time|general]   open the settings window\n\
     rusty-buddy --mcp      MCP server on stdio (time tracking for Claude Code, Codex & co)\n\
     rusty-buddy --flash PORT   write the display firmware to PORT\n\
     rusty-buddy --probe    print detected tools, their usage and serial ports\n\
     rusty-buddy --costs    print the estimated API cost of the last 30 days\n\
     rusty-buddy --quit     stop the running tray app\n\
     rusty-buddy --uninstall    remove autostart, shortcuts and the installed copy\n\
     rusty-buddy --portable     run from where it is, do not install"
}

/// One tray app per user. A second launch asks the running one to show its settings.
fn single_instance(wait: bool) -> Option<File> {
    let path = paths::data_dir().join("instance.lock");
    let file = File::options().create(true).truncate(false).write(true).open(&path).ok()?;
    let tries = if wait { 60 } else { 1 };
    for _ in 0..tries {
        if file.try_lock().is_ok() {
            return Some(file);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);

    if has("--help") || has("-h") {
        println!("{}", usage());
        return;
    }
    if has("--version") {
        println!("rusty-buddy {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if has("--settings") {
        logging::init("settings");
        let page = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).cloned();
        if let Err(e) = settings_ui::run(page.as_deref()) {
            log::error!("settings window: {e:#}");
        }
        return;
    }

    if has("--mcp") {
        // stdout belongs to the protocol; logs go to mcp.log.
        logging::init("mcp");
        mcp::run();
        return;
    }

    logging::init("rusty-buddy");

    if has("--probe") {
        probe();
        return;
    }
    if has("--costs") {
        print_costs();
        return;
    }
    if has("--quit") {
        // Used by the .msi before it replaces or removes the binary.
        let _ = ipc::send(&ipc::Request::Quit);
        for _ in 0..20 {
            if let Some(lock) = single_instance(false) {
                drop(lock);
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        return;
    }
    if has("--uninstall") {
        if let Err(e) = install::uninstall() {
            log::error!("uninstall: {e:#}");
            eprintln!("uninstall failed: {e:#}");
        }
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--flash") {
        let Some(port) = args.get(i + 1) else {
            eprintln!("--flash needs a port, e.g. --flash COM5 or --flash /dev/ttyACM0");
            std::process::exit(2);
        };
        let mut last = -1i32;
        let result = flash::flash(port, &mut |p, m| {
            let pct = (p * 100.0) as i32;
            if pct != last {
                last = pct;
                println!("{m} {pct}%");
            }
        });
        match result {
            Ok(()) => println!("done"),
            Err(e) => {
                eprintln!("flashing failed: {e:#}");
                std::process::exit(1);
            }
        }
        return;
    }

    // First run from Downloads & co: install, relaunch from the installed copy.
    match install::ensure_installed() {
        Ok(Some(installed)) => {
            if std::process::Command::new(&installed).arg("--first-run").spawn().is_ok() {
                return;
            }
        }
        Ok(None) => {}
        Err(e) => log::warn!("install: {e:#}"),
    }

    let after_update = has("--after-update");
    let Some(_lock) = single_instance(after_update || has("--first-run")) else {
        log::info!("already running; asking it to open the settings");
        let _ = ipc::send(&ipc::Request::OpenSettings);
        return;
    };
    // Stale requests from before this start (e.g. a Quit aimed at an old copy).
    let _ = ipc::take();

    log::info!("Rusty Buddy {} starting ({})", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
    // First run: show the settings once so people see what got detected.
    let first_run = has("--first-run") || !paths::config_file().exists();
    tray::run(first_run);
}

fn print_costs() {
    let started = std::time::Instant::now();
    let mut tracker = costs::Tracker::new();
    tracker.pricing.refresh(&providers::http_agent());
    tracker.scan();
    let wanted: Vec<costs::Wanted> =
        providers::all().iter().map(|p| costs::Wanted { id: p.id(), name: p.name(), color: p.color() }).collect();
    let s = tracker.summary(&wanted);
    println!("scanned in {:.1?}", started.elapsed());
    println!("today ${:.2} · 7 days ${:.2} · 30 days ${:.2}", s.last(1), s.last(7), s.last(30));
    for p in &s.providers {
        println!("{}: ${:.2} (30 days)", p.name, p.last(30));
        for m in &p.models {
            println!("  {:<28} {:>14} tokens  ${:.2}", m.model, m.tokens, m.cost);
        }
    }
    if !s.estimated_models.is_empty() {
        println!("priced by family guess: {}", s.estimated_models.join(", "));
    }
    // Second scan only reads what was appended meanwhile.
    let again = std::time::Instant::now();
    tracker.scan();
    println!("rescan in {:.1?}", again.elapsed());
}

/// Diagnostics for the terminal: what is detected and what the providers report.
fn probe() {
    let lang = config::Config::load().effective_language();
    let http = providers::http_agent();
    for mut p in providers::all() {
        if !p.detect() {
            println!("{}: not installed", p.name());
            continue;
        }
        match p.fetch(&http) {
            Ok(u) => {
                println!(
                    "{} [{}] {}",
                    p.name(),
                    u.plan.unwrap_or_default(),
                    u.account.map(|_| "(account found)").unwrap_or_default()
                );
                for w in &u.windows {
                    let reset = w
                        .resets_at
                        .and_then(|r| chrono::DateTime::from_timestamp(r, 0))
                        .map(|d| d.with_timezone(&chrono::Local).format("%a %H:%M").to_string())
                        .unwrap_or_default();
                    println!(
                        "  {:<14} {:>5}  resets {reset}",
                        providers::window_label(w, lang),
                        w.used_percent.map_or("--".into(), |u| format!("{u:.0}%"))
                    );
                }
            }
            Err(e) => println!("{}: {e}", p.name()),
        }
    }
    println!("serial candidates: {:?}", device::candidate_ports(""));
    if let Ok(ports) = serialport::available_ports() {
        for p in ports {
            println!("  {} {:?}", p.port_name, p.port_type);
        }
    }
    println!("embedded firmware: {:?}", flash::embedded_version());
}
