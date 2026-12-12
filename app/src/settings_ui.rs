//! Settings window (separate process, `--settings`). Reads status.json from the
//! tray app, edits config.toml (the tray app reloads it within a second) and
//! sends actions through the IPC folder.
//!
//! The window only holds settings and the state of the display; usage and costs
//! live on the display itself. It comes in a dark (black) and a light look and
//! borrows the display's hand-drawn style: hatched fills with a bright edge.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, pos2, vec2,
};

use crate::{
    buddy::{self, Face, Mood},
    config::{Config, Gauges, Language, Petrol, Theme},
    fuel::{self, Place},
    i18n::tr,
    ipc::{self, Request},
    status::{ProviderStatus, Status},
};

// ---------------------------------------------------------------- palette --

#[derive(Clone, Copy)]
struct Pal {
    bg: Color32,
    card: Color32,
    edge: Color32,
    track: Color32,
    widget: Color32,
    widget_hover: Color32,
    text: Color32,
    muted: Color32,
    faint: Color32,
    accent: Color32,
    on_accent: Color32,
    amber: Color32,
    red: Color32,
    green: Color32,
    light: bool,
}

const DARK: Pal = Pal {
    bg: Color32::from_rgb(0x00, 0x00, 0x00),
    card: Color32::from_rgb(0x0F, 0x0F, 0x0F),
    edge: Color32::from_rgb(0x24, 0x24, 0x24),
    track: Color32::from_rgb(0x1A, 0x1A, 0x1A),
    widget: Color32::from_rgb(0x18, 0x18, 0x18),
    widget_hover: Color32::from_rgb(0x26, 0x26, 0x26),
    text: Color32::from_rgb(0xF2, 0xF2, 0xF2),
    muted: Color32::from_rgb(0x9C, 0x9C, 0x9C),
    faint: Color32::from_rgb(0x60, 0x60, 0x60),
    accent: Color32::from_rgb(0xF2, 0xB9, 0x8E),
    on_accent: Color32::from_rgb(0x1A, 0x10, 0x09),
    amber: Color32::from_rgb(0xE8, 0xB0, 0x4B),
    red: Color32::from_rgb(0xE3, 0x6D, 0x5C),
    green: Color32::from_rgb(0x8C, 0xC4, 0x9A),
    light: false,
};

const LIGHT: Pal = Pal {
    bg: Color32::from_rgb(0xF5, 0xF5, 0xF3),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    edge: Color32::from_rgb(0xE0, 0xDF, 0xDB),
    track: Color32::from_rgb(0xEC, 0xEB, 0xE7),
    widget: Color32::from_rgb(0xF1, 0xF0, 0xED),
    widget_hover: Color32::from_rgb(0xE5, 0xE4, 0xE0),
    text: Color32::from_rgb(0x16, 0x16, 0x16),
    muted: Color32::from_rgb(0x65, 0x64, 0x5F),
    faint: Color32::from_rgb(0x9E, 0x9D, 0x97),
    accent: Color32::from_rgb(0xD0, 0x74, 0x3C),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    amber: Color32::from_rgb(0xB0, 0x75, 0x10),
    red: Color32::from_rgb(0xC4, 0x42, 0x2E),
    green: Color32::from_rgb(0x2E, 0x8B, 0x57),
    light: true,
};

/// Which palette the current frame uses; set at the start of every frame.
static LIGHT_MODE: AtomicBool = AtomicBool::new(false);

fn pal() -> &'static Pal {
    if LIGHT_MODE.load(Ordering::Relaxed) { &LIGHT } else { &DARK }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// The bright edge on top of a drawn bar: lighter on black, darker on white.
fn edge_of(c: Color32) -> Color32 {
    if pal().light { mix(c, Color32::BLACK, 0.25) } else { mix(c, Color32::WHITE, 0.4) }
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// -------------------------------------------------------------- tabs etc. --

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Display,
    Tools,
    Fuel,
    General,
}

pub fn run(page: Option<&str>) -> anyhow::Result<()> {
    let tab = match page {
        Some("general") => Tab::General,
        Some("tools") => Tab::Tools,
        Some("fuel") => Tab::Fuel,
        _ => Tab::Display,
    };
    let size = 64;
    let icon = egui::IconData { rgba: crate::icon::buddy_rgba(size), width: size, height: size };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rusty Buddy")
            .with_app_id("rusty-buddy")
            .with_inner_size([560.0, 680.0])
            .with_min_inner_size([520.0, 480.0])
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };
    eframe::run_native(
        "Rusty Buddy",
        options,
        Box::new(move |cc| {
            style(&cc.egui_ctx);
            let mut app = SettingsApp::new();
            app.tab = tab;
            apply_theme(&cc.egui_ctx, app.cfg.theme);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn apply_theme(ctx: &egui::Context, theme: Theme) {
    ctx.options_mut(|o| o.fallback_theme = egui::Theme::Dark);
    ctx.set_theme(match theme {
        Theme::System => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    });
}

fn visuals(p: &Pal) -> egui::Visuals {
    let mut v = if p.light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.edge);
    v.extreme_bg_color = p.track;
    v.faint_bg_color = p.card;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.amber;
    v.error_fg_color = p.red;
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(6);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.edge);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.weak_bg_fill = p.widget;
    v.widgets.inactive.bg_fill = p.widget;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.edge);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.weak_bg_fill = p.widget_hover;
    v.widgets.hovered.bg_fill = p.widget_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.faint);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.weak_bg_fill = p.widget_hover;
    v.widgets.active.bg_fill = p.widget_hover;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.open.weak_bg_fill = p.widget_hover;
    v.widgets.open.bg_fill = p.widget_hover;
    v
}

fn style(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(&DARK));
    ctx.set_visuals_of(egui::Theme::Light, visuals(&LIGHT));
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
    });
}

/// Windows 11 paints the title bar itself; give it the header colour so the
/// window has one continuous bar on top. Older Windows ignores the call.
#[cfg(windows)]
fn color_title_bar(frame: &eframe::Frame, p: &Pal) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute,
    };
    let Ok(handle) = frame.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    // The buddy appears in the window itself; keep the caption free of a second copy
    // (the taskbar still shows the icon).
    {
        use windows_sys::Win32::UI::Controls::{SetWindowThemeAttribute, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWICON};
        let opts = WTA_OPTIONS { dwFlags: WTNCA_NODRAWICON, dwMask: WTNCA_NODRAWICON };
        // SAFETY: valid window handle, pointer and size of a WTA_OPTIONS as documented.
        unsafe {
            SetWindowThemeAttribute(hwnd, WTA_NONCLIENT, &opts as *const WTA_OPTIONS as *const _, size_of::<WTA_OPTIONS>() as u32);
        }
    }
    let colorref = |c: Color32| c.r() as u32 | (c.g() as u32) << 8 | (c.b() as u32) << 16;
    for (attr, c) in [(DWMWA_CAPTION_COLOR, header_fill(p)), (DWMWA_BORDER_COLOR, header_fill(p)), (DWMWA_TEXT_COLOR, p.text)] {
        let value = colorref(c);
        // SAFETY: valid window handle from eframe, a 4-byte COLORREF as documented.
        unsafe {
            DwmSetWindowAttribute(hwnd, attr as u32, &value as *const u32 as *const _, 4);
        }
    }
}

