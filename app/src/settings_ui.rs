//! Settings window (separate process, `--settings`). Reads status.json from the
//! tray app, edits config.toml (the tray app reloads it within a second) and
//! sends actions through the IPC folder.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, RichText, Stroke, pos2, vec2};

use crate::{
    buddy::{self, Face, Mood},
    config::{Config, Language},
    costs::CostSummary,
    i18n::tr,
    ipc::{self, Request},
    status::{ProviderStatus, Status},
};

mod pal {
    use eframe::egui::Color32;
    pub const BG: Color32 = Color32::from_rgb(0x1B, 0x17, 0x14);
    pub const CARD: Color32 = Color32::from_rgb(0x28, 0x21, 0x1B);
    pub const EDGE: Color32 = Color32::from_rgb(0x3B, 0x30, 0x28);
    pub const TRACK: Color32 = Color32::from_rgb(0x3A, 0x30, 0x29);
    pub const TEXT: Color32 = Color32::from_rgb(0xF4, 0xEA, 0xDF);
    pub const MUTED: Color32 = Color32::from_rgb(0xAA, 0x9B, 0x8C);
    pub const FAINT: Color32 = Color32::from_rgb(0x6B, 0x5E, 0x53);
    pub const PEACH: Color32 = Color32::from_rgb(0xF2, 0xB9, 0x8E);
    pub const AMBER: Color32 = Color32::from_rgb(0xE8, 0xB0, 0x4B);
    pub const RED: Color32 = Color32::from_rgb(0xE3, 0x6D, 0x5C);
    pub const GREEN: Color32 = Color32::from_rgb(0x8C, 0xC4, 0x9A);
    pub const BUTTON: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x40);
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Overview,
    Display,
    General,
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Main,
    Costs,
}

pub fn run(page: Option<&str>) -> anyhow::Result<()> {
    let (tab, page) = match page {
        Some("costs") => (Tab::Overview, Page::Costs),
        Some("display") => (Tab::Display, Page::Main),
        Some("general") => (Tab::General, Page::Main),
        _ => (Tab::Overview, Page::Main),
    };
    let size = 64;
    let icon = egui::IconData { rgba: crate::icon::buddy_rgba(size), width: size, height: size };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rusty Buddy")
            .with_app_id("rusty-buddy")
            .with_inner_size([580.0, 680.0])
            .with_min_inner_size([480.0, 500.0])
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };
    eframe::run_native(
        "Rusty Buddy",
        options,
        Box::new(|cc| {
            style(&cc.egui_ctx);
            let mut app = SettingsApp::new();
            app.tab = tab;
            app.page = page;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = pal::BG;
    v.window_fill = pal::BG;
    v.extreme_bg_color = pal::TRACK;
    v.faint_bg_color = pal::CARD;
    v.override_text_color = Some(pal::TEXT);
    v.selection.bg_fill = pal::BUTTON;
    v.selection.stroke = Stroke::new(1.0, pal::PEACH);
    v.hyperlink_color = pal::PEACH;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x33, 0x2A, 0x23);
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x33, 0x2A, 0x23);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x40, 0x34, 0x2B);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x40, 0x34, 0x2B);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x4A, 0x3C, 0x31);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
    });
}

struct SettingsApp {
    cfg: Config,
    saved: Config,
    changed_at: Option<Instant>,
    status: Option<Status>,
    daemon_running: bool,
    last_poll: Instant,
    tab: Tab,
    page: Page,
    cost_days: usize,
    ports: Vec<String>,
    started: Instant,
    /// Set while the tray app has been asked to start, so the hint does not flicker.
    starting_daemon: Option<Instant>,
}

impl SettingsApp {
    fn new() -> Self {
        let cfg = Config::load();
        let mut app = Self {
            saved: cfg.clone(),
            cfg,
            changed_at: None,
            status: None,
            daemon_running: false,
            last_poll: Instant::now() - Duration::from_secs(10),
            tab: Tab::Overview,
            page: Page::Main,
            cost_days: 30,
            ports: Vec::new(),
            started: Instant::now(),
            starting_daemon: None,
        };
        app.poll();
        app
    }

    fn lang(&self) -> Language {
        self.cfg.effective_language()
    }

