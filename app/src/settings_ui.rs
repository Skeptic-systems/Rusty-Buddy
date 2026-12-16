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
    config::{Config, Gauges, Language, Petrol},
    theme::{Layout as HomeLayout, Pal, Theme},
    fuel::{self, Place},
    i18n::tr,
    ipc::{self, Request},
    status::{ProviderStatus, Status},
    timesheet::{self, Customer, Sheet},
};

// ---------------------------------------------------------------- palette --

/// The current theme's colours (the settings window follows the theme).
fn pal() -> &'static Pal {
    buddy::theme().pal()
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
    Time,
    General,
}

pub fn run(page: Option<&str>) -> anyhow::Result<()> {
    let tab = match page {
        Some("general") => Tab::General,
        Some("tools") => Tab::Tools,
        Some("fuel") => Tab::Fuel,
        Some("time") => Tab::Time,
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
    buddy::set_theme(theme);
    let p = theme.pal();
    ctx.set_visuals_of(egui::Theme::Dark, visuals(p));
    ctx.set_visuals_of(egui::Theme::Light, visuals(p));
    ctx.set_theme(if p.light { egui::ThemePreference::Light } else { egui::ThemePreference::Dark });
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
    p.header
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
    /// Theme the window (and its title bar) was last coloured for.
    shown_theme: Option<Theme>,
    places: PlaceSearch,
    live: LiveView,
    time: TimeUi,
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
            shown_theme: None,
            places: PlaceSearch::new(),
            live: LiveView::new(),
            time: TimeUi::new(),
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

/// Notebook lines and a red margin, like the Panda theme on the display.
fn ruled_paper(painter: &egui::Painter, rect: Rect, line: Color32, margin: Color32) {
    let mut y = rect.top() + 26.0;
    while y < rect.bottom() {
        painter.hline(rect.x_range(), y, Stroke::new(1.0, line));
        y += 26.0;
    }
    let x = rect.left() + 26.0;
    painter.vline(x, rect.y_range(), Stroke::new(1.0, margin));
    painter.vline(x + 3.0, rect.y_range(), Stroke::new(1.0, margin.gamma_multiply(0.6)));
}

/// A miniature of the display's home screen in `theme`: the layout, the colours
/// and the mascot, so the picker shows what the display will look like.
fn paint_theme_preview(painter: &egui::Painter, rect: Rect, theme: Theme, t: f64, lang: Language) {
    let p = theme.pal();
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_filled(rect, CornerRadius::same(6), p.bg);
    let (w, h) = (rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + vec2(x * w, y * h);
    let font = |k: f32| FontId::proportional((h * k).max(6.0));
    if let Some((line, margin)) = p.ruled {
        let mut y = rect.top() + h * 0.2;
        while y < rect.bottom() {
            painter.hline(rect.x_range(), y, Stroke::new(0.8, line));
            y += h * 0.1;
        }
        painter.vline(rect.left() + w * 0.07, rect.y_range(), Stroke::new(0.8, margin));
    }
    let face = buddy::Face::idle(buddy::Mood::Happy, t);
    let level = |used: f32| if used >= 0.85 { p.red } else if used >= 0.6 { p.amber } else { p.green };
    match theme.layout() {
        HomeLayout::Focus => {
            let name = if theme.only() == Some("codex") { "Codex" } else { "Claude" };
            let title = if lang == Language::De { format!("{name} Nutzung") } else { format!("{name} Usage") };
            painter.text(at(0.06, 0.1), Align2::LEFT_CENTER, title, font(0.11), p.accent);
            let badge = Rect::from_min_max(at(0.74, 0.03), at(0.95, 0.17));
            painter.rect_stroke(badge, CornerRadius::same(3), Stroke::new(1.2, p.accent), StrokeKind::Inside);
            painter.text(badge.center(), Align2::CENTER_CENTER, "21:30", font(0.08), p.accent);
            for (k, (cap, v)) in [(tr(lang, "Session"), "87%"), (tr(lang, "Weekly"), "54%")].iter().enumerate() {
                let x = 0.12 + k as f32 * 0.45;
                painter.text(at(x, 0.27), Align2::LEFT_CENTER, *cap, font(0.08), p.accent);
                painter.text(at(x, 0.42), Align2::LEFT_CENTER, *v, font(0.2), p.accent);
                painter.text(at(x, 0.56), Align2::LEFT_CENTER, tr(lang, "remaining"), font(0.065), p.muted);
            }
            let m = h * 0.28;
            buddy::paint_as(&painter, Rect::from_center_size(at(0.5, 0.74), vec2(m, m)), face, theme);
            painter.text(at(0.06, 0.93), Align2::LEFT_CENTER, "2h 45m", font(0.07), p.accent);
            let chip = Rect::from_min_max(at(0.62, 0.86), at(0.95, 0.99));
            painter.rect(chip, CornerRadius::same(3), p.card, Stroke::new(0.8, p.edge), StrokeKind::Inside);
            painter.text(chip.center(), Align2::CENTER_CENTER, "$4.23", font(0.07), p.accent);
        }
        layout => {
            let m = h * 0.17;
            buddy::paint_as(&painter, Rect::from_center_size(at(0.1, 0.11), vec2(m, m)), face, theme);
            painter.text(at(0.2, 0.11), Align2::LEFT_CENTER, "Rusty Buddy", font(0.09), p.text);
            painter.text(at(0.95, 0.11), Align2::RIGHT_CENTER, "21:30", font(0.1), p.text);
            for (k, (a, b)) in [(0.38f32, 0.16f32), (0.72, 0.9)].iter().enumerate() {
                let x0 = 0.04 + k as f32 * 0.48;
                let card = Rect::from_min_max(at(x0, 0.24), at(x0 + 0.44, 0.84));
                painter.rect(card, CornerRadius::same(5), p.card, Stroke::new(0.8, p.edge), StrokeKind::Inside);
                let left = |u: f32| 1.0 - u;
                if layout == HomeLayout::Batteries {
                    for (j, u) in [*a, *b].iter().enumerate() {
                        let y = 0.36 + j as f32 * 0.24;
                        let bat = Rect::from_min_max(at(x0 + 0.03, y), at(x0 + 0.38, y + 0.13));
                        painter.rect_stroke(bat, CornerRadius::same(2), Stroke::new(1.0, p.muted), StrokeKind::Inside);
                        painter.rect_filled(Rect::from_min_max(pos2(bat.right(), bat.top() + bat.height() * 0.3), pos2(bat.right() + 2.5, bat.bottom() - bat.height() * 0.3)), 0.0, p.muted);
                        let inner = bat.shrink(2.0);
                        let lit = (left(*u) * 10.0).ceil() as i32;
                        let cw = inner.width() / 10.0;
                        for i in 0..10 {
                            let c = Rect::from_min_size(pos2(inner.left() + i as f32 * cw, inner.top()), vec2(cw - 1.0, inner.height()));
                            painter.rect_filled(c, 0.0, if i < lit { level(*u) } else { p.track });
                        }
                    }
                } else {
                    let c = at(x0 + 0.22, 0.52);
                    let r = h * 0.17;
                    let pts = |from: f32, to: f32| {
                        (0..=24).map(|i| polar(c, r, from + (to - from) * i as f32 / 24.0)).collect::<Vec<_>>()
                    };
                    painter.add(egui::Shape::line(pts(135.0, 405.0), Stroke::new(h * 0.04, p.track)));
                    painter.add(egui::Shape::line(pts(135.0, 135.0 + 270.0 * left(*a)), Stroke::new(h * 0.04, level(*a))));
                    painter.text(c, Align2::CENTER_CENTER, format!("{:.0}%", left(*a) * 100.0), font(0.08), p.text);
                    let bar = Rect::from_min_max(at(x0 + 0.04, 0.74), at(x0 + 0.4, 0.77));
                    painter.rect_filled(bar, CornerRadius::same(2), p.track);
                    painter.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * left(*b), bar.height())), CornerRadius::same(2), level(*b));
                }
            }
            painter.circle_filled(at(0.06, 0.93), h * 0.02, p.green);
            let chip = Rect::from_min_max(at(0.62, 0.87), at(0.95, 0.99));
            painter.rect(chip, CornerRadius::same(3), p.card, Stroke::new(0.8, p.edge), StrokeKind::Inside);
            painter.text(chip.center(), Align2::CENTER_CENTER, "$4.23", font(0.07), p.accent);
        }
    }
    painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, p.edge), StrokeKind::Inside);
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

        if self.shown_theme != Some(self.cfg.theme) {
            self.shown_theme = Some(self.cfg.theme);
            apply_theme(&ctx, self.cfg.theme);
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
                            (Tab::Time, self.t("Time")),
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
                if let Some((line, margin)) = p.ruled {
                    ruled_paper(ui.painter(), ui.max_rect().expand2(vec2(16.0, 12.0)), line, margin);
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.banners(ui);
                    match self.tab {
                        Tab::Display => self.display(ui),
                        Tab::Tools => self.tools(ui),
                        Tab::Fuel => self.fuel(ui),
                        Tab::Time => self.time_tab(ui),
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

        section(ui, self.t("Theme"));
        self.theme_picker(ui);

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

    /// A card per theme with a live miniature of the display; a click picks it.
    fn theme_picker(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let t = self.time();
        card(ui, |ui| {
            let cols = 3;
            let gap = 10.0;
            let w = ((ui.available_width() - gap * (cols - 1) as f32) / cols as f32).floor();
            for row in Theme::ALL.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &theme in row {
                        let (rect, resp) = ui.allocate_exact_size(vec2(w, w * 0.75 + 58.0), Sense::click());
                        let selected = self.cfg.theme == theme;
                        let painter = ui.painter();
                        let on = ui.ctx().animate_bool_with_time(resp.id, selected, 0.15);
                        let fill = if resp.hovered() && !selected { p.widget_hover } else { p.widget };
                        painter.rect(rect, CornerRadius::same(8), fill, Stroke::new(1.0, p.edge), StrokeKind::Inside);
                        if on > 0.0 {
                            painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(2.0, p.accent.gamma_multiply(on)), StrokeKind::Inside);
                        }
                        let screen = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(w - 12.0, w * 0.75 - 12.0));
                        paint_theme_preview(painter, screen, theme, t + theme as u8 as f64 * 0.7, lang);
                        let name_pos = pos2(rect.left() + 8.0, screen.bottom() + 8.0);
                        let name_color = if selected { p.text } else { p.muted };
                        painter.text(name_pos, Align2::LEFT_TOP, theme.name(), FontId::proportional(13.5), name_color);
                        // what makes the theme special, as a small tag on the right
                        let tag = match theme.only() {
                            Some("claude") => Some(tr(lang, "Claude only")),
                            Some(_) => Some(tr(lang, "Codex only")),
                            None if theme.light() => Some(tr(lang, "Light")),
                            None => None,
                        };
                        if let Some(tag) = tag {
                            let g = painter.layout_no_wrap(tag.to_string(), FontId::proportional(10.5), p.faint);
                            let tr_ = Rect::from_min_size(pos2(rect.right() - 8.0 - g.size().x - 8.0, screen.bottom() + 8.0), g.size() + vec2(8.0, 2.0));
                            painter.rect_stroke(tr_, CornerRadius::same(4), Stroke::new(1.0, p.edge), StrokeKind::Inside);
                            painter.galley(tr_.min + vec2(4.0, 1.0), g, p.faint);
                        }
                        let blurb = painter.layout(
                            tr(lang, theme.blurb()).to_string(),
                            FontId::proportional(11.0),
                            p.faint,
                            w - 16.0,
                        );
                        painter.galley(pos2(rect.left() + 8.0, screen.bottom() + 25.0), blurb, p.faint);
                        if resp.clicked() {
                            self.cfg.theme = theme;
                        }
                        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                });
            }
            hint(ui, tr(lang, "Colours the display and this window. The display restarts once to switch."));
            let off = match self.cfg.theme.only() {
                Some("claude") if !self.cfg.providers.claude => Some(tr(lang, "Claude is turned off under AI tools, so this theme has nothing to show.")),
                Some("codex") if !self.cfg.providers.codex => Some(tr(lang, "Codex is turned off under AI tools, so this theme has nothing to show.")),
                _ => None,
            };
            if let Some(off) = off {
                ui.horizontal(|ui| {
                    dot(ui, p.amber);
                    ui.add(egui::Label::new(RichText::new(off).color(p.amber).size(12.5)).wrap());
                });
            }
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
        let key_set = fuel::valid_key(&self.cfg.fuel.api_key);
        if !place_set {
            self.places.editing = true;
        }

        section(ui, t("Fuel prices"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                let color = if status.active && key_set && status.error.is_none() { p.accent } else { p.faint };
                paint_pump(ui.painter(), rect, color);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let (line, color) = if !place_set {
                        (t("Pick your place below.").to_string(), p.muted)
                    } else if !key_set {
                        (t("Enter your Tankerkönig API key below.").to_string(), p.muted)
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

        section(ui, t("API key"));
        card(ui, |ui| {
            let key = &mut self.cfg.fuel.api_key;
            ui.add(
                egui::TextEdit::singleline(key)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx")
                    .desired_width(ui.available_width())
                    .margin(Margin::symmetric(8, 6)),
            );
            if !key.trim().is_empty() && !key_set {
                ui.label(RichText::new(t("That is not a Tankerkönig key yet (8-4-4-4-12 characters).")).color(p.amber));
            }
            hint(ui, t("Free from Tankerkönig: register once and the key comes by e-mail."));
            if ui.button(t("Get a key")).clicked() {
                let _ = crate::engine::open_url(fuel::KEY_URL);
            }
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
        hint(ui, t("Germany only."));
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
                ui.label(t("Theme"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(t("Change")).clicked() {
                        self.tab = Tab::Display;
                    }
                    ui.label(RichText::new(self.cfg.theme.name()).color(p.accent).strong());
                });
            });
            ui.horizontal(|ui| {
                ui.label(t("Language"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chips(ui, &mut self.cfg.language, &[(Language::De, "Deutsch"), (Language::En, "English")]);
                });
            });
            hint(ui, t("The display follows the app's language and theme."));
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

// ------------------------------------------------------------- time tab --

/// Diagonal hatching inside a circle, the same strokes as `hatch`.
fn hatch_disc(painter: &egui::Painter, c: Pos2, r: f32, color: Color32, gap: f32) {
    if r < 2.0 {
        return;
    }
    let s2 = std::f32::consts::SQRT_2;
    let k0 = c.x + c.y;
    let mut k = k0 - r * s2 + 2.0;
    while k < k0 + r * s2 {
        let off = (k - k0) / 2.0;
        let d2 = r * r - 2.0 * off * off;
        if d2 > 1.0 {
            let h = d2.sqrt() / s2;
            painter.line_segment([pos2(c.x + off - h, c.y + off + h), pos2(c.x + off + h, c.y + off - h)], Stroke::new(1.0, color));
        }
        k += gap;
    }
}

/// Diagonal hatching inside a closed shape.
fn hatch_poly(painter: &egui::Painter, pts: &[Pos2], color: Color32, gap: f32) {
    let f = |p: &Pos2| p.x + p.y;
    let lo = pts.iter().map(f).fold(f32::MAX, f32::min);
    let hi = pts.iter().map(f).fold(f32::MIN, f32::max);
    let mut k = lo + 2.0;
    while k < hi {
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            let (fa, fb) = (f(&a) - k + 0.25, f(&b) - k + 0.25);
            if (fa < 0.0) != (fb < 0.0) {
                xs.push(a.x + (b.x - a.x) * fa / (fa - fb));
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            if pair[1] - pair[0] > 1.5 {
                painter.line_segment(
                    [pos2(pair[0] + 0.6, k - pair[0] - 0.6), pos2(pair[1] - 0.6, k - pair[1] + 0.6)],
                    Stroke::new(1.0, color),
                );
            }
        }
        k += gap;
    }
}

/// A light wash under a shape: triangles from its middle.
fn tint_poly(painter: &egui::Painter, pts: &[Pos2], color: Color32) {
    let n = pts.len() as f32;
    let c = pos2(pts.iter().map(|p| p.x).sum::<f32>() / n, pts.iter().map(|p| p.y).sum::<f32>() / n);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, color);
    for p in pts {
        mesh.colored_vertex(*p, color);
    }
    for i in 0..pts.len() as u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % pts.len() as u32);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A customer icon from the shared icon set (firmware/src/time_icons.inc), drawn
/// the same way the display draws it.
fn paint_cust_icon(painter: &egui::Painter, rect: Rect, icon: &str, color: Color32) {
    let Some(icon) = timesheet::icons().get(timesheet::icon_index(icon)) else { return };
    let s = rect.width().min(rect.height());
    let o = rect.center() - vec2(s / 2.0, s / 2.0);
    let at = |x: f32, y: f32| o + vec2(x * s / 100.0, y * s / 100.0);
    let lw = (s / 16.0).max(1.6);
    let gap = (s / 9.0).clamp(3.0, 5.0);
    let bg = pal().card;
    let points = |v: &[f32]| v.as_chunks::<2>().0.iter().map(|p| at(p[0], p[1])).collect::<Vec<_>>();
    for cmd in &icon.cmds {
        let v = &cmd.v;
        match cmd.op {
            'L' | 'T' => {
                let w = if cmd.op == 'T' { lw * 2.0 } else { lw };
                painter.add(egui::Shape::line(points(v), Stroke::new(w, color)));
            }
            'P' => {
                let pts = points(v);
                if pts.len() >= 3 {
                    tint_poly(painter, &pts, color.gamma_multiply(0.16));
                    hatch_poly(painter, &pts, color.gamma_multiply(0.5), gap);
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(lw, color)));
                }
            }
            'F' | 'W' if v.len() >= 4 => {
                let r = Rect::from_min_max(at(v[0], v[1]), at(v[2], v[3]));
                if cmd.op == 'F' {
                    sketch_fill(painter, r, color, (s / 12.0) as u8, Lead::Top, 1.0);
                } else {
                    painter.rect(r, CornerRadius::same((s / 24.0) as u8), bg, Stroke::new(lw * 0.8, color), StrokeKind::Inside);
                }
            }
            'O' | 'B' | 'C' | 'D' if v.len() >= 3 => {
                let (c, r) = (at(v[0], v[1]), (v[2] * s / 100.0).max(1.5));
                match cmd.op {
                    'D' => {
                        painter.circle_filled(c, r, color);
                    }
                    'B' => {
                        painter.circle_filled(c, r, bg);
                        painter.circle_stroke(c, r, Stroke::new(lw, color));
                    }
                    'O' => {
                        painter.circle_filled(c, r, color.gamma_multiply(0.16));
                        hatch_disc(painter, c, r - lw, color.gamma_multiply(0.5), gap);
                        painter.circle_stroke(c, r, Stroke::new(lw, color));
                    }
                    _ => {
                        painter.circle_stroke(c, r, Stroke::new(lw, color));
                    }
                }
            }
            'A' if v.len() >= 5 => {
                let (c, r) = (at(v[0], v[1]), v[2] * s / 100.0);
                let steps = ((v[4] - v[3]) / 6.0).ceil().max(2.0) as usize;
                let pts = (0..=steps).map(|i| polar(c, r, v[3] + (v[4] - v[3]) * i as f32 / steps as f32)).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(lw, color)));
            }
            _ => {}
        }
    }
}