#[cfg(not(windows))]
fn color_title_bar(_frame: &eframe::Frame, _p: &Pal) {}

fn header_fill(p: &Pal) -> Color32 {
    if p.light { Color32::WHITE } else { Color32::BLACK }
}

// -------------------------------------------------------------------- app --

struct SettingsApp {
    cfg: Config,
    saved: Config,
    changed_at: Option<Instant>,
    status: Option<Status>,
    daemon_running: bool,
    last_poll: Instant,
    tab: Tab,
    ports: Vec<String>,
    started: Instant,
    /// Set while the tray app has been asked to start, so the hint does not flicker.
    starting_daemon: Option<Instant>,
    /// Theme the title bar was last coloured for.
    title_bar_light: Option<bool>,
    places: PlaceSearch,
    live: LiveView,
}

/// The live bridge: what the display shows, mirrored into this window.
struct LiveView {
    on: bool,
    since: Instant,
    pinged: Option<Instant>,
    seen: Option<SystemTime>,
    texture: Option<egui::TextureHandle>,
    size: (usize, usize),
}

impl LiveView {
    fn new() -> Self {
        Self { on: false, since: Instant::now(), pinged: None, seen: None, texture: None, size: (0, 0) }
    }

    /// Keeps the bridge open and takes in new pictures. Call every frame while shown.
    fn pump(&mut self, ctx: &egui::Context) {
        if !self.on {
            self.pinged = None;
            return;
        }
        if self.pinged.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
            self.pinged = Some(Instant::now());
            let _ = ipc::send(&Request::Mirror);
        }
        let m = crate::mirror::modified();
        if m.is_some() && m != self.seen
            && let Some(pic) = crate::mirror::read()
        {
            self.seen = Some(pic.at);
            self.size = (pic.w, pic.h);
            let image = egui::ColorImage::from_rgba_unmultiplied([pic.w, pic.h], &pic.rgba);
            match &mut self.texture {
                Some(t) => t.set(image, egui::TextureOptions::NEAREST),
                None => self.texture = Some(ctx.load_texture("live-view", image, egui::TextureOptions::NEAREST)),
            }
        }
    }

    /// A picture written since the bridge was switched on.
    fn fresh(&self) -> bool {
        let since = SystemTime::now() - self.since.elapsed() - Duration::from_secs(1);
        self.texture.is_some() && self.seen.is_some_and(|t| t >= since)
    }
}

/// Answer to an address search: the query and its suggestions.
type PlaceAnswer = (String, Result<Vec<Place>, String>);

/// Address search as you type: asks Photon a moment after the last key press,
/// shows the suggestions under the field, arrows and Enter pick one.
struct PlaceSearch {
    editing: bool,
    query: String,
    typed_at: Instant,
    /// The query the shown results (or the request in flight) belong to.
    asked: String,
    in_flight: bool,
    results: Vec<Place>,
    error: bool,
    selected: usize,
    inbox: Arc<Mutex<Option<PlaceAnswer>>>,
    http: ureq::Agent,
}

impl PlaceSearch {
    fn new() -> Self {
        Self {
            editing: false,
            query: String::new(),
            typed_at: Instant::now(),
            asked: String::new(),
            in_flight: false,
            results: Vec::new(),
            error: false,
            selected: 0,
            inbox: Arc::new(Mutex::new(None)),
            http: crate::providers::http_agent(),
        }
    }

    /// Starts a search when typing paused, takes in answers. Call every frame.
    fn pump(&mut self, ctx: &egui::Context, lang: Language) {
        if let Some((query, result)) = self.inbox.lock().ok().and_then(|mut g| g.take()) {
            self.in_flight = false;
            if query == self.query.trim() {
                match result {
                    Ok(r) => {
                        self.results = r;
                        self.error = false;
                    }
                    Err(e) => {
                        log::warn!("address search: {e}");
                        self.error = true;
                    }
                }
                self.selected = 0;
            }
        }
        let q = self.query.trim().to_string();
        if q.chars().count() < 3 {
            self.results.clear();
            self.asked.clear();
            return;
        }
        if self.in_flight || q == self.asked || self.typed_at.elapsed() < Duration::from_millis(280) {
            return;
        }
        self.asked = q.clone();
        self.in_flight = true;
        let (inbox, http, ctx) = (self.inbox.clone(), self.http.clone(), ctx.clone());
        let lang = if lang == Language::De { "de" } else { "en" };
        std::thread::spawn(move || {
            let r = fuel::search_places(&http, &q, lang).map_err(|e| format!("{e:#}"));
            if let Ok(mut g) = inbox.lock() {
                *g = Some((q, r));
            }
            ctx.request_repaint();
        });
    }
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
            tab: Tab::Display,
            ports: Vec::new(),
            started: Instant::now(),
            starting_daemon: None,
            title_bar_light: None,
            places: PlaceSearch::new(),
            live: LiveView::new(),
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
            .map(|p| p.into_iter().map(|p| p.port_name).filter(|n| !n.contains("/by-id/") && !(cfg!(target_os = "macos") && n.starts_with("/dev/tty."))).collect())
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

// ---------------------------------------------------------------- drawing --

/// Diagonal hatching inside `rect`, like the bars on the display.
fn hatch(painter: &egui::Painter, rect: Rect, color: Color32, gap: f32) {
    let p = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let h = rect.height();
    let mut x = rect.left() - h;
    while x < rect.right() {
        p.line_segment([pos2(x, rect.bottom()), pos2(x + h, rect.top())], Stroke::new(1.0, color));
        x += gap;
    }
}

#[derive(Clone, Copy)]
enum Lead {
    Top,
    Right,
}

/// The display's drawn bar: tinted fill, hatching, outline and a bright leading edge.
fn sketch_fill(painter: &egui::Painter, rect: Rect, color: Color32, radius: u8, lead: Lead, strength: f32) {
    if rect.width() < 1.0 || rect.height() < 1.0 || strength <= 0.0 {
        return;
    }
    let r = CornerRadius::same(radius);
    painter.rect_filled(rect, r, color.gamma_multiply(0.16 * strength));
    let inset = (radius as f32 / 3.0).max(1.5);
    hatch(painter, rect.shrink(inset), color.gamma_multiply(0.42 * strength), 5.0);
    painter.rect_stroke(rect, r, Stroke::new(1.5, color.gamma_multiply(strength)), StrokeKind::Inside);
    let e = Stroke::new(2.5, edge_of(color).gamma_multiply(strength));
    let k = radius as f32 * 0.7;
    match lead {
        Lead::Top => painter.line_segment([pos2(rect.left() + k, rect.top() + 1.2), pos2(rect.right() - k, rect.top() + 1.2)], e),
        Lead::Right => painter.line_segment(
            [pos2(rect.right() - 1.2, rect.top() + k), pos2(rect.right() - 1.2, rect.bottom() - k)],
            e,
        ),
    };
}

fn dashed_rect(painter: &egui::Painter, rect: Rect, color: Color32) {
    let pts = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
    painter.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.2, color), 6.0, 5.0));
}