    fn t(&self, en: &'static str) -> &'static str {
        tr(self.lang(), en)
    }

    fn time(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn poll(&mut self) {
        self.last_poll = Instant::now();
        self.status = Status::read();
        self.daemon_running = daemon_running();
        if self.daemon_running {
            self.starting_daemon = None;
        }
        self.ports = serialport::available_ports()
            .map(|p| p.into_iter().map(|p| p.port_name).filter(|n| !n.contains("/by-id/")).collect())
            .unwrap_or_default();
    }

    fn save_if_due(&mut self) {
        if self.cfg != self.saved && self.changed_at.is_none() {
            self.changed_at = Some(Instant::now());
        }
        if let Some(t) = self.changed_at
            && t.elapsed() > Duration::from_millis(350)
        {
            self.changed_at = None;
            self.cfg = self.cfg.clone().sanitized();
            match self.cfg.save() {
                Ok(()) => self.saved = self.cfg.clone(),
                Err(e) => log::warn!("saving config: {e:#}"),
            }
        }
    }
}

fn daemon_running() -> bool {
    let path = crate::paths::data_dir().join("instance.lock");
    match std::fs::File::options().create(true).truncate(false).write(true).open(path) {
        Ok(f) => match f.try_lock() {
            Ok(()) => {
                let _ = f.unlock();
                false
            }
            Err(_) => true,
        },
        Err(_) => false,
    }
}

// ---------------------------------------------------------------- helpers --

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(pal::CARD)
        .stroke(Stroke::new(1.0, pal::EDGE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, color);
}

/// A filled call-to-action button.
fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(15.0).strong().color(pal::TEXT))
            .fill(pal::BUTTON)
            .corner_radius(CornerRadius::same(10))
            .min_size(vec2(0.0, 34.0)),
    )
}

/// Known provider messages that have a translation; anything else is shown as is.
fn e_key(e: &str) -> &'static str {
    match e {
        "busy right now, trying again soon" => "busy right now, trying again soon",
        _ => "",
    }
}

fn level(used: f64, accent: Color32) -> Color32 {
    if used >= 90.0 {
        pal::RED
    } else if used >= 75.0 {
        pal::AMBER
    } else {
        accent
    }
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn duration_text(secs: i64) -> String {
    match secs {
        s if s < 60 => "<1m".into(),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86400 => format!("{}h {:02}m", s / 3600, (s % 3600) / 60),
        s => format!("{}d {}h", s / 86400, (s % 86400) / 3600),
    }
}

pub fn usd(v: f64) -> String {
    if v >= 10_000.0 {
        format!("${:.1}k", v / 1000.0)
    } else if v >= 100.0 {
        format!("${v:.0}")
    } else {
        format!("${v:.2}")
    }
}

fn tokens_text(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1}B", n as f64 / 1e9),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.0}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}

fn day_label(day: &str, lang: Language) -> String {
    match chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d") {
        Ok(d) if lang == Language::De => d.format("%d.%m.").to_string(),
        Ok(d) => d.format("%b %-d").to_string(),
        Err(_) => day.to_string(),
    }
}

// ------------------------------------------------------------------- app --

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.last_poll.elapsed() >= Duration::from_millis(700) {
            self.poll();
        }
        // The buddy animations need a steady frame rate; the window only exists while open.
        ctx.request_repaint_after(Duration::from_millis(40));

        egui::Panel::top("header")
            .frame(egui::Frame::new().fill(pal::BG).inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 8 }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mood = match &self.status {
                        Some(s) if s.device.connected => Mood::Happy,
                        _ => Mood::Neutral,
                    };
                    buddy::show(ui, 44.0, Face::idle(mood, self.time()));
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Rusty Buddy").size(20.0).strong());
                        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).color(pal::MUTED).size(12.0));
                    });
                });
                ui.add_space(6.0);
                if self.page == Page::Main {
                    ui.horizontal(|ui| {
                        for (tab, label) in [
                            (Tab::Overview, self.t("Overview")),
                            (Tab::Display, self.t("Display")),
                            (Tab::General, self.t("General")),
                        ] {
                            if ui.selectable_label(self.tab == tab, RichText::new(label).size(15.0)).clicked() {
                                self.tab = tab;
                            }
                        }
                    });
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal::BG).inner_margin(Margin::symmetric(16, 8)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match (self.page, self.tab) {
                    (Page::Costs, _) => self.costs_page(ui),
                    (Page::Main, Tab::Overview) => self.overview(ui),
                    (Page::Main, Tab::Display) => self.display(ui),
                    (Page::Main, Tab::General) => self.general(ui),
                });
            });

        self.save_if_due();
    }
}