/// The Time app's logo, as on the display: a stopwatch with a hatched rim.
fn paint_stopwatch(painter: &egui::Painter, rect: Rect, color: Color32, hand_deg: f32) {
    let s = rect.width().min(rect.height());
    let o = rect.center() - vec2(s / 2.0, s / 2.0);
    let at = |x: f32, y: f32| o + vec2(x * s, y * s);
    let lw = (s / 16.0).max(1.5);
    let c = at(0.5, 0.57);
    let r = s * 0.36;
    let st = Stroke::new(lw, color);
    painter.line_segment([at(0.5, 0.21), at(0.5, 0.13)], st);
    painter.line_segment([at(0.40, 0.10), at(0.60, 0.10)], Stroke::new(lw * 1.3, color));
    painter.line_segment([polar(c, r + lw, 315.0), polar(c, r + lw + s * 0.07, 315.0)], Stroke::new(lw * 1.3, color));
    painter.circle_filled(c, r, color.gamma_multiply(0.16));
    hatch_disc(painter, c, r - lw, color.gamma_multiply(0.5), 4.0);
    let face = r * 0.74;
    painter.circle_filled(c, face, pal().card);
    painter.circle_stroke(c, r, st);
    painter.circle_stroke(c, face, Stroke::new(lw * 0.7, color));
    for i in 0..4 {
        let deg = i as f32 * 90.0 + 270.0;
        painter.line_segment([polar(c, face - 1.5, deg), polar(c, face - 1.5 - (face / 4.0).max(2.0), deg)], Stroke::new(1.0, color));
    }
    painter.line_segment([c, polar(c, face - lw - 1.0, hand_deg + 270.0)], st);
    painter.circle_filled(c, lw, color);
}