fn polar(c: Pos2, r: f32, deg: f32) -> Pos2 {
    let a = deg.to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}

/// The tool's logo as drawn on the display: Claude's spark, Codex' prompt tile.
fn paint_tool_mark(painter: &egui::Painter, rect: Rect, id: &str, color: Color32, dimmed: bool) {
    let color = if dimmed { pal().faint } else { color };
    let c = rect.center();
    let s = rect.width();
    if id.starts_with("claude") {
        const LEN: [f32; 12] = [1.0, 0.72, 0.9, 0.66, 0.96, 0.78, 1.0, 0.7, 0.88, 0.76, 0.94, 0.68];
        let r = s / 2.0;
        for (i, len) in LEN.iter().enumerate() {
            let deg = i as f32 * 30.0 + if i % 2 == 1 { 8.0 } else { 0.0 } + 270.0;
            painter.line_segment([polar(c, r / 5.0, deg), polar(c, (r - 1.0) * len, deg)], Stroke::new(2.2, color));
        }
        painter.circle_filled(c, (s / 8.0).max(2.0), color);
    } else if id.starts_with("codex") {
        painter.rect_filled(rect, CornerRadius::same((s / 3.0) as u8), color);
        let fg = pal().bg;
        let h = s * 2.0 / 9.0;
        let x = |f: f32| rect.left() + s * f;
        let st = Stroke::new(2.2, fg);
        painter.add(egui::Shape::line(vec![pos2(x(0.22), c.y - h), pos2(x(0.44), c.y), pos2(x(0.22), c.y + h)], st));
        painter.line_segment([pos2(x(0.54), c.y + h), pos2(x(0.78), c.y + h)], st);
    } else {
        painter.circle_filled(c, s / 3.0, color);
    }
}

/// The fuel app's logo, as on the display: a pump with a hatched body, a
/// window and a hose, drawn with a pen rather than built from boxes.
fn paint_pump(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = rect.width().min(rect.height());
    let o = rect.center() - vec2(s / 2.0, s / 2.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let w = (s / 16.0).max(1.5);
    let body = Rect::from_min_max(at(0.18, 0.16), at(0.62, 0.86));
    sketch_fill(painter, body, color, (s / 10.0) as u8, Lead::Top, 1.0);
    // window
    let win = Rect::from_min_max(at(0.27, 0.27), at(0.53, 0.46));
    painter.rect(win, CornerRadius::same((s / 24.0) as u8), pal().card, Stroke::new(w * 0.8, color), StrokeKind::Inside);
    // base
    painter.line_segment([at(0.10, 0.88), at(0.72, 0.88)], Stroke::new(w * 1.2, color));
    // hose: out of the top right, down the side, up into the nozzle
    let hose = vec![at(0.62, 0.30), at(0.74, 0.30), at(0.80, 0.38), at(0.80, 0.66), at(0.86, 0.72), at(0.90, 0.66), at(0.90, 0.30)];
    painter.add(egui::Shape::line(hose, Stroke::new(w, color)));
    painter.line_segment([at(0.84, 0.30), at(0.94, 0.20)], Stroke::new(w * 1.3, color));
}

/// Map pin with a hatched head, for the chosen place.
fn paint_pin(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = rect.height();
    let c = pos2(rect.center().x, rect.top() + s * 0.38);
    let r = s * 0.3;
    let tip = pos2(c.x, rect.bottom() - s * 0.06);
    let w = (s / 14.0).max(1.4);
    // sides from the circle's tangents to the tip
    let d = tip.y - c.y;
    let a = (r / d).asin();
    let left = pos2(c.x - r * a.cos(), c.y + r * a.sin());
    let right = pos2(c.x + r * a.cos(), c.y + r * a.sin());
    painter.add(egui::Shape::convex_polygon(vec![left, tip, right], color.gamma_multiply(0.25), Stroke::NONE));
    painter.circle_filled(c, r, color.gamma_multiply(0.25));
    hatch(&painter.with_clip_rect(Rect::from_center_size(c, vec2(r * 1.6, r * 1.6))), Rect::from_center_size(c, vec2(r * 2.0, r * 2.0)), color.gamma_multiply(0.6), 3.5);
    painter.circle_stroke(c, r, Stroke::new(w, color));
    painter.line_segment([left, tip], Stroke::new(w, color));
    painter.line_segment([right, tip], Stroke::new(w, color));
    painter.circle_filled(c, r * 0.32, pal().card);
    painter.circle_stroke(c, r * 0.32, Stroke::new(w * 0.8, color));
}

// ---------------------------------------------------------------- widgets --

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal();
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.edge))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A card with a dashed outline, for "nothing here yet" states (like the empty app slots on the display).
fn dashed_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let resp = egui::Frame::new().inner_margin(Margin::same(15)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    dashed_rect(ui.painter(), resp.response.rect.shrink(0.5), pal().faint);
    resp.inner
}

/// Small heading above a group of cards.
fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title.to_uppercase()).size(11.5).color(pal().muted).strong().extra_letter_spacing(0.8));
}

fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, color);
}

/// A filled call-to-action button.
fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = pal();
    ui.add(
        egui::Button::new(RichText::new(text).size(15.0).strong().color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::new(1.0, edge_of(p.accent)))
            .corner_radius(CornerRadius::same(6))
            .min_size(vec2(0.0, 34.0)),
    )
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(pal().muted).size(12.5)).wrap());
}

/// Rectangular choice chips; the chosen one gets the drawn fill. Added to the
/// current (horizontal) layout in the given order, so a right-to-left layout
/// takes them reversed.
fn chips<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) {
    let p = pal();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (v, label) in options {
            let selected = *value == *v;
            let font = FontId::proportional(14.0);
            let galley = ui.painter().layout_no_wrap(label.to_string(), font, p.text);
            let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 26.0, 30.0), Sense::click());
            let painter = ui.painter();
            let on = ui.ctx().animate_bool_with_time(resp.id, selected, 0.15);
            if on < 1.0 {
                let fill = if resp.hovered() { p.widget_hover } else { p.widget };
                painter.rect(rect, CornerRadius::same(6), fill, Stroke::new(1.0, p.edge), StrokeKind::Inside);
            }
            sketch_fill(painter, rect, p.accent, 6, Lead::Top, on);
            let color = if selected || resp.hovered() { p.text } else { p.muted };
            painter.galley(rect.center() - galley.size() / 2.0, galley, color);
            if resp.clicked() {
                *value = *v;
            }
        }
    });
}