impl SettingsApp {
    fn overview(&mut self, ui: &mut egui::Ui) {
        let t = self.time();
        if !self.daemon_running {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    dot(ui, pal::AMBER);
                    if self.starting_daemon.is_some_and(|s| s.elapsed() < Duration::from_secs(10)) {
                        ui.spinner();
                        ui.label(self.t("Starting…"));
                    } else {
                        ui.label(self.t("The tray app is not running."));
                        if ui.button(self.t("Start it")).clicked()
                            && let Ok(exe) = std::env::current_exe()
                        {
                            let _ = std::process::Command::new(exe).spawn();
                            self.starting_daemon = Some(Instant::now());
                        }
                    }
                });
            });
        }
        let Some(status) = self.status.clone() else {
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                buddy::show(ui, 90.0, Face::searching(t));
                ui.label(RichText::new(format!("{}{}", self.t("Getting ready"), buddy::dots(t))).color(pal::MUTED));
            });
            return;
        };

        if let Some(v) = &status.update.available {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    dot(ui, pal::PEACH);
                    ui.label(RichText::new(self.t("Update available")).size(16.0).strong());
                    ui.label(RichText::new(format!("v{v}")).color(pal::MUTED));
                });
                ui.horizontal(|ui| {
                    if status.update.installing {
                        ui.spinner();
                        ui.label(self.t("Installing update…"));
                    } else if primary(ui, self.t("Install update")).clicked() {
                        let _ = ipc::send(&Request::InstallUpdate);
                    }
                    if let Some(url) = &status.update.release_url
                        && ui.link(self.t("What's new")).clicked()
                    {
                        let _ = crate::engine::open_url(url);
                    }
                });
                if let Some(e) = &status.update.error {
                    ui.label(RichText::new(e).color(pal::RED).size(12.0));
                }
            });
            ui.add_space(4.0);
        }

        if !status.paired {
            self.setup_steps(ui, &status);
            ui.add_space(4.0);
        }
        self.device_card(ui, &status);
        ui.add_space(10.0);

        // Usage header with the way into the cost page.
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.t("Usage limits")).size(17.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has_costs = status.costs.as_ref().is_some_and(|c| !c.is_empty());
                let text = match status.costs.as_ref().filter(|c| !c.is_empty()) {
                    Some(c) => format!("{} · {} ›", self.t("Costs"), usd(c.last(30))),
                    None => format!("{} ›", self.t("Costs")),
                };
                let resp = ui.add_enabled(has_costs, egui::Button::new(RichText::new(text).size(13.0)));
                if resp.clicked() {
                    self.page = Page::Costs;
                }
                if !has_costs {
                    resp.on_disabled_hover_text(if status.costs.is_none() {
                        self.t("Reading your session logs…")
                    } else {
                        self.t("No sessions in the last 30 days.")
                    });
                }
            });
        });

        let visible: Vec<&ProviderStatus> = status.providers.iter().filter(|p| p.detected).collect();
        if visible.is_empty() {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    buddy::show(ui, 56.0, Face::searching(t + 0.7));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("No AI tools found yet")).size(16.0).strong());
                        ui.label(
                            RichText::new(self.t(
                                "Install Claude Code or Codex and sign in. Rusty Buddy picks them up automatically.",
                            ))
                            .color(pal::MUTED),
                        );
                    });
                });
            });
        }
        for p in visible {
            self.provider_card(ui, p);
            ui.add_space(4.0);
        }
        let missing: Vec<&str> =
            status.providers.iter().filter(|p| !p.detected).map(|p| p.name.as_str()).collect();
        if !missing.is_empty() && missing.len() < status.providers.len() {
            ui.label(
                RichText::new(format!("{}: {}", self.t("Not installed"), missing.join(", "))).color(pal::FAINT).size(12.0),
            );
        }
    }

    /// First-run guide: three steps with the current one highlighted.
    fn setup_steps(&self, ui: &mut egui::Ui, status: &Status) {
        let d = &status.device;
        let plugged = d.connected || !d.unflashed_ports.is_empty() || status.flash.active || d.permission_denied;
        let tools = status.providers.iter().any(|p| p.detected);
        let steps = [
            (self.t("Plug in the display"), plugged),
            (self.t("Install Rusty Buddy on it"), d.connected),
            (self.t("Find your AI tools"), tools),
        ];
        let current = steps.iter().position(|(_, done)| !done);
        card(ui, |ui| {
            ui.label(RichText::new(self.t("Welcome! Let's set up your buddy.")).size(17.0).strong());
            ui.label(RichText::new(self.t("Three quick steps, most of them happen by themselves.")).color(pal::MUTED));
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                for (i, (label, done)) in steps.iter().enumerate() {
                    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                    let active = current == Some(i);
                    let pulse = if active { (self.time() * 3.0).sin() as f32 * 0.5 + 0.5 } else { 0.0 };
                    let fill = if *done {
                        pal::GREEN
                    } else if active {
                        pal::PEACH.gamma_multiply(0.55 + 0.45 * pulse)
                    } else {
                        pal::TRACK
                    };
                    ui.painter().circle_filled(rect.center(), 11.0, fill);
                    if *done {
                        // Drawn by hand: the bundled fonts have no check mark glyph.
                        let c = rect.center();
                        ui.painter().add(egui::Shape::line(
                            vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5), c + vec2(5.0, -3.5)],
                            Stroke::new(2.2, pal::BG),
                        ));
                    } else {
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            (i + 1).to_string(),
                            FontId::proportional(12.0),
                            if active { pal::BG } else { pal::MUTED },
                        );
                    }
                    ui.label(RichText::new(*label).color(if *done || active { pal::TEXT } else { pal::MUTED }));
                    if i < steps.len() - 1 {
                        ui.label(RichText::new("—").color(pal::FAINT));
                    }
                }
            });
        });
    }

    fn device_card(&mut self, ui: &mut egui::Ui, status: &Status) {
        let t = self.time();
        let d = &status.device;
        let f = &status.flash;
        card(ui, |ui| {
            // ---------------------------------------------- installing firmware
            if f.active {
                let mut face = Face::idle(Mood::Happy, t);
                face.look = (t * 1.3).sin() as f32 * 0.4;
                ui.horizontal(|ui| {
                    buddy::show(ui, 64.0, face);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("Installing Rusty Buddy on your display")).size(16.0).strong());
                        ui.label(RichText::new(self.t("Keep the cable plugged in. This takes about a minute.")).color(pal::MUTED));
                    });
                });
                let shown = ui.ctx().animate_value_with_time(ui.scope_id().with("flash-progress"), f.progress, 0.4);
                ui.add(
                    egui::ProgressBar::new(shown)
                        .show_percentage()
                        .fill(pal::PEACH)
                        .desired_height(14.0)
                        .corner_radius(CornerRadius::same(7)),
                );
                ui.label(RichText::new(self.flash_step(&f.message)).color(pal::MUTED).size(12.0));
                return;
            }

            // -------------------------------------------------------- connected
            if d.connected {
                ui.horizontal(|ui| {
                    buddy::show(ui, 52.0, Face::idle(if status.display_on { Mood::Happy } else { Mood::Sleepy }, t));
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            dot(ui, pal::GREEN);
                            ui.label(RichText::new(self.t("Display connected")).size(16.0).strong());
                        });
                        ui.label(
                            RichText::new(format!(
                                "{} · {} {}",
                                d.port.clone().unwrap_or_default(),
                                self.t("Firmware"),
                                d.firmware.clone().unwrap_or_default()
                            ))
                            .color(pal::MUTED)
                            .size(12.0),
                        );
                    });
                });
                if let (Some(fw), Some(port)) = (&d.firmware, &d.port)
                    && crate::flash::is_outdated(fw)
                    && ui
                        .button(format!(
                            "{} → {}",
                            self.t("Update firmware"),
                            status.embedded_firmware.clone().unwrap_or_default()
                        ))
                        .clicked()
                {
                    let _ = ipc::send(&Request::FlashFirmware { port: port.clone() });
                }
                if f.finished_ok {
                    ui.label(RichText::new(self.t("All set! Your buddy is up and running.")).color(pal::GREEN));
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if status.display_on {
                        ui.label(self.t("Display is on"));
                    } else {
                        ui.label(format!(
                            "{}{}",
                            self.t("Display is off"),
                            status.display_off_reason.as_ref().map(|r| format!(" ({r})")).unwrap_or_default()
                        ));
                    }
                    let manual_off = status.display_off_reason.as_deref() == Some(self.t("turned off by you"));
                    let label = if status.display_on { self.t("Turn off") } else { self.t("Turn on") };
                    if (status.display_on || manual_off) && ui.button(label).clicked() {
                        let _ = ipc::send(&Request::SetDisplay { on: !status.display_on });
                    }
                    if ui.button("⟳").on_hover_text(self.t("Refresh now")).clicked() {
                        let _ = ipc::send(&Request::Refresh);
                    }
                });
                return;
            }

            // ------------------------------------------------ Linux permissions
            if d.permission_denied {
                ui.horizontal(|ui| {
                    buddy::show(ui, 64.0, Face::idle(Mood::Worried, t));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("One more step")).size(16.0).strong());
                        ui.label(
                            RichText::new(self.t(
                                "Linux needs your permission once before apps may talk to the display.",
                            ))
                            .color(pal::MUTED),
                        );
                    });
                });
                if primary(ui, self.t("Allow access")).clicked() {
                    let _ = ipc::send(&Request::InstallUdevRule);
                }
                ui.label(RichText::new(self.t("You will be asked for your password.")).color(pal::FAINT).size(12.0));
                return;
            }

            // ------------------------------------------- board without firmware
            if let Some(port) = d.unflashed_ports.first() {
                ui.horizontal(|ui| {
                    buddy::show(ui, 64.0, Face::cheering(t));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("Found your display!")).size(16.0).strong());
                        ui.label(
                            RichText::new(self.t("It needs the Rusty Buddy software once. One click and it's done."))
                                .color(pal::MUTED),
                        );
                    });
                });
                if let Some(e) = &f.error {
                    ui.label(RichText::new(format!("{}: {e}", self.t("That did not work"))).color(pal::RED).size(12.0));
                    ui.label(
                        RichText::new(self.t("Unplug the display, plug it back in and try again."))
                            .color(pal::MUTED)
                            .size(12.0),
                    );
                }
                ui.horizontal(|ui| {
                    let label = if f.error.is_some() { self.t("Try again") } else { self.t("Set up display") };
                    if primary(ui, label).clicked() {
                        let _ = ipc::send(&Request::FlashFirmware { port: port.clone() });
                    }
                    ui.label(RichText::new(port).color(pal::FAINT).size(12.0));
                });
                ui.label(
                    RichText::new(self.t("This replaces the demo software the board came with."))
                        .color(pal::FAINT)
                        .size(12.0),
                );
                return;
            }

            // ---------------------------------------------- just flashed, booting
            if f.finished_ok {
                ui.horizontal(|ui| {
                    buddy::show(ui, 64.0, Face::cheering(t));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("Installed! Your display is starting")).size(16.0).strong());
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(self.t("Saying hello")).color(pal::MUTED));
                        });
                    });
                });
                return;
            }

            // -------------------------------------------------------- searching
            ui.horizontal(|ui| {
                buddy::show(ui, 64.0, Face::searching(t));
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("{}{}", self.t("Looking for your display"), buddy::dots(t)))
                            .size(16.0)
                            .strong(),
                    );
                    ui.label(RichText::new(self.t("Plug it into a USB port of this PC.")).color(pal::MUTED));
                    ui.label(
                        RichText::new(self.t("Nothing happens? Try another cable, some cables only charge."))
                            .color(pal::FAINT)
                            .size(12.0),
                    );
                });
            });
            if let Some(e) = &f.error {
                ui.label(RichText::new(format!("{}: {e}", self.t("That did not work"))).color(pal::RED).size(12.0));
            }
        });
    }

    fn flash_step(&self, message: &str) -> String {
        let m = message.to_lowercase();
        if m.contains("connect") {
            self.t("Saying hello to the board…").into()
        } else if m.contains("verif") || m.contains("done") || m.contains("reset") {
            self.t("Almost there…").into()
        } else {
            self.t("Writing the firmware…").into()
        }
    }

    fn provider_card(&self, ui: &mut egui::Ui, p: &ProviderStatus) {
        let accent = rgb(p.color);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, if !p.enabled { pal::MUTED } else if p.ok || p.rate_limited { accent } else { pal::RED });
                ui.label(RichText::new(&p.name).size(17.0).strong());
                if let Some(u) = &p.usage {
                    if let Some(plan) = &u.plan {
                        ui.label(RichText::new(plan).color(pal::MUTED));
                    }
                    if let Some(acc) = &u.account {
                        ui.label(RichText::new(acc).color(pal::MUTED).size(12.0));
                    }
                }
            });
            if !p.enabled {
                ui.label(RichText::new(self.t("disabled")).color(pal::MUTED));
                return;
            }
            let now = chrono::Utc::now().timestamp();
            match &p.usage {
                Some(u) => {
                    for (i, w) in u.windows.iter().enumerate() {
                        let used = w.used_percent.unwrap_or(0.0);
                        ui.horizontal(|ui| {
                            ui.label(crate::providers::window_label(w, self.lang()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(format!("{used:.0}%")).color(level(used, pal::TEXT)).strong());
                                if let Some(r) = w.resets_at.filter(|r| *r > now) {
                                    ui.label(
                                        RichText::new(format!("{} {}", self.t("resets in"), duration_text(r - now)))
                                            .color(pal::MUTED)
                                            .size(12.0),
                                    );
                                }
                            });
                        });
                        // Bars grow into place instead of jumping.
                        let shown = ui.ctx().animate_value_with_time(
                            ui.scope_id().with(("usage-bar", &p.id, i)),
                            (used / 100.0) as f32,
                            0.7,
                        );
                        ui.add(
                            egui::ProgressBar::new(shown)
                                .desired_height(8.0)
                                .fill(level(used, accent))
                                .corner_radius(CornerRadius::same(4)),
                        );
                    }
                }
                None if p.error.is_none() => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(self.t("Reading your limits…")).color(pal::MUTED));
                    });
                }
                None => {}
            }
            if let Some(e) = &p.error {
                let color = if p.ok || p.rate_limited { pal::AMBER } else { pal::RED };
                let text = match e_key(e) {
                    "" => e.as_str(),
                    key => self.t(key),
                };
                ui.label(RichText::new(text).color(color).size(12.0));
            }
            if let Some(at) = p.updated_at {
                let age = duration_text((now - at).max(0));
                let text = if self.lang() == Language::De {
                    format!("aktualisiert vor {age}")
                } else {
                    format!("updated {age} ago")
                };
                ui.label(RichText::new(text).color(pal::FAINT).size(11.0));
            }
        });
    }

    // ------------------------------------------------------------ costs --
    fn costs_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(format!("‹ {}", self.t("Back"))).clicked() {
                self.page = Page::Main;
            }
            ui.label(RichText::new(self.t("Costs")).size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for days in [30usize, 7] {
                    let label = format!("{days} {}", self.t("days"));
                    if ui.selectable_label(self.cost_days == days, label).clicked() {
                        self.cost_days = days;
                    }
                }
            });
        });
        ui.label(
            RichText::new(self.t("What your sessions would cost at API prices")).color(pal::MUTED),
        );
        let Some(costs) = self.status.as_ref().and_then(|s| s.costs.clone()) else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(self.t("Reading your session logs…"));
            });
            return;
        };
        let lang = self.lang();

        // headline tiles
        ui.columns(3, |cols| {
            for (col, (label, n)) in
                cols.iter_mut().zip([(tr(lang, "Today"), 1usize), (tr(lang, "7 days"), 7), (tr(lang, "30 days"), 30)])
            {
                card(col, |ui| {
                    ui.label(RichText::new(label).color(pal::MUTED).size(12.0));
                    ui.label(RichText::new(usd(costs.last(n))).size(22.0).strong());
                });
            }
        });
        ui.add_space(4.0);

        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} · {} {}", self.t("Cost per day"), self.cost_days, self.t("days")))
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for p in costs.providers.iter().rev() {
                        ui.label(RichText::new(format!("{} {}", p.name, usd(p.last(self.cost_days)))).size(12.0));
                        dot(ui, rgb(p.color));
                    }
                });
            });
            cost_chart(ui, &costs, self.cost_days, lang);
        });
        ui.add_space(4.0);

        for p in &costs.providers {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    dot(ui, rgb(p.color));
                    ui.label(RichText::new(&p.name).size(16.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(usd(p.last(30))).strong());
                        ui.label(RichText::new(self.t("30 days")).color(pal::MUTED).size(12.0));
                    });
                });
                if p.models.is_empty() {
                    ui.label(RichText::new(self.t("No sessions in the last 30 days.")).color(pal::MUTED));
                    return;
                }
                egui::Grid::new(("models", &p.id)).num_columns(3).spacing([18.0, 4.0]).striped(false).show(ui, |ui| {
                    ui.label(RichText::new(self.t("Model")).color(pal::MUTED).size(12.0));
                    ui.label(RichText::new(self.t("Tokens")).color(pal::MUTED).size(12.0));
                    ui.label(RichText::new(self.t("Cost")).color(pal::MUTED).size(12.0));
                    ui.end_row();
                    for m in &p.models {
                        let estimated = costs.estimated_models.iter().any(|e| crate::costs::same_model(e, &m.model));
                        ui.label(if estimated { format!("{} *", m.model) } else { m.model.clone() });
                        ui.label(tokens_text(m.tokens));
                        ui.label(usd(m.cost));
                        ui.end_row();
                    }
                });
            });
            ui.add_space(4.0);
        }
        ui.label(
            RichText::new(self.t(
                "Estimated from the local Claude Code and Codex logs with public API list prices. With a subscription you pay a flat fee; this shows what the same usage would cost through the API.",
            ))
            .color(pal::FAINT)
            .size(11.0),
        );
        if !costs.estimated_models.is_empty() {
            ui.label(
                RichText::new(format!("* {}", self.t("No list price known yet; priced like the closest model.")))
                    .color(pal::FAINT)
                    .size(11.0),
            );
        }
    }

    // ---------------------------------------------------------- display --
    fn display(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let t = |s| tr(lang, s);
        let d = &mut self.cfg.display;
        card(ui, |ui| {
            ui.label(t("Brightness"));
            ui.add(egui::Slider::new(&mut d.brightness, 8..=255).show_value(false));
            ui.add_space(4.0);
            ui.label(t("Orientation"));
            let names = [t("Portrait"), t("Landscape"), t("Portrait (flipped)"), t("Landscape (flipped)")];
            egui::ComboBox::from_id_salt("rot").selected_text(names[(d.rotation & 3) as usize]).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut d.rotation, i as u8, *n);
                }
            });
        });
        ui.add_space(4.0);
        card(ui, |ui| {
            ui.checkbox(&mut d.follow_monitor_power, t("Turn off when the PC turns its monitors off"));
            ui.horizontal(|ui| {
                ui.label(t("Turn off after the PC went silent for"));
                ui.add(egui::DragValue::new(&mut d.idle_timeout_secs).range(15..=3600).speed(5));
                ui.label(t("seconds"));
            });
            ui.separator();
            ui.checkbox(&mut d.quiet_hours.enabled, t("Quiet hours (display off)"));
            ui.add_enabled_ui(d.quiet_hours.enabled, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t("from"));
                    ui.add(egui::TextEdit::singleline(&mut d.quiet_hours.from).desired_width(60.0));
                    ui.label(t("to"));
                    ui.add(egui::TextEdit::singleline(&mut d.quiet_hours.to).desired_width(60.0));
                });
            });
        });
        ui.add_space(4.0);
        card(ui, |ui| {
            ui.label(t("Serial port (empty = automatic)"));
            let shown = if d.port.is_empty() { t("Automatic").to_string() } else { d.port.clone() };
            egui::ComboBox::from_id_salt("port").selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut d.port, String::new(), t("Automatic"));
                for p in &self.ports {
                    ui.selectable_value(&mut d.port, p.clone(), p);
                }
            });
        });
    }

    // ---------------------------------------------------------- general --
    fn general(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let t = |s| tr(lang, s);
        card(ui, |ui| {
            ui.checkbox(&mut self.cfg.autostart, t("Start with the system"));
            ui.horizontal(|ui| {
                ui.label(t("Language"));
                let names = |l: Language| match l {
                    Language::En => "English",
                    Language::De => "Deutsch",
                };
                egui::ComboBox::from_id_salt("lang").selected_text(names(self.cfg.language)).show_ui(ui, |ui| {
                    for l in [Language::En, Language::De] {
                        ui.selectable_value(&mut self.cfg.language, l, names(l));
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(t("Check usage every"));
                let mut mins = (self.cfg.poll_interval_secs / 60).max(1);
                if ui.add(egui::DragValue::new(&mut mins).range(1..=60)).changed() {
                    self.cfg.poll_interval_secs = mins * 60;
                }
                ui.label(t("minutes"));
            });
        });
        ui.add_space(4.0);
        card(ui, |ui| {
            ui.label(RichText::new(t("Providers")).strong());
            ui.checkbox(&mut self.cfg.providers.claude, "Claude (Claude Code)");
            ui.checkbox(&mut self.cfg.providers.codex, "Codex (ChatGPT)");
        });
        ui.add_space(4.0);
        let status = self.status.clone().unwrap_or_default();
        card(ui, |ui| {
            ui.checkbox(&mut self.cfg.updates.check, t("Look for app updates automatically"));
            ui.checkbox(&mut self.cfg.updates.auto_firmware, t("Update display firmware automatically"));
            ui.horizontal(|ui| {
                ui.label(format!("{} {}", t("Version"), env!("CARGO_PKG_VERSION")));
                if status.update.checking {
                    ui.spinner();
                    ui.label(t("Checking…"));
                } else if ui.button(t("Check for updates")).clicked() {
                    let _ = ipc::send(&Request::CheckUpdate);
                }
            });
            if let Some(v) = &status.update.available {
                ui.label(RichText::new(format!("{} · v{v}", t("Update available"))).color(pal::PEACH));
            } else if status.update.last_check.is_some() && status.update.error.is_none() {
                ui.label(RichText::new(t("You are up to date.")).color(pal::GREEN).size(12.0));
            }
            if let Some(e) = &status.update.error {
                ui.label(RichText::new(e).color(pal::MUTED).size(12.0));
            }
            if let Some(fw) = &status.embedded_firmware {
                ui.label(RichText::new(format!("{} {fw}", t("Firmware"))).color(pal::MUTED).size(12.0));
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(t("Open log folder")).clicked() {
                let _ = crate::engine::open_url(&crate::paths::log_dir().display().to_string());
            }
            if ui.button(t("Quit")).clicked() {
                let _ = ipc::send(&Request::Quit);
            }
            ui.hyperlink_to("GitHub", crate::update::repo_url());
        });
    }
}

/// Stacked daily bars, one colour per tool, with a hover tooltip per day.
fn cost_chart(ui: &mut egui::Ui, costs: &CostSummary, days: usize, lang: Language) {
    let n = days.min(costs.days.len());
    if n == 0 {
        return;
    }
    let start = costs.days.len() - n;
    let totals: Vec<f64> =
        (start..costs.days.len()).map(|i| costs.providers.iter().map(|p| p.daily.get(i).copied().unwrap_or(0.0)).sum()).collect();
    let max = totals.iter().copied().fold(0.0f64, f64::max);
    // Round the top of the scale to a friendly number.
    let step = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0]
        .into_iter()
        .find(|s| max <= s * 3.0)
        .unwrap_or(10_000.0);
    let top = step * 3.0;

    let height = 180.0;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    let painter = ui.painter_at(rect.expand(2.0));
    let left = 44.0;
    let plot = egui::Rect::from_min_max(pos2(rect.left() + left, rect.top() + 6.0), pos2(rect.right(), rect.bottom() - 20.0));
    let font = FontId::proportional(11.0);

    // recessive grid with dollar labels
    for k in 0..=3 {
        let v = step * k as f64;
        let y = plot.bottom() - (v / top) as f32 * plot.height();
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, pal::EDGE));
        painter.text(pos2(plot.left() - 6.0, y), Align2::RIGHT_CENTER, usd(v), font.clone(), pal::MUTED);
    }

    let slot = plot.width() / n as f32;
    let bar_w = (slot * 0.64).clamp(2.0, 26.0);
    let hover_i = response
        .hover_pos()
        .filter(|p| plot.x_range().contains(p.x))
        .map(|p| (((p.x - plot.left()) / slot) as usize).min(n - 1));

    let anim = ui.ctx().animate_value_with_time(ui.scope_id().with(("cost-chart", days)), 1.0, 0.6);
    for i in 0..n {
        let x = plot.left() + slot * (i as f32 + 0.5);
        if hover_i == Some(i) {
            painter.rect_filled(
                egui::Rect::from_center_size(pos2(x, plot.center().y), vec2(slot, plot.height())),
                CornerRadius::same(4),
                Color32::from_white_alpha(8),
            );
        }
        let mut y = plot.bottom();
        let segments: Vec<(f32, Color32)> = costs
            .providers
            .iter()
            .filter_map(|p| {
                let v = p.daily.get(start + i).copied().unwrap_or(0.0);
                (v > 0.0).then(|| ((v / top) as f32 * plot.height() * anim, rgb(p.color)))
            })
            .collect();
        for (k, (h, color)) in segments.iter().enumerate() {
            let last = k == segments.len() - 1;
            // 2px surface gap between stacked segments, rounded data end on top.
            let gap = if k > 0 { 2.0 } else { 0.0 };
            let h = (h - gap).max(1.0);
            let seg = egui::Rect::from_min_max(pos2(x - bar_w / 2.0, y - gap - h), pos2(x + bar_w / 2.0, y - gap));
            let r = if last { (bar_w / 2.0).min(4.0) as u8 } else { 0 };
            painter.rect_filled(seg, CornerRadius { nw: r, ne: r, sw: 0, se: 0 }, *color);
            y = seg.top();
        }
    }

    // x labels: first, middle, today
    for (i, align) in [(0usize, Align2::LEFT_TOP), (n / 2, Align2::CENTER_TOP), (n - 1, Align2::RIGHT_TOP)] {
        let x = plot.left() + slot * (i as f32 + 0.5);
        let x = match align {
            Align2::LEFT_TOP => x - slot / 2.0,
            Align2::RIGHT_TOP => x + slot / 2.0,
            _ => x,
        };
        let text = if i == n - 1 { tr(lang, "Today").to_string() } else { day_label(&costs.days[start + i], lang) };
        painter.text(pos2(x, plot.bottom() + 5.0), align, text, font.clone(), pal::MUTED);
    }

    // tooltip
    if let (Some(i), Some(pointer)) = (hover_i, response.hover_pos()) {
        let tip = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("cost-tip")));
        let mut lines: Vec<(String, Option<Color32>)> = vec![(day_label(&costs.days[start + i], lang), None)];
        for p in &costs.providers {
            let v = p.daily.get(start + i).copied().unwrap_or(0.0);
            lines.push((format!("{}  {}", p.name, usd(v)), Some(rgb(p.color))));
        }
        lines.push((format!("{}  {}", tr(lang, "Total"), usd(totals[i])), None));
        let w = 150.0;
        let h = 10.0 + lines.len() as f32 * 17.0;
        let mut at = pointer + vec2(14.0, -h / 2.0);
        if at.x + w > ui.ctx().content_rect().right() - 4.0 {
            at.x = pointer.x - w - 14.0;
        }
        let bg = egui::Rect::from_min_size(at, vec2(w, h));
        tip.rect(bg, CornerRadius::same(8), pal::BG, Stroke::new(1.0, pal::EDGE), egui::StrokeKind::Inside);
        for (k, (text, color)) in lines.iter().enumerate() {
            let y = bg.top() + 6.0 + k as f32 * 17.0;
            let mut x = bg.left() + 10.0;
            if let Some(c) = color {
                tip.circle_filled(pos2(x + 4.0, y + 8.0), 4.0, *c);
                x += 14.0;
            }
            tip.text(pos2(x, y), Align2::LEFT_TOP, text, FontId::proportional(12.0), pal::TEXT);
        }
    }
}