/// A drawn tick, for things that are done.
fn check_mark(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    let c = rect.center();
    ui.painter().add(egui::Shape::line(vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5), c + vec2(5.0, -4.0)], Stroke::new(1.8, color)));
}

fn local_day(t: i64, german: bool) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(t, 0)
        .single()
        .map(|d| if german { d.format("%d.%m.%Y").to_string() } else { d.format("%b %-d, %Y").to_string() })
        .unwrap_or_default()
}

fn local_hm(t: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(t, 0).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_default()
}

/// Registering the MCP server with Claude Code / Codex runs in the background.
#[derive(Default)]
struct McpState {
    claude: bool,
    codex: bool,
    checked: Option<Instant>,
    busy: Arc<AtomicBool>,
    result: Arc<Mutex<Option<Result<String, String>>>>,
}

/// The Time tab: the time sheet as last read, and what is being typed.
struct TimeUi {
    sheet: Sheet,
    mtime: Option<SystemTime>,
    /// Customer whose details are open.
    open: Option<String>,
    /// Customer whose bill waits for a confirm.
    confirm: Option<String>,
    new_name: String,
    new_icon: String,
    adding: bool,
    // add a time afterwards (for the open customer)
    entry_date: String,
    entry_from: String,
    entry_to: String,
    entry_note: String,
    // edit the open customer
    edit_for: Option<String>,
    edit_name: String,
    edit_note: String,
    message: Option<(bool, String)>,
    mcp: McpState,
}