/// On/off switch drawn like the display's bars.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let p = pal();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let painter = ui.painter();
    let stroke = if resp.hovered() { p.faint } else { p.edge };
    painter.rect(rect, CornerRadius::same(6), p.track, Stroke::new(1.0, stroke), StrokeKind::Inside);
    sketch_fill(painter, rect, p.accent, 6, Lead::Top, t);
    let k = 14.0;
    let x = egui::lerp((rect.left() + 4.0 + k / 2.0)..=(rect.right() - 4.0 - k / 2.0), t);
    let knob = Rect::from_center_size(pos2(x, rect.center().y), vec2(k, k));
    painter.rect_filled(knob, CornerRadius::same(4), mix(p.muted, p.accent, t));
    resp
}

/// Label (with an optional hint below) on the left, switch on the right.
fn toggle_row(ui: &mut egui::Ui, on: &mut bool, label: &str, sub: Option<&str>) {
    let Some(sub) = sub else {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| toggle(ui, on));
        });
        return;
    };
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 56.0).max(80.0);
        ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(label).wrap());
            hint(ui, sub);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| toggle(ui, on));
    });
}

/// Horizontal level control: a drawn bar you drag, notches on the empty part.
fn level_slider(ui: &mut egui::Ui, value: &mut u8, min: u8, max: u8) {
    let p = pal();
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 56.0).max(60.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click_and_drag());
        if let Some(pos) = resp.interact_pointer_pos()
            && (resp.dragged() || resp.clicked())
        {
            let f = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            *value = (min as f32 + f * (max - min) as f32).round() as u8;
        }
        let frac = value.saturating_sub(min) as f32 / (max - min) as f32;
        let painter = ui.painter();
        let border = if resp.hovered() || resp.dragged() { p.faint } else { p.edge };
        painter.rect(rect, CornerRadius::same(6), p.track, Stroke::new(1.0, border), StrokeKind::Inside);
        let fill_w = (rect.width() * frac).max(12.0);
        for k in 1..10 {
            let x = rect.left() + rect.width() * k as f32 / 10.0;
            if x > rect.left() + fill_w + 3.0 {
                painter.line_segment([pos2(x, rect.top() + 6.0), pos2(x, rect.top() + 10.0)], Stroke::new(1.0, p.faint));
                painter.line_segment([pos2(x, rect.bottom() - 10.0), pos2(x, rect.bottom() - 6.0)], Stroke::new(1.0, p.faint));
            }
        }
        let fill = Rect::from_min_size(rect.min, vec2(fill_w, rect.height()));
        sketch_fill(painter, fill, p.accent, 6, Lead::Right, 1.0);
        ui.label(RichText::new(format!("{:.0}%", *value as f32 / 255.0 * 100.0)).strong().color(p.text));
    });
}

/// Read-only progress in the same drawn style.
fn progress(ui: &mut egui::Ui, frac: f32) {
    let p = pal();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(rect, CornerRadius::same(6), p.track, Stroke::new(1.0, p.edge), StrokeKind::Inside);
    let fill = Rect::from_min_size(rect.min, vec2((rect.width() * frac.clamp(0.0, 1.0)).max(12.0), rect.height()));
    sketch_fill(painter, fill, p.accent, 6, Lead::Right, 1.0);
    painter.text(
        pos2(rect.right() - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{:.0}%", frac * 100.0),
        FontId::proportional(12.0),
        p.muted,
    );
}

/// Four little drawn displays; the cable shows which way round the board sits.
fn orientation_picker(ui: &mut egui::Ui, rotation: &mut u8, lang: Language) {
    let p = pal();
    let gap = 8.0;
    let w = ((ui.available_width() - gap * 3.0) / 4.0).floor();
    // Cable side per rotation, as the display firmware turns the picture.
    let names = [
        (tr(lang, "Portrait"), ""),
        (tr(lang, "Landscape"), ""),
        (tr(lang, "Portrait"), tr(lang, "flipped")),
        (tr(lang, "Landscape"), tr(lang, "flipped")),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, (name, sub)) in names.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 104.0), Sense::click());
            let selected = *rotation == i as u8;
            let painter = ui.painter();
            let t = ui.ctx().animate_bool_with_time(resp.id, selected, 0.15);
            let fill = if resp.hovered() && !selected { p.widget_hover } else { p.widget };
            painter.rect(rect, CornerRadius::same(8), fill, Stroke::new(1.0, p.edge), StrokeKind::Inside);
            if t > 0.0 {
                painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.5, p.accent.gamma_multiply(t)), StrokeKind::Inside);
            }

            let portrait = i % 2 == 0;
            let body_size = if portrait { vec2(30.0, 42.0) } else { vec2(42.0, 30.0) };
            let c = pos2(rect.center().x, rect.top() + 36.0);
            let body = Rect::from_center_size(c, body_size);
            let line = mix(p.muted, p.accent, t);
            painter.rect(body, CornerRadius::same(4), p.card, Stroke::new(1.5, line), StrokeKind::Inside);
            let screen = body.shrink(4.0);
            painter.rect_filled(screen, CornerRadius::same(2), p.track);
            sketch_fill(painter, screen, p.accent, 2, Lead::Top, t);

            // USB plug and a short cable on the side the cable leaves the board.
            let dir = match i {
                0 => vec2(0.0, -1.0),
                1 => vec2(-1.0, 0.0),
                2 => vec2(0.0, 1.0),
                _ => vec2(1.0, 0.0),
            };
            let half = body_size / 2.0;
            let side = c + vec2(dir.x * half.x, dir.y * half.y);
            let plug = Rect::from_center_size(
                side + dir * 3.0,
                if dir.x == 0.0 { vec2(10.0, 5.0) } else { vec2(5.0, 10.0) },
            );
            painter.rect_filled(plug, CornerRadius::same(1), line);
            let perp = vec2(-dir.y, dir.x);
            painter.add(egui::Shape::line(
                vec![side + dir * 5.0, side + dir * 9.0 + perp * 2.0, side + dir * 13.0 - perp * 2.0, side + dir * 16.0],
                Stroke::new(1.5, line),
            ));

            let text_color = if selected { p.text } else { p.muted };
            painter.text(pos2(rect.center().x, rect.bottom() - 24.0), Align2::CENTER_CENTER, *name, FontId::proportional(12.5), text_color);
            if !sub.is_empty() {
                painter.text(pos2(rect.center().x, rect.bottom() - 10.0), Align2::CENTER_CENTER, *sub, FontId::proportional(11.0), p.faint);
            }
            if resp.clicked() {
                *rotation = i as u8;
            }
        }
    });
}

/// Known provider messages that have a translation; anything else is shown as is.
fn e_key(e: &str) -> &'static str {
    match e {
        "busy right now, trying again soon" => "busy right now, trying again soon",
        _ => "",
    }
}

// ------------------------------------------------------------------ frame --

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.last_poll.elapsed() >= Duration::from_millis(700) {
            self.poll();
        }
        // The buddy animations need a steady frame rate; the window only exists while open.
        ctx.request_repaint_after(Duration::from_millis(40));

        let light = ctx.theme() == egui::Theme::Light;
        LIGHT_MODE.store(light, Ordering::Relaxed);
        if self.title_bar_light != Some(light) {
            self.title_bar_light = Some(light);
            color_title_bar(frame, pal());
        }
        let p = pal();

        let header = egui::Panel::top("header")
            .frame(egui::Frame::new().fill(header_fill(p)).inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 12 }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // No face here: the buddy shows up once, in the status card below.
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("Rusty Buddy").size(18.0).strong());
                        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).color(p.faint).size(11.5));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Right to left, so the tabs come in reverse order.
                        let options = [
                            (Tab::General, self.t("General")),
                            (Tab::Fuel, self.t("Fuel")),
                            (Tab::Tools, self.t("AI tools")),
                            (Tab::Display, self.t("Display")),
                        ];
                        chips(ui, &mut self.tab, &options);
                    });
                });
            });
        let header = header.response.rect;
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, ui.scope_id().with("header-line")))
            .hline(header.x_range(), header.bottom() - 0.5, Stroke::new(1.0, p.edge));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: 16, right: 16, top: 6, bottom: 12 }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.banners(ui);
                    match self.tab {
                        Tab::Display => self.display(ui),
                        Tab::Tools => self.tools(ui),
                        Tab::Fuel => self.fuel(ui),
                        Tab::General => self.general(ui),
                    }
                    ui.add_space(8.0);
                });
            });

        self.save_if_due();
    }
}

impl SettingsApp {
    /// Things that need attention whatever tab is open.
    fn banners(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        if !self.daemon_running {
            ui.add_space(8.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    dot(ui, p.amber);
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
        let Some(status) = self.status.clone() else { return };
        if let Some(v) = &status.update.available {
            ui.add_space(8.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    dot(ui, p.accent);
                    ui.label(RichText::new(self.t("Update available")).size(16.0).strong());
                    ui.label(RichText::new(format!("v{v}")).color(p.muted));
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
                    ui.label(RichText::new(e).color(p.red).size(12.0));
                }
            });
        }
    }