impl TimeUi {
    fn new() -> Self {
        Self {
            sheet: Sheet::load(),
            mtime: timesheet::modified(),
            open: None,
            confirm: None,
            new_name: String::new(),
            new_icon: "person".into(),
            adding: false,
            entry_date: String::new(),
            entry_from: String::new(),
            entry_to: String::new(),
            entry_note: String::new(),
            edit_for: None,
            edit_name: String::new(),
            edit_note: String::new(),
            message: None,
            mcp: McpState::default(),
        }
    }

    /// Picks up changes from the display, the tray menu or an AI (MCP).
    fn refresh(&mut self) {
        let m = timesheet::modified();
        if m != self.mtime {
            self.mtime = m;
            self.sheet = Sheet::load();
        }
        let due = self.mcp.checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(4));
        if due && !self.mcp.busy.load(Ordering::Relaxed) {
            self.mcp.checked = Some(Instant::now());
            self.mcp.claude = crate::mcp::claude_registered();
            self.mcp.codex = crate::mcp::codex_registered();
        }
    }

    /// Applies a change to the time sheet and shows what went wrong, if anything.
    fn change<T>(&mut self, f: impl FnOnce(&mut Sheet) -> anyhow::Result<T>) -> Option<T> {
        let r = Sheet::update(f);
        self.sheet = Sheet::load();
        self.mtime = timesheet::modified();
        match r {
            Ok(v) => {
                self.message = None;
                Some(v)
            }
            Err(e) => {
                self.message = Some((true, format!("{e:#}")));
                None
            }
        }
    }
}