    // ---------------------------------------------------------- display --
    fn display(&mut self, ui: &mut egui::Ui) {
        let t = self.time();
        match self.status.clone() {
            Some(status) => {
                if !status.paired {
                    section(ui, self.t("Setup"));
                    self.setup_steps(ui, &status);
                }
                section(ui, self.t("Status"));
                self.device_card(ui, &status);
                section(ui, self.t("Live view"));
                self.live_card(ui, &status);
            }
            None => {
                section(ui, self.t("Status"));
                dashed_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        buddy::show(ui, 52.0, Face::searching(t));
                        ui.label(RichText::new(format!("{}{}", self.t("Getting ready"), buddy::dots(t))).color(pal().muted));
                    });
                });
            }
        }

        let lang = self.lang();
        let tt = |s| tr(lang, s);
        let d = &mut self.cfg.display;
        section(ui, tt("Picture"));
        card(ui, |ui| {
            ui.label(tt("Brightness"));
            level_slider(ui, &mut d.brightness, 8, 255);
            ui.add_space(6.0);
            ui.label(tt("Orientation"));
            orientation_picker(ui, &mut d.rotation, lang);
        });

        section(ui, tt("Gauges"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(tt("Gauges show"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chips(ui, &mut d.gauges, &[(Gauges::Used, tt("What's used")), (Gauges::Left, tt("What's left"))]);
                });
            });
            hint(
                ui,
                match d.gauges {
                    Gauges::Left => tt("Full when a limit is fresh, empty when nothing is left."),
                    Gauges::Used => tt("Empty when a limit is fresh, full when it is used up."),
                },
            );
        });

        section(ui, tt("Power"));
        card(ui, |ui| {
            hint(ui, tt("The display stays on while the PC is running and turns off when it shuts down or sleeps."));
            ui.add_space(2.0);
            toggle_row(ui, &mut d.follow_monitor_power, tt("Also turn off when the PC turns its monitors off"), None);
            ui.separator();
            toggle_row(ui, &mut d.quiet_hours.enabled, tt("Quiet hours (display off)"), None);
            if d.quiet_hours.enabled {
                ui.horizontal(|ui| {
                    ui.label(tt("from"));
                    ui.add(egui::TextEdit::singleline(&mut d.quiet_hours.from).desired_width(56.0));
                    ui.label(tt("to"));
                    ui.add(egui::TextEdit::singleline(&mut d.quiet_hours.to).desired_width(56.0));
                });
            }
        });

        section(ui, tt("Advanced"));
        card(ui, |ui| {
            toggle_row(
                ui,
                &mut d.touch_debug,
                tt("Touch debug"),
                Some(tt("Shows a red dot where the display senses your finger and logs every tap.")),
            );
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tt("Serial port"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let shown = if d.port.is_empty() { tt("Automatic").to_string() } else { d.port.clone() };
                    egui::ComboBox::from_id_salt("port").selected_text(shown).width(140.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.port, String::new(), tt("Automatic"));
                        for port in &self.ports {
                            ui.selectable_value(&mut d.port, port.clone(), port);
                        }
                    });
                });
            });
        });
    }

    /// The live bridge: a switch, then the display's picture; a click on it taps the display.
    fn live_card(&mut self, ui: &mut egui::Ui, status: &Status) {
        let p = pal();
        let lang = self.lang();
        let was = self.live.on;
        card(ui, |ui| {
            toggle_row(
                ui,
                &mut self.live.on,
                tr(lang, "Live bridge"),
                Some(tr(lang, "Shows here what the display shows right now. Click the picture to tap the display.")),
            );
            if self.live.on && !was {
                self.live.since = Instant::now();
            }
            self.live.pump(ui.ctx());
            if !self.live.on {
                return;
            }
            ui.add_space(8.0);
            if !status.device.connected {
                ui.horizontal(|ui| {
                    dot(ui, p.amber);
                    ui.label(RichText::new(tr(lang, "The display is not connected.")).color(p.muted));
                });
                return;
            }
            let (Some(tex), true) = (self.live.texture.clone(), self.live.fresh()) else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr(lang, "Waiting for the display…")).color(p.muted));
                });
                return;
            };
            let (w, h) = (self.live.size.0 as f32, self.live.size.1 as f32);
            // whole pixels when there is room (sharp), else fit the width
            let fit = (ui.available_width() / w).min(2.0);
            let scale = if fit >= 1.0 { fit.floor() } else { fit };
            let size = vec2(w * scale, h * scale);
            ui.vertical_centered(|ui| {
                let resp = ui.add(
                    egui::Image::new((tex.id(), size)).corner_radius(CornerRadius::same(8)).sense(Sense::click()),
                );
                let rect = resp.rect;
                ui.painter().rect_stroke(rect.expand(1.5), CornerRadius::same(9), Stroke::new(1.5, p.edge), StrokeKind::Outside);
                // "live" tag in the corner
                let pulse = 0.55 + 0.45 * (self.time() * 3.0).sin().abs() as f32;
                let tag = Rect::from_min_size(rect.left_top() + vec2(8.0, 8.0), vec2(46.0, 18.0));
                ui.painter().rect_filled(tag, CornerRadius::same(5), Color32::from_black_alpha(170));
                ui.painter().circle_filled(tag.left_center() + vec2(9.0, 0.0), 3.5, p.red.gamma_multiply(pulse));
                ui.painter().text(tag.left_center() + vec2(17.0, 0.0), Align2::LEFT_CENTER, "LIVE", FontId::proportional(11.0), Color32::WHITE);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked()
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    let x = ((pos.x - rect.left()) / scale).clamp(0.0, w - 1.0) as i32;
                    let y = ((pos.y - rect.top()) / scale).clamp(0.0, h - 1.0) as i32;
                    let _ = ipc::send(&Request::Tap { x, y });
                }
            });
        });
    }

    /// First-run guide: three steps with the current one highlighted.
    fn setup_steps(&self, ui: &mut egui::Ui, status: &Status) {
        let p = pal();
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
            hint(ui, self.t("Three quick steps, most of them happen by themselves."));
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                for (i, (label, done)) in steps.iter().enumerate() {
                    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    let active = current == Some(i);
                    let painter = ui.painter();
                    if *done {
                        painter.rect_filled(rect, CornerRadius::same(6), p.green);
                        // Drawn by hand: the bundled fonts have no check mark glyph.
                        let c = rect.center();
                        painter.add(egui::Shape::line(
                            vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5), c + vec2(5.0, -3.5)],
                            Stroke::new(2.2, p.card),
                        ));
                    } else {
                        let pulse = if active { (self.time() * 3.0).sin() as f32 * 0.5 + 0.5 } else { 0.0 };
                        painter.rect(rect, CornerRadius::same(6), p.track, Stroke::new(1.0, p.edge), StrokeKind::Inside);
                        if active {
                            sketch_fill(painter, rect, p.accent, 6, Lead::Top, 0.6 + 0.4 * pulse);
                        }
                        painter.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            (i + 1).to_string(),
                            FontId::proportional(12.0),
                            if active { p.text } else { p.muted },
                        );
                    }
                    ui.label(RichText::new(*label).color(if *done || active { p.text } else { p.muted }));
                    if i < steps.len() - 1 {
                        ui.label(RichText::new("—").color(p.faint));
                    }
                }
            });
        });
    }

    fn device_card(&mut self, ui: &mut egui::Ui, status: &Status) {
        let p = pal();
        let t = self.time();
        let d = &status.device;
        let f = &status.flash;

        // ---------------------------------------------- installing firmware
        if f.active {
            card(ui, |ui| {
                let mut face = Face::idle(Mood::Happy, t);
                face.look = (t * 1.3).sin() as f32 * 0.4;
                ui.horizontal(|ui| {
                    buddy::show(ui, 56.0, face);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("Installing Rusty Buddy on your display")).size(16.0).strong());
                        hint(ui, self.t("Keep the cable plugged in. This takes about a minute."));
                    });
                });
                let shown = ui.ctx().animate_value_with_time(ui.scope_id().with("flash-progress"), f.progress, 0.4);
                progress(ui, shown);
                ui.label(RichText::new(self.flash_step(&f.message)).color(p.muted).size(12.0));
            });
            return;
        }

        // -------------------------------------------------------- connected
        if d.connected {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    buddy::show(ui, 48.0, Face::idle(if status.display_on { Mood::Happy } else { Mood::Sleepy }, t));
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            dot(ui, p.green);
                            ui.label(RichText::new(self.t("Display connected")).size(16.0).strong());
                        });
                        ui.label(
                            RichText::new(format!(
                                "{} · {} {}",
                                d.port.clone().unwrap_or_default(),
                                self.t("Firmware"),
                                d.firmware.clone().unwrap_or_default()
                            ))
                            .color(p.muted)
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
                    ui.label(RichText::new(self.t("All set! Your buddy is up and running.")).color(p.green));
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
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(self.t("Refresh now")).on_hover_text(self.t("Send fresh data to the display")).clicked() {
                            let _ = ipc::send(&Request::Refresh);
                        }
                        let manual_off = status.display_off_reason.as_deref() == Some(self.t("turned off by you"));
                        let label = if status.display_on { self.t("Turn off") } else { self.t("Turn on") };
                        if (status.display_on || manual_off) && ui.button(label).clicked() {
                            let _ = ipc::send(&Request::SetDisplay { on: !status.display_on });
                        }
                    });
                });
            });
            return;
        }

        // ------------------------------------------------ Linux permissions
        if d.permission_denied {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    buddy::show(ui, 56.0, Face::idle(Mood::Worried, t));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("One more step")).size(16.0).strong());
                        hint(ui, self.t("Linux needs your permission once before apps may talk to the display."));
                    });
                });
                if primary(ui, self.t("Allow access")).clicked() {
                    let _ = ipc::send(&Request::InstallUdevRule);
                }
                ui.label(RichText::new(self.t("You will be asked for your password.")).color(p.faint).size(12.0));
            });
            return;
        }

        // ------------------------------------------- board without firmware
        if let Some(port) = d.unflashed_ports.first() {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    buddy::show(ui, 56.0, Face::cheering(t));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("Found your display!")).size(16.0).strong());
                        hint(ui, self.t("It needs the Rusty Buddy software once. One click and it's done."));
                    });
                });
                if let Some(e) = &f.error {
                    ui.label(RichText::new(format!("{}: {e}", self.t("That did not work"))).color(p.red).size(12.0));
                    hint(ui, self.t("Unplug the display, plug it back in and try again."));
                }
                ui.horizontal(|ui| {
                    let label = if f.error.is_some() { self.t("Try again") } else { self.t("Set up display") };
                    if primary(ui, label).clicked() {
                        let _ = ipc::send(&Request::FlashFirmware { port: port.clone() });
                    }
                    ui.label(RichText::new(port).color(p.faint).size(12.0));
                });
                ui.label(RichText::new(self.t("This replaces the demo software the board came with.")).color(p.faint).size(12.0));
            });
            return;
        }

        // ---------------------------------------------- just flashed, booting
        if f.finished_ok {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    buddy::show(ui, 56.0, Face::cheering(t));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.t("Installed! Your display is starting")).size(16.0).strong());
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(self.t("Saying hello")).color(p.muted));
                        });
                    });
                });
            });
            return;
        }

        // -------------------------------------------------------- searching
        dashed_card(ui, |ui| {
            ui.horizontal(|ui| {
                buddy::show(ui, 56.0, Face::searching(t));
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("{}{}", self.t("Looking for your display"), buddy::dots(t))).size(16.0).strong(),
                    );
                    hint(ui, self.t("Plug it into a USB port of this PC."));
                    ui.label(
                        RichText::new(self.t("Nothing happens? Try another cable, some cables only charge."))
                            .color(p.faint)
                            .size(12.0),
                    );
                });
            });
            if let Some(e) = &f.error {
                ui.label(RichText::new(format!("{}: {e}", self.t("That did not work"))).color(p.red).size(12.0));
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

    // ------------------------------------------------------------ tools --
    fn tools(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let status = self.status.clone().unwrap_or_default();
        section(ui, self.t("AI tools"));
        card(ui, |ui| {
            let tools = [
                ("claude", "Claude", "Claude Code", 0xD9_77_57u32),
                ("codex", "Codex", "Codex CLI", 0x10_A3_7Fu32),
            ];
            for (k, (id, name, product, color)) in tools.iter().enumerate() {
                if k > 0 {
                    ui.separator();
                }
                let s: Option<&ProviderStatus> = status.providers.iter().find(|s| s.id == *id);
                let enabled = match *id {
                    "claude" => &mut self.cfg.providers.claude,
                    _ => &mut self.cfg.providers.codex,
                };
                let detected = s.is_some_and(|s| s.detected);
                let color = s.map(|s| rgb(s.color)).filter(|c| *c != Color32::BLACK).unwrap_or(rgb(*color));
                let (text, status_color) = match s {
                    _ if !*enabled => (tr(lang, "Not shown on the display").to_string(), p.faint),
                    None => (format!("{product} · …"), p.faint),
                    Some(s) if !s.detected => (format!("{product} · {}", tr(lang, "Not installed")), p.faint),
                    Some(s) => match &s.error {
                        Some(e) => {
                            let e = match e_key(e) {
                                "" => e.clone(),
                                key => tr(lang, key).to_string(),
                            };
                            (e, if s.ok || s.rate_limited { p.amber } else { p.red })
                        }
                        None if s.usage.is_some() => (format!("{product} · {}", tr(lang, "Signed in")), p.green),
                        None => (format!("{product} · {}", tr(lang, "Found")), p.muted),
                    },
                };
                // Laid out by hand so the logo and the switch sit centred on the two text lines.
                let w = ui.available_width();
                let text_x = 40.0;
                let painter = ui.painter().clone();
                let name_g = painter.layout_no_wrap(name.to_string(), FontId::proportional(16.0), p.text);
                let plan_g = s
                    .and_then(|s| s.usage.as_ref())
                    .and_then(|u| u.plan.clone())
                    .map(|plan| painter.layout_no_wrap(plan, FontId::proportional(12.5), p.muted));
                let status_g = painter.layout(text, FontId::proportional(12.5), status_color, (w - text_x - 56.0).max(80.0));
                let h = name_g.size().y + 3.0 + status_g.size().y;
                let (row, _) = ui.allocate_exact_size(vec2(w, h.max(36.0)), Sense::hover());
                let mark = Rect::from_center_size(pos2(row.left() + 13.0, row.center().y), vec2(26.0, 26.0));
                paint_tool_mark(&painter, mark, id, color, !*enabled || !detected);
                let top = row.center().y - h / 2.0;
                let name_w = name_g.size().x;
                let name_h = name_g.size().y;
                painter.galley(pos2(row.left() + text_x, top), name_g, p.text);
                if let Some(g) = plan_g {
                    let y = top + name_h - g.size().y - 1.0;
                    painter.galley(pos2(row.left() + text_x + name_w + 8.0, y), g, p.muted);
                }
                painter.galley(pos2(row.left() + text_x, top + name_h + 3.0), status_g, status_color);
                let switch = Rect::from_center_size(pos2(row.right() - 20.0, row.center().y), vec2(40.0, 22.0));
                ui.put(switch, |ui: &mut egui::Ui| toggle(ui, enabled));
            }
        });
        hint(ui, self.t("Rusty Buddy uses the logins these tools already have. Turned-off tools are not asked and not shown."));

        section(ui, self.t("Checking"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.t("Check usage every"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(self.t("minutes"));
                    let mut mins = (self.cfg.poll_interval_secs / 60).max(1);
                    if ui.add(egui::DragValue::new(&mut mins).range(1..=60)).changed() {
                        self.cfg.poll_interval_secs = mins * 60;
                    }
                });
            });
        });
    }

    // ------------------------------------------------------------- fuel --
    fn fuel(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        let status = self.status.clone().unwrap_or_default().fuel;
        let place_set = self.cfg.fuel.has_place();
        if !place_set {
            self.places.editing = true;
        }

        section(ui, t("Fuel prices"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                let color = if status.active && status.error.is_none() { p.accent } else { p.faint };
                paint_pump(ui.painter(), rect, color);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let (line, color) = if !place_set {
                        (t("Pick your place below.").to_string(), p.muted)
                    } else if let Some(e) = &status.error {
                        (format!("{} ({e})", t("No prices right now")), p.amber)
                    } else if status.loading || status.updated_at.is_none() {
                        (t("Reading prices…").to_string(), p.muted)
                    } else if status.stations == 0 {
                        (t("No station within this radius.").to_string(), p.amber)
                    } else {
                        let when = status
                            .updated_at
                            .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                            .map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string())
                            .unwrap_or_default();
                        (
                            format!(
                                "{} {} {} {} · {} {when}",
                                status.stations,
                                t("stations within"),
                                self.cfg.fuel.radius_km.round(),
                                "km",
                                t("updated")
                            ),
                            p.green,
                        )
                    };
                    ui.label(RichText::new(line).color(color).strong());
                    hint(ui, t("On the display: swipe up from the bottom edge and tap Fuel. Prices update every five minutes."));
                });
            });
        });

        section(ui, t("Location"));
        card(ui, |ui| {
            if self.places.editing {
                self.place_search(ui);
            } else {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 28.0), Sense::hover());
                    paint_pin(ui.painter(), rect, p.accent);
                    ui.add(egui::Label::new(RichText::new(&self.cfg.fuel.place).size(15.0).strong()).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(t("Change")).clicked() {
                            self.places.editing = true;
                            self.places.query.clear();
                            self.places.results.clear();
                        }
                    });
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(t("Radius"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let r = &mut self.cfg.fuel.radius_km;
                    chips(ui, r, &[(15.0, "15 km"), (10.0, "10 km"), (5.0, "5 km"), (2.0, "2 km")]);
                });
            });
            ui.horizontal(|ui| {
                ui.label(t("Petrol"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chips(ui, &mut self.cfg.fuel.petrol, &[(Petrol::E10, "Super E10"), (Petrol::E5, "Super E5")]);
                });
            });
            hint(ui, t("The display shows diesel and this petrol for the stations around you."));
        });
        ui.add_space(4.0);
        hint(ui, t("No account or key needed. Germany only."));
        ui.label(RichText::new(format!("{} {}", t("Prices:"), fuel::SOURCE)).color(p.faint).size(11.5));
    }

    /// Address field with suggestions underneath, like a parcel service's form.
    fn place_search(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        let ctx = ui.ctx().clone();
        self.places.pump(&ctx, lang);
        let s = &mut self.places;

        // Arrow keys move through the suggestions while the field has focus.
        let id = ui.scope_id().with("place-query");
        let focused = ctx.memory(|m| m.has_focus(id));
        if focused && !s.results.is_empty() {
            ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    s.selected = (s.selected + 1).min(s.results.len() - 1);
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    s.selected = s.selected.saturating_sub(1);
                }
            });
        }
        let mut picked: Option<Place> = None;
        let mut cancel = false;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 28.0), Sense::hover());
            paint_pin(ui.painter(), rect, if s.query.is_empty() { p.faint } else { p.accent });
            let w = ui.available_width() - if self.cfg.fuel.has_place() { 84.0 } else { 30.0 };
            let resp = ui.add(
                egui::TextEdit::singleline(&mut s.query)
                    .id(id)
                    .hint_text(t("Street, number, town"))
                    .desired_width(w.max(120.0))
                    .margin(Margin::symmetric(8, 6)),
            );
            if resp.changed() {
                s.typed_at = Instant::now();
            }
            if !focused && s.query.is_empty() && !resp.has_focus() {
                resp.request_focus();
            }
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                picked = s.results.get(s.selected).cloned();
            }
            if s.in_flight {
                ui.spinner();
            }
            if self.cfg.fuel.has_place() && (ui.button(t("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                cancel = true;
            }
        });

        let q = s.query.trim();
        if !s.results.is_empty() {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.widget)
                .stroke(Stroke::new(1.0, p.edge))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, place) in s.results.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
                        if resp.hovered() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
                            s.selected = i;
                        }
                        let painter = ui.painter();
                        if i == s.selected {
                            sketch_fill(painter, rect, p.accent, 6, Lead::Top, 0.55);
                        }
                        let pin = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(14.0, 18.0));
                        paint_pin(painter, pin, if i == s.selected { p.accent } else { p.faint });
                        painter.text(pos2(rect.left() + 34.0, rect.top() + 13.0), Align2::LEFT_CENTER, &place.main, FontId::proportional(14.5), p.text);
                        painter.text(pos2(rect.left() + 34.0, rect.top() + 30.0), Align2::LEFT_CENTER, &place.sub, FontId::proportional(12.0), p.muted);
                        if resp.clicked() {
                            picked = Some(place.clone());
                        }
                    }
                });
            ui.label(RichText::new("© OpenStreetMap").color(p.faint).size(10.5));
        } else if s.error {
            hint(ui, t("The address search is not reachable right now."));
        } else if q.chars().count() >= 3 && !s.in_flight && s.asked == q {
            hint(ui, t("No address found. Try the street with the town."));
        } else if q.chars().count() < 3 {
            hint(ui, t("Type your address; pick it from the list."));
        }

        if let Some(place) = picked {
            let f = &mut self.cfg.fuel;
            f.place = place.label;
            f.lat = place.lat;
            f.lng = place.lng;
            let s = &mut self.places;
            s.editing = false;
            s.query.clear();
            s.results.clear();
            s.asked.clear();
        } else if cancel {
            self.places.editing = false;
        }
    }

    // ---------------------------------------------------------- general --
    fn general(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        section(ui, t("Look"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(t("Appearance"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let before = self.cfg.theme;
                    chips(ui, &mut self.cfg.theme, &[(Theme::Dark, t("Dark")), (Theme::Light, t("Light")), (Theme::System, t("System"))]);
                    if self.cfg.theme != before {
                        apply_theme(ui.ctx(), self.cfg.theme);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(t("Language"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chips(ui, &mut self.cfg.language, &[(Language::De, "Deutsch"), (Language::En, "English")]);
                });
            });
            hint(ui, t("The display follows the app's language."));
        });

        section(ui, t("Autostart"));
        card(ui, |ui| {
            toggle_row(
                ui,
                &mut self.cfg.autostart,
                t("Start Rusty Buddy automatically"),
                Some(t("Starts with your computer, so the display shows your limits right away.")),
            );
        });

        section(ui, t("Updates"));
        let status = self.status.clone().unwrap_or_default();
        card(ui, |ui| {
            toggle_row(ui, &mut self.cfg.updates.check, t("Look for app updates automatically"), None);
            toggle_row(ui, &mut self.cfg.updates.auto_firmware, t("Update display firmware automatically"), None);
            ui.separator();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(format!("{} {}", t("Version"), env!("CARGO_PKG_VERSION")));
                    if let Some(fw) = &status.embedded_firmware {
                        ui.label(RichText::new(format!("{} {fw}", t("Display firmware"))).color(p.muted).size(12.0));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if status.update.checking {
                        ui.label(t("Checking…"));
                        ui.spinner();
                    } else if ui.button(t("Check for updates")).clicked() {
                        let _ = ipc::send(&Request::CheckUpdate);
                    }
                });
            });
            if let Some(v) = &status.update.available {
                ui.label(RichText::new(format!("{} · v{v}", t("Update available"))).color(p.accent));
            } else if status.update.last_check.is_some() && status.update.error.is_none() {
                ui.label(RichText::new(t("You are up to date.")).color(p.green).size(12.0));
            }
            if let Some(e) = &status.update.error {
                ui.label(RichText::new(e).color(p.muted).size(12.0));
            }
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button(t("Open log folder")).clicked() {
                let _ = crate::engine::open_url(&crate::paths::log_dir().display().to_string());
            }
            ui.hyperlink_to("GitHub", crate::update::repo_url());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(RichText::new(t("Quit Rusty Buddy")).color(p.red)).clicked() {
                    let _ = ipc::send(&Request::Quit);
                }
            });
        });
    }
}

/// Dollar amounts as the tray menu shows them.
pub fn usd(v: f64) -> String {
    if v >= 10_000.0 {
        format!("${:.1}k", v / 1000.0)
    } else if v >= 100.0 {
        format!("${v:.0}")
    } else {
        format!("${v:.2}")
    }
}