/// The 16 icons to pick from, drawn; the chosen one gets the drawn fill.
fn icon_picker(ui: &mut egui::Ui, value: &mut String) {
    let p = pal();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for name in timesheet::icon_names() {
            let (rect, resp) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
            let selected = value == name;
            let painter = ui.painter();
            let t = ui.ctx().animate_bool_with_time(resp.id, selected, 0.15);
            let fill = if resp.hovered() { p.widget_hover } else { p.widget };
            painter.rect(rect, CornerRadius::same(8), fill, Stroke::new(1.0, if t > 0.0 { p.accent.gamma_multiply(t) } else { p.edge }), StrokeKind::Inside);
            let color = if selected || resp.hovered() { p.accent } else { p.muted };
            paint_cust_icon(painter, rect.shrink(8.0), name, color);
            if resp.on_hover_text(name).clicked() {
                *value = name.to_string();
            }
        }
    });
}

impl SettingsApp {
    fn time_tab(&mut self, ui: &mut egui::Ui) {
        self.time.refresh();
        if let Some(r) = self.time.mcp.result.lock().ok().and_then(|mut g| g.take()) {
            self.time.mcp.checked = None;
            self.time.message = Some(match r {
                Ok(m) => (false, m),
                Err(e) => (true, e),
            });
        }
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);

        if let Some((err, text)) = self.time.message.clone() {
            ui.add_space(8.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    dot(ui, if err { p.red } else { p.green });
                    ui.add(egui::Label::new(RichText::new(text).color(if err { p.red } else { p.text })).wrap());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            self.time.message = None;
                        }
                    });
                });
            });
        }

        section(ui, t("Timer"));
        self.running_card(ui);

        let customers: Vec<Customer> = self.time.sheet.active_customers().cloned().collect();
        section(ui, &format!("{} · {}", t("Customers"), customers.len()));
        for c in &customers {
            self.customer_card(ui, c);
            ui.add_space(2.0);
        }
        self.new_customer(ui);

        let archived: Vec<Customer> = self.time.sheet.customers.iter().filter(|c| c.archived).cloned().collect();
        if !archived.is_empty() {
            ui.add_space(6.0);
            egui::CollapsingHeader::new(RichText::new(format!("{} ({})", t("Archived"), archived.len())).color(p.muted))
                .id_salt("archived")
                .show(ui, |ui| {
                    for c in &archived {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                            paint_cust_icon(ui.painter(), r, &c.icon, p.faint);
                            ui.label(RichText::new(&c.name).color(p.muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(t("Restore")).clicked() {
                                    let id = c.id.clone();
                                    self.time.change(|s| {
                                        if let Some(c) = s.customers.iter_mut().find(|c| c.id == id) {
                                            c.archived = false;
                                        }
                                        Ok(())
                                    });
                                }
                            });
                        });
                    }
                });
        }

        section(ui, t("Billing"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(t("Round each bill up to"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chips(ui, &mut self.cfg.time.rounding_min, &[(30, "30 min"), (15, "15 min"), (6, "6 min"), (0, t("exact"))]);
                });
            });
            hint(ui, t("Billing takes a customer's open times off the list; the bill keeps them and can be undone."));
        });

        self.mcp_card(ui);
    }

    fn running_card(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        let now = timesheet::now();
        let running = self.time.sheet.running.clone();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                match &running {
                    Some(r) => {
                        let el = (now - r.start).max(0);
                        paint_stopwatch(ui.painter(), rect, p.green, (el % 60) as f32 * 6.0);
                        let name = self.time.sheet.customer(&r.customer).map_or("?", |c| c.name.as_str()).to_string();
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new(name).size(16.0).strong());
                            ui.label(
                                RichText::new(format!("{} {} · {}:{:02}:{:02}", t("since"), local_hm(r.start), el / 3600, el / 60 % 60, el % 60))
                                    .color(p.green)
                                    .monospace(),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary(ui, t("Stop")).clicked() {
                                self.time.change(|s| s.stop(timesheet::now(), None));
                            }
                        });
                    }
                    None => {
                        paint_stopwatch(ui.painter(), rect, p.faint, 60.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new(t("Nothing running")).size(16.0).strong());
                            hint(ui, t("Start a timer below, on the display (apps button, Time) or ask Claude or Codex."));
                        });
                    }
                }
            });
            let today = self.time.sheet.seconds_between(None, timesheet::day_start(now), i64::MAX, now);
            let week = self.time.sheet.seconds_between(None, timesheet::week_start(now), i64::MAX, now);
            ui.label(RichText::new(format!("{} {} · {} {}", t("Today"), timesheet::hm(today), t("This week"), timesheet::hm(week))).color(p.muted).size(12.5));
        });
    }

    fn customer_card(&mut self, ui: &mut egui::Ui, c: &Customer) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        let german = lang == Language::De;
        let now = timesheet::now();
        let sheet = &self.time.sheet;
        let running = sheet.running.as_ref().is_some_and(|r| r.customer == c.id);
        let open = sheet.open_seconds(&c.id, now);
        let today = sheet.seconds_between(Some(&c.id), timesheet::day_start(now), i64::MAX, now);
        let n_open = sheet.entries.iter().filter(|e| e.customer == c.id).count();
        let last_bill = sheet.last_bill(&c.id).cloned();
        let rounding = self.cfg.time.rounding_min;
        let is_open = self.time.open.as_deref() == Some(c.id.as_str());

        card(ui, |ui| {
            ui.horizontal(|ui| {
                // icon on a little tile, green while its timer runs
                let (rect, _) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
                let painter = ui.painter();
                painter.rect(rect, CornerRadius::same(10), p.widget, Stroke::new(1.0, if running { p.green } else { p.edge }), StrokeKind::Inside);
                paint_cust_icon(painter, rect.shrink(8.0), &c.icon, if running { p.green } else { p.accent });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(&c.name).size(16.0).strong());
                    let line = format!("{} {} · {} {}", t("Open"), timesheet::hm(open), t("Today"), timesheet::hm(today));
                    ui.label(RichText::new(line).color(if running { p.green } else { p.text }).size(12.5));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let resp = ui.add(egui::Button::new("").min_size(vec2(30.0, 24.0))).on_hover_text(t("Details"));
                    let (m, d) = (resp.rect.center(), if is_open { -3.0 } else { 3.0 });
                    let pen = Stroke::new(1.6, if resp.hovered() { p.text } else { p.muted });
                    ui.painter().add(egui::Shape::line(vec![m + vec2(-5.0, -d), m + vec2(0.0, d), m + vec2(5.0, -d)], pen));
                    if resp.clicked() {
                        self.time.open = if is_open { None } else { Some(c.id.clone()) };
                        self.time.confirm = None;
                    }
                    if ui.add_enabled(n_open > 0 || running, egui::Button::new(t("Bill"))).clicked() {
                        self.time.confirm = Some(c.id.clone());
                    }
                    let (text, fill) = if running { (t("Stop"), p.green) } else { (t("Start"), p.accent) };
                    let btn = egui::Button::new(RichText::new(format!("     {text}")).color(p.on_accent).strong())
                        .fill(fill)
                        .corner_radius(CornerRadius::same(6));
                    let resp = ui.add(btn);
                    // the display's play / stop marks, drawn
                    let m = pos2(resp.rect.left() + 15.0, resp.rect.center().y);
                    if running {
                        ui.painter().rect_filled(Rect::from_center_size(m, vec2(9.0, 9.0)), CornerRadius::same(1), p.on_accent);
                    } else {
                        let tri = vec![m + vec2(-4.0, -5.5), m + vec2(6.0, 0.0), m + vec2(-4.0, 5.5)];
                        ui.painter().add(egui::Shape::convex_polygon(tri, p.on_accent, Stroke::NONE));
                    }
                    if resp.clicked() {
                        let id = c.id.clone();
                        if running {
                            self.time.change(|s| s.stop(timesheet::now(), None));
                        } else {
                            self.time.change(|s| s.start(&id, timesheet::now(), "", "app"));
                        }
                    }
                });
            });

            if let Some(b) = &last_bill {
                ui.horizontal(|ui| {
                    check_mark(ui, p.green);
                    let mut text = format!("{} {}: {}", t("Billed"), local_day(b.at, german), timesheet::hm(b.billed_seconds));
                    if !b.note.is_empty() {
                        text += &format!(" · {}", b.note);
                    }
                    ui.label(RichText::new(text).color(p.muted).size(12.0));
                    if ui.small_button(t("Copy")).on_hover_text(t("Copies the bill with all its times, for your invoice.")).clicked() {
                        let text = self.bill_text(b, c);
                        ui.ctx().copy_text(text);
                        self.time.message = Some((false, t("Bill copied.").into()));
                    }
                    if ui.small_button(t("Undo")).on_hover_text(t("Puts the billed times back on the open list.")).clicked() {
                        let id = b.id.clone();
                        self.time.change(|s| s.undo_bill(&id));
                    }
                });
            }

            // confirm the bill
            if self.time.confirm.as_deref() == Some(c.id.as_str()) {
                let billed = timesheet::round_up(open, rounding);
                ui.separator();
                let mut text = format!("{} {} ({} {})", t("Bill"), timesheet::hm(billed), n_open + running as usize, t("times"));
                if billed != open {
                    text += &format!(", {} {}", t("recorded"), timesheet::hm(open));
                }
                ui.label(RichText::new(text).strong());
                hint(ui, t("The open time starts from zero again; the bill keeps the times."));
                ui.horizontal(|ui| {
                    if primary(ui, t("Bill now")).clicked() {
                        let id = c.id.clone();
                        if let Some(b) = self.time.change(|s| s.bill(&id, rounding, "")) {
                            let text = self.bill_text(&b, c);
                            ui.ctx().copy_text(text);
                            self.time.message = Some((false, format!("{} {}", t("Billed and copied to the clipboard:"), c.name)));
                        }
                        self.time.confirm = None;
                    }
                    if ui.button(t("Cancel")).clicked() {
                        self.time.confirm = None;
                    }
                });
            }

            if is_open {
                ui.separator();
                self.customer_details(ui, c);
            }
        });
    }

    /// The bill as text for an invoice: every time, then the total.
    fn bill_text(&self, b: &timesheet::Bill, c: &Customer) -> String {
        let lang = self.lang();
        let german = lang == Language::De;
        let t = |s| tr(lang, s);
        let mut out = format!("{} · {} {}\n", c.name, t("Billed"), local_day(b.at, german));
        for e in &b.entries {
            out += &format!(
                "{}  {}–{}  {}{}\n",
                local_day(e.start, german),
                local_hm(e.start),
                local_hm(e.end),
                timesheet::hm(e.seconds()),
                if e.note.is_empty() { String::new() } else { format!("  {}", e.note) }
            );
        }
        out += &format!("{} {}", t("Total"), timesheet::hm(b.billed_seconds));
        if b.billed_seconds != b.seconds {
            out += &format!(" ({} {}, {} {} min)", t("recorded"), timesheet::hm(b.seconds), t("rounded up to"), b.rounding_min);
        }
        out.push('\n');
        out
    }

    fn customer_details(&mut self, ui: &mut egui::Ui, c: &Customer) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        let german = lang == Language::De;
        let now = timesheet::now();

        // the last 14 days as drawn bars
        let day0 = timesheet::day_start(now);
        let days: Vec<i64> = (0..14)
            .rev()
            .map(|i| {
                let from = day0 - i * 86400;
                self.time.sheet.seconds_between(Some(&c.id), from, from + 86400, now)
            })
            .collect();
        let max = days.iter().copied().max().unwrap_or(0).max(3600);
        ui.label(RichText::new(t("Last 14 days")).color(p.muted).size(12.0));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
        let painter = ui.painter();
        let slot = rect.width() / 14.0;
        for (i, secs) in days.iter().enumerate() {
            let x = rect.left() + i as f32 * slot;
            let bar = Rect::from_min_max(pos2(x + slot * 0.18, rect.bottom() - 14.0 - (rect.height() - 16.0) * *secs as f32 / max as f32), pos2(x + slot * 0.82, rect.bottom() - 14.0));
            if *secs > 0 {
                sketch_fill(painter, bar, if i == 13 { p.accent } else { p.accent.gamma_multiply(0.75) }, 3, Lead::Top, 1.0);
            } else {
                painter.rect_filled(Rect::from_min_max(pos2(bar.left(), rect.bottom() - 16.0), pos2(bar.right(), rect.bottom() - 14.0)), CornerRadius::same(1), p.track);
            }
            if i % 7 == 6 || i == 0 {
                use chrono::TimeZone;
                let d = chrono::Local.timestamp_opt(day0 - (13 - i as i64) * 86400, 0).single();
                let text = d.map(|d| d.format(if german { "%d.%m." } else { "%b %-d" }).to_string()).unwrap_or_default();
                painter.text(pos2(x + slot / 2.0, rect.bottom() - 6.0), Align2::CENTER_CENTER, text, FontId::proportional(10.5), p.faint);
            }
        }

        // open times
        let entries: Vec<timesheet::Entry> = self.time.sheet.entries.iter().filter(|e| e.customer == c.id).rev().cloned().collect();
        ui.add_space(4.0);
        ui.label(RichText::new(format!("{} · {}", t("Open times"), entries.len())).color(p.muted).size(12.0));
        if entries.is_empty() {
            hint(ui, t("No open times."));
        }
        let mut delete: Option<String> = None;
        egui::Grid::new(("entries", &c.id)).num_columns(5).spacing(vec2(12.0, 4.0)).striped(false).show(ui, |ui| {
            for e in entries.iter().take(40) {
                ui.label(RichText::new(local_day(e.start, german)).color(p.muted).size(12.5));
                ui.label(RichText::new(format!("{}–{}", local_hm(e.start), local_hm(e.end))).size(12.5));
                ui.label(RichText::new(timesheet::hm(e.seconds())).strong().size(12.5));
                let src = match e.source.as_str() {
                    "display" => t("display"),
                    "mcp" => "AI",
                    _ => "",
                };
                let note = if src.is_empty() { e.note.clone() } else if e.note.is_empty() { format!("· {src}") } else { format!("{} · {src}", e.note) };
                ui.add(egui::Label::new(RichText::new(note).color(p.muted).size(12.0)).truncate());
                if ui.small_button("×").on_hover_text(t("Delete")).clicked() {
                    delete = Some(e.id.clone());
                }
                ui.end_row();
            }
        });
        if entries.len() > 40 {
            hint(ui, &format!("… {} {}", entries.len() - 40, t("more")));
        }
        if let Some(id) = delete {
            self.time.change(|s| s.delete_entry(&id).map(|_| ()));
        }

        // add a time afterwards
        ui.add_space(4.0);
        if self.time.entry_date.is_empty() {
            self.time.entry_date = chrono::Local::now().format("%Y-%m-%d").to_string();
        }
        ui.label(RichText::new(t("Add a time")).color(p.muted).size(12.0));
        ui.horizontal_wrapped(|ui| {
            let tu = &mut self.time;
            ui.add(egui::TextEdit::singleline(&mut tu.entry_date).desired_width(100.0).hint_text("2026-12-12"));
            ui.add(egui::TextEdit::singleline(&mut tu.entry_from).desired_width(60.0).hint_text("09:00"));
            ui.label("–");
            ui.add(egui::TextEdit::singleline(&mut tu.entry_to).desired_width(60.0).hint_text("10:30"));
            ui.add(egui::TextEdit::singleline(&mut tu.entry_note).desired_width(140.0).hint_text(t("Note")));
            if ui.button(t("Add")).clicked() {
                let (d, f, to, note) = (tu.entry_date.clone(), tu.entry_from.clone(), tu.entry_to.clone(), tu.entry_note.clone());
                let start = timesheet::parse_time(&format!("{} {}", d.trim(), f.trim()));
                let end = timesheet::parse_time(&format!("{} {}", d.trim(), to.trim()));
                match (start, end) {
                    (Ok(s), Ok(mut e)) => {
                        if e <= s {
                            e += 86400; // past midnight
                        }
                        let id = c.id.clone();
                        if self.time.change(|sh| sh.add_entry(&id, s, e, &note, "app")).is_some() {
                            self.time.entry_from.clear();
                            self.time.entry_to.clear();
                            self.time.entry_note.clear();
                        }
                    }
                    _ => self.time.message = Some((true, t("Write the times like 09:00 and the date like 2026-12-12.").into())),
                }
            }
        });

        // edit
        ui.add_space(6.0);
        if self.time.edit_for.as_deref() != Some(c.id.as_str()) {
            self.time.edit_for = Some(c.id.clone());
            self.time.edit_name = c.name.clone();
            self.time.edit_note = c.note.clone();
        }
        egui::CollapsingHeader::new(RichText::new(t("Edit customer")).color(p.muted).size(12.5)).id_salt(("edit", &c.id)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(t("Name"));
                ui.add(egui::TextEdit::singleline(&mut self.time.edit_name).desired_width(200.0));
            });
            ui.horizontal(|ui| {
                ui.label(t("Note"));
                ui.add(egui::TextEdit::singleline(&mut self.time.edit_note).desired_width(ui.available_width()));
            });
            ui.label(t("Icon"));
            let mut icon = c.icon.clone();
            icon_picker(ui, &mut icon);
            if icon != c.icon {
                let id = c.id.clone();
                self.time.change(|s| {
                    if let Some(c) = s.customers.iter_mut().find(|c| c.id == id) {
                        c.icon = icon;
                    }
                    Ok(())
                });
            }
            ui.horizontal(|ui| {
                let name = self.time.edit_name.trim().to_string();
                let changed = name != c.name || self.time.edit_note.trim() != c.note;
                if ui.add_enabled(changed && !name.is_empty(), egui::Button::new(t("Save"))).clicked() {
                    let (id, note) = (c.id.clone(), self.time.edit_note.trim().to_string());
                    self.time.change(|s| {
                        if s.customers.iter().any(|o| o.id != id && o.name.eq_ignore_ascii_case(&name)) {
                            anyhow::bail!("there is already a customer \"{name}\"");
                        }
                        if let Some(c) = s.customers.iter_mut().find(|c| c.id == id) {
                            c.name = name;
                            c.note = note;
                        }
                        Ok(())
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let has_open = !entries.is_empty();
                    let label = if has_open { t("Delete with its open times") } else { t("Delete customer") };
                    if ui.button(RichText::new(label).color(p.red)).clicked() {
                        let id = c.id.clone();
                        self.time.change(|s| s.delete_customer(&id, true));
                        self.time.open = None;
                    }
                    if ui.button(t("Archive")).on_hover_text(t("Hides the customer; its bills stay.")).clicked() {
                        let id = c.id.clone();
                        self.time.change(|s| {
                            if s.running.as_ref().is_some_and(|r| r.customer == id) {
                                s.stop(timesheet::now(), None)?;
                            }
                            if let Some(c) = s.customers.iter_mut().find(|c| c.id == id) {
                                c.archived = true;
                            }
                            Ok(())
                        });
                        self.time.open = None;
                    }
                });
            });
        });

        // earlier bills
        let bills: Vec<timesheet::Bill> = self.time.sheet.bills.iter().rev().filter(|b| b.customer == c.id).skip(1).take(10).cloned().collect();
        if !bills.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("{} ({})", t("Earlier bills"), bills.len())).color(p.muted).size(12.5))
                .id_salt(("bills", &c.id))
                .show(ui, |ui| {
                    for b in &bills {
                        ui.horizontal(|ui| {
                            let text = format!("{}: {}", local_day(b.at, german), timesheet::hm(b.billed_seconds));
                            ui.label(RichText::new(text).size(12.5));
                            if ui.small_button(t("Copy")).clicked() {
                                let text = self.bill_text(b, c);
                                ui.ctx().copy_text(text);
                                self.time.message = Some((false, t("Bill copied.").into()));
                            }
                        });
                    }
                });
        }
    }

    fn new_customer(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        if !self.time.adding {
            dashed_card(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                    paint_cust_icon(ui.painter(), rect, "person", p.faint);
                    ui.label(RichText::new(if self.time.sheet.customers.is_empty() { t("No customers yet.") } else { t("Another customer?") }).color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary(ui, &format!("+ {}", t("New customer"))).clicked() {
                            self.time.adding = true;
                        }
                    });
                });
            });
            return;
        }
        card(ui, |ui| {
            ui.label(RichText::new(t("New customer")).size(16.0).strong());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                ui.painter().rect(rect, CornerRadius::same(10), p.widget, Stroke::new(1.0, p.edge), StrokeKind::Inside);
                paint_cust_icon(ui.painter(), rect.shrink(8.0), &self.time.new_icon, p.accent);
                let resp = ui.add(egui::TextEdit::singleline(&mut self.time.new_name).hint_text(t("Name")).desired_width(200.0).margin(Margin::symmetric(8, 6)));
                if self.time.new_name.is_empty() && !resp.has_focus() {
                    resp.request_focus();
                }
            });
            ui.label(RichText::new(t("Icon on the display")).color(p.muted).size(12.0));
            icon_picker(ui, &mut self.time.new_icon);
            ui.horizontal(|ui| {
                let ok = !self.time.new_name.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new(RichText::new(t("Add customer")).strong())).clicked() {
                    let (name, icon) = (self.time.new_name.clone(), self.time.new_icon.clone());
                    if self.time.change(|s| s.add_customer(&name, &icon, "")).is_some() {
                        self.time.new_name.clear();
                        self.time.new_icon = "person".into();
                        self.time.adding = false;
                    }
                }
                if ui.button(t("Cancel")).clicked() {
                    self.time.adding = false;
                }
            });
        });
    }

    /// One click adds Rusty Buddy as an MCP server to Claude Code and Codex.
    fn mcp_card(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let lang = self.lang();
        let t = |s| tr(lang, s);
        section(ui, t("AI access (MCP)"));
        card(ui, |ui| {
            hint(ui, t("Claude Code, Codex and other MCP clients can read and run your time tracking: list customers, start and stop the timer, add times, bill. They also see your usage limits and costs."));
            ui.add_space(4.0);
            let busy = self.time.mcp.busy.load(Ordering::Relaxed);
            for (id, name, registered) in [("claude", "Claude Code", self.time.mcp.claude), ("codex", "Codex", self.time.mcp.codex)] {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    let color = if id == "claude" { rgb(0xD97757) } else { rgb(0x10A37F) };
                    paint_tool_mark(ui.painter(), rect, id, color, !registered);
                    ui.label(RichText::new(name).strong());
                    if registered {
                        check_mark(ui, p.green);
                        ui.label(RichText::new(t("connected")).color(p.green));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !registered && ui.add_enabled(!busy, egui::Button::new(t("Connect"))).clicked() {
                            self.time.mcp.busy.store(true, Ordering::Relaxed);
                            let (busy, result) = (self.time.mcp.busy.clone(), self.time.mcp.result.clone());
                            let ok_text = format!("{name}: {}", t("Rusty Buddy is connected. Start a new session to use it."));
                            let id = id.to_string();
                            std::thread::spawn(move || {
                                let r = if id == "claude" { crate::mcp::register_claude() } else { crate::mcp::register_codex() };
                                if let Ok(mut g) = result.lock() {
                                    *g = Some(r.map(|_| ok_text).map_err(|e| format!("{e:#}")));
                                }
                                busy.store(false, Ordering::Relaxed);
                            });
                        }
                    });
                });
            }
            if busy {
                ui.spinner();
            }
            ui.add_space(4.0);
            ui.label(RichText::new(t("Other clients: start this command (stdio)")).color(p.muted).size(12.0));
            let mut cmd = format!("\"{}\" --mcp", crate::mcp::command());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut cmd).font(egui::TextStyle::Monospace).desired_width(ui.available_width() - 96.0).interactive(true));
                if ui.button(t("Copy")).clicked() {
                    ui.ctx().copy_text(cmd.clone());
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
