//! The buddy face, drawn with egui shapes so it can move: it looks around while
//! searching, blinks, bounces when happy. A little helper robot: antenna with a mood light,
//! ear bolts, shiny eyes.

use std::f32::consts::PI;

use std::sync::atomic::{AtomicU8, Ordering};

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, pos2, vec2};

use crate::theme::{Mascot, Pal, Theme};

const PEACH: Color32 = Color32::from_rgb(0xF2, 0xB9, 0x8E);
const PEACH_WARM: Color32 = Color32::from_rgb(0xF0, 0xA2, 0x7E);
const BLUSH: Color32 = Color32::from_rgba_premultiplied(0x8C, 0x52, 0x49, 0x99);
const PEACH_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xDD, 0xC2);
const PEACH_DEEP: Color32 = Color32::from_rgb(0xD9, 0x8E, 0x66);
const TONGUE: Color32 = Color32::from_rgb(0xE8, 0x73, 0x7A);
const MINT: Color32 = Color32::from_rgb(0x8C, 0xE0, 0xA6);
const SUN: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x6A);
const DROP: Color32 = Color32::from_rgb(0x8F, 0xD3, 0xFF);
const SLATE: Color32 = Color32::from_rgb(0x8E, 0x93, 0x9C);

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    Happy,
    Excited,
    Neutral,
    Worried,
    Sleepy,
}

#[derive(Clone, Copy)]
pub struct Face {
    pub mood: Mood,
    /// Horizontal gaze, -1 (left) ..= 1 (right).
    pub look: f32,
    /// 0 = open, 1 = closed.
    pub blink: f32,
    /// Vertical offset in points (bouncing).
    pub lift: f32,
}

impl Face {
    pub fn new(mood: Mood) -> Self {
        Face { mood, look: 0.0, blink: 0.0, lift: 0.0 }
    }

    /// Eyes sweeping left and right with short pauses at each side: "searching".
    pub fn searching(t: f64) -> Self {
        let mut f = Face::new(Mood::Neutral);
        f.look = search_gaze(t);
        f.blink = blink(t + 1.3, 4.1);
        f
    }

    /// Idle and content: blinks now and then, breathes a little.
    pub fn idle(mood: Mood, t: f64) -> Self {
        let mut f = Face::new(mood);
        f.blink = if mood == Mood::Sleepy { 0.0 } else { blink(t, 3.7) };
        f.lift = ((t * 1.8).sin() * 1.2) as f32;
        f
    }

    /// Hopping with joy.
    pub fn cheering(t: f64) -> Self {
        let mut f = Face::new(Mood::Excited);
        f.lift = -((t * 5.0).sin().abs() * 5.0) as f32;
        f
    }
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn search_gaze(t: f64) -> f32 {
    let p = ((t % 3.2) / 3.2) as f32;
    match p {
        p if p < 0.15 => -1.0,
        p if p < 0.5 => -1.0 + 2.0 * smoothstep((p - 0.15) / 0.35),
        p if p < 0.65 => 1.0,
        p => 1.0 - 2.0 * smoothstep((p - 0.65) / 0.35),
    }
}

/// A quick blink every `period` seconds.
pub fn blink(t: f64, period: f64) -> f32 {
    let p = t % period;
    if p < 0.16 { 1.0 - ((p / 0.08) as f32 - 1.0).abs() } else { 0.0 }
}

/// "…" that grows from one to three dots.
pub fn dots(t: f64) -> &'static str {
    match ((t * 2.0) as i64) % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    }
}

fn arc(center: Pos2, r: f32, from_deg: f32, to_deg: f32) -> Vec<Pos2> {
    (0..=16)
        .map(|i| {
            let a = (from_deg + (to_deg - from_deg) * i as f32 / 16.0) * PI / 180.0;
            pos2(center.x + r * a.cos(), center.y + r * a.sin())
        })
        .collect()
}

/// The theme the window shows; set by the settings window every frame.
static THEME: AtomicU8 = AtomicU8::new(0);

pub fn set_theme(t: Theme) {
    THEME.store(Theme::ALL.iter().position(|x| *x == t).unwrap_or(0) as u8, Ordering::Relaxed);
}

pub fn theme() -> Theme {
    Theme::ALL.get(THEME.load(Ordering::Relaxed) as usize).copied().unwrap_or_default()
}

/// The current theme's mascot.
pub fn paint(painter: &egui::Painter, rect: Rect, face: Face) {
    paint_as(painter, rect, face, theme());
}

/// A theme's mascot, whatever the window shows (for the theme previews).
pub fn paint_as(painter: &egui::Painter, rect: Rect, face: Face, theme: Theme) {
    let p = theme.pal();
    match theme.mascot() {
        Mascot::Robot => paint_robot(painter, rect, face, p),
        Mascot::Critter => paint_critter(painter, rect, face, p),
        Mascot::Term => paint_term(painter, rect, face, p),
        Mascot::Battery => paint_battery(painter, rect, face, p),
        Mascot::Panda => paint_panda(painter, rect, face, p),
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Skin, worried skin, light and deep shade of the robot.
fn robot_skin(p: &Pal) -> (Color32, Color32, Color32, Color32) {
    if p.skin == PEACH {
        return (PEACH, PEACH_WARM, PEACH_LIGHT, PEACH_DEEP);
    }
    (p.skin, mix(p.skin, p.red, 0.3), mix(p.skin, Color32::WHITE, 0.55), mix(p.skin, p.ink, 0.27))
}

fn zzz(painter: &egui::Painter, at: Pos2, s: f32, color: Color32) {
    painter.text(at, egui::Align2::CENTER_CENTER, "z", egui::FontId::proportional((s * 0.2).max(8.0)), color);
}

fn sweat(painter: &egui::Painter, at: Pos2, s: f32) {
    painter.circle_filled(at, s * 0.035, DROP);
    painter.add(Shape::convex_polygon(
        vec![at + vec2(-s * 0.03, -s * 0.01), at + vec2(0.0, -s * 0.07), at + vec2(s * 0.03, -s * 0.01)],
        DROP,
        Stroke::NONE,
    ));
}

fn shadow(painter: &egui::Painter, rect: Rect, face: Face, s: f32) {
    let shadow_w = s * (0.56 + face.lift.min(0.0) / s);
    painter.add(Shape::ellipse_filled(
        pos2(rect.center().x, rect.center().y + s * 0.47),
        vec2(shadow_w / 2.0, s * 0.03),
        Color32::from_black_alpha(60),
    ));
}

/// The blocky pixel critter (Claude theme).
fn paint_critter(painter: &egui::Painter, rect: Rect, face: Face, p: &Pal) {
    let s = rect.width().min(rect.height());
    shadow(painter, rect, face, s);
    let px = (s / 13.0).floor().max(2.0);
    let o = rect.center() - vec2(6.0 * px, 4.0 * px - px * 0.5 - face.lift);
    let body = p.accent;
    let cell = |x: f32, y: f32, w: f32, h: f32, c: Color32| {
        painter.rect_filled(Rect::from_min_size(o + vec2(x * px, y * px), vec2(w * px, h * px)), 0.0, c);
    };
    cell(2.0, 1.0, 8.0, 5.0, body);
    match face.mood {
        Mood::Excited => {
            cell(0.0, 2.0, 2.0, 1.0, body);
            cell(10.0, 2.0, 2.0, 1.0, body);
            cell(0.0, 1.0, 1.0, 1.0, body);
            cell(11.0, 1.0, 1.0, 1.0, body);
        }
        Mood::Sleepy => {
            cell(1.0, 4.0, 1.0, 1.0, body);
            cell(10.0, 4.0, 1.0, 1.0, body);
        }
        _ => {
            cell(0.0, 3.0, 2.0, 1.0, body);
            cell(10.0, 3.0, 2.0, 1.0, body);
        }
    }
    for lx in [2.0, 4.0, 7.0, 9.0] {
        cell(lx, 6.0, 1.0, 2.0, body);
    }
    let g = (face.look * 1.2).round().clamp(-1.0, 1.0);
    for ex in [3.0 + g, 7.0 + g] {
        match face.mood {
            Mood::Sleepy => cell(ex, 3.0, 2.0, 1.0, p.ink),
            Mood::Excited => {
                cell(ex, 3.0, 1.0, 1.0, p.ink);
                cell(ex + 1.0, 2.0, 1.0, 1.0, p.ink);
                cell(ex + 2.0, 3.0, 1.0, 1.0, p.ink);
            }
            _ if face.blink > 0.5 => cell(ex, 3.0, 2.0, 1.0, p.ink),
            Mood::Worried => cell(ex + 1.0, 2.0, 1.0, 1.0, p.ink),
            _ => cell(ex + 1.0, 2.0, 1.0, 2.0, p.ink),
        }
    }
    match face.mood {
        Mood::Worried => sweat(painter, o + vec2(11.0 * px, 1.5 * px), s),
        Mood::Sleepy => zzz(painter, o + vec2(11.0 * px, 0.0), s, p.muted),
        _ => {}
    }
}

/// A terminal window with a face of prompt characters (Codex theme).
fn paint_term(painter: &egui::Painter, rect: Rect, face: Face, p: &Pal) {
    let s = rect.width().min(rect.height());
    shadow(painter, rect, face, s);
    let c = rect.center() + vec2(0.0, s * 0.04 + face.lift);
    let (w, h) = (s * 0.88, s * 0.72);
    let win = Rect::from_center_size(c, vec2(w, h));
    let fg = match face.mood {
        Mood::Worried => p.red,
        Mood::Sleepy => p.muted,
        _ => p.accent,
    };
    let lw = (s * 0.045).max(1.5);
    let st = Stroke::new(lw, fg);
    painter.rect(win, CornerRadius::same((s * 0.1) as u8), p.ink, st, egui::StrokeKind::Inside);
    let by = win.top() + h * 0.2;
    painter.line_segment([pos2(win.left() + 1.0, by), pos2(win.right() - 1.0, by)], Stroke::new(lw * 0.5, fg.gamma_multiply(0.6)));
    for i in 0..3 {
        let a = if i == 0 { 1.0 } else { 0.5 };
        painter.circle_filled(pos2(win.left() + w * (0.13 + 0.1 * i as f32), win.top() + h * 0.11), s * 0.025, fg.gamma_multiply(a));
    }
    let fy = by + (win.bottom() - by) * 0.42;
    let gaze = face.look.clamp(-1.0, 1.0) * w * 0.06;
    let (ew, eh) = (s * 0.1, s * 0.16);
    for side in [-1.0f32, 1.0] {
        let ex = c.x + side * w * 0.2 + gaze;
        let flat = || {
            painter.line_segment([pos2(ex - ew * 0.55, fy), pos2(ex + ew * 0.55, fy)], st);
        };
        match face.mood {
            Mood::Sleepy => flat(),
            Mood::Excited => {
                let d = -side;
                let tip = pos2(ex + d * ew / 2.0, fy);
                painter.add(Shape::line(vec![pos2(ex - d * ew / 2.0, fy - eh / 2.0), tip, pos2(ex - d * ew / 2.0, fy + eh / 2.0)], st));
            }
            _ if face.blink > 0.5 => flat(),
            Mood::Happy => {
                let tip = pos2(ex, fy - eh * 0.3);
                painter.add(Shape::line(vec![pos2(ex - ew * 0.6, fy + eh * 0.15), tip, pos2(ex + ew * 0.6, fy + eh * 0.15)], st));
            }
            Mood::Worried => {
                painter.rect_filled(Rect::from_center_size(pos2(ex, fy), vec2(ew * 0.7, ew * 0.7)), 1.0, fg);
            }
            Mood::Neutral => {
                painter.rect_filled(Rect::from_center_size(pos2(ex, fy), vec2(ew * 0.8, eh)), 1.0, fg);
            }
        }
    }
    let my = fy + s * 0.15;
    match face.mood {
        Mood::Worried => {
            let pts: Vec<Pos2> =
                (0..=12).map(|i| i as f32 / 12.0).map(|f| pos2(c.x - s * 0.1 + f * s * 0.2, my + (f * PI * 2.0).sin() * s * 0.02)).collect();
            painter.add(Shape::line(pts, st));
        }
        Mood::Excited => {
            painter.rect_filled(Rect::from_center_size(pos2(c.x, my), vec2(s * 0.14, s * 0.08)), CornerRadius::same((s * 0.03) as u8), fg);
        }
        Mood::Sleepy => zzz(painter, pos2(win.right() - s * 0.08, win.top() - s * 0.02), s, p.muted),
        _ => {
            painter.line_segment([pos2(c.x - s * 0.06, my), pos2(c.x + s * 0.08, my)], st);
        }
    }
}

/// A battery with a face (Volt theme); `charge` comes from the face's mood.
fn paint_battery(painter: &egui::Painter, rect: Rect, face: Face, p: &Pal) {
    let s = rect.width().min(rect.height());
    shadow(painter, rect, face, s);
    let c = rect.center() + vec2(0.0, s * 0.06 + face.lift);
    let (w, h) = (s * 0.56, s * 0.78);
    let body = Rect::from_center_size(c, vec2(w, h));
    let lw = (s * 0.045).max(1.5);
    let nub = Rect::from_center_size(pos2(c.x, body.top() - s * 0.03), vec2(w * 0.4, s * 0.08));
    painter.rect_filled(nub, CornerRadius::same((s * 0.02) as u8), p.text);
    painter.rect(body, CornerRadius::same((s * 0.1) as u8), mix(p.card, p.text, 0.16), Stroke::new(lw, p.text), egui::StrokeKind::Inside);
    let (charge, col) = match face.mood {
        Mood::Happy | Mood::Excited => (0.8, p.green),
        Mood::Neutral => (0.5, p.amber),
        Mood::Worried => (0.15, p.red),
        Mood::Sleepy => (0.45, p.green.gamma_multiply(0.5)),
    };
    let inner = body.shrink(lw + 1.0);
    let fill = Rect::from_min_max(pos2(inner.left(), inner.bottom() - inner.height() * charge), inner.max);
    painter.rect_filled(fill, CornerRadius::same((s * 0.05) as u8), col);
    let ink = Stroke::new((lw - 0.5).max(1.2), p.ink);
    let ey = body.top() + h * 0.36;
    let ew = s * 0.07;
    let gaze = face.look.clamp(-1.0, 1.0) * w * 0.08;
    for side in [-1.0f32, 1.0] {
        let e = pos2(c.x + side * w * 0.22 + gaze, ey);
        if face.mood == Mood::Sleepy || face.blink > 0.5 {
            painter.add(Shape::line(arc(e - vec2(0.0, ew * 0.4), ew * 0.7, 25.0, 155.0), ink));
            continue;
        }
        let eh = if face.mood == Mood::Excited { s * 0.13 } else { s * 0.11 };
        painter.rect_filled(Rect::from_center_size(e, vec2(ew, eh)), CornerRadius::same((ew / 2.0) as u8), p.ink);
        painter.circle_filled(e + vec2(ew * 0.18, -eh * 0.2), ew * 0.25, Color32::from_white_alpha(220));
    }
    let my = body.top() + h * 0.56;
    match face.mood {
        Mood::Happy => {
            painter.add(Shape::line(arc(pos2(c.x, my - s * 0.06), s * 0.08, 30.0, 150.0), ink));
        }
        Mood::Excited => {
            painter.add(Shape::convex_polygon(arc(pos2(c.x, my - s * 0.03), s * 0.085, 0.0, 180.0), p.ink, Stroke::NONE));
        }
        Mood::Neutral => {
            painter.line_segment([pos2(c.x - s * 0.06, my), pos2(c.x + s * 0.06, my)], ink);
        }
        Mood::Worried => {
            painter.add(Shape::line(arc(pos2(c.x, my + s * 0.06), s * 0.07, 210.0, 330.0), ink));
            sweat(painter, pos2(body.right() + s * 0.07, body.top() + s * 0.15), s);
        }
        Mood::Sleepy => {
            painter.circle_filled(pos2(c.x, my), s * 0.025, p.ink);
            zzz(painter, pos2(body.right() + s * 0.05, body.top()), s, p.muted);
        }
    }
}

/// The panda (Panda theme).
fn paint_panda(painter: &egui::Painter, rect: Rect, face: Face, p: &Pal) {
    let s = rect.width().min(rect.height());
    shadow(painter, rect, face, s);
    let ink = p.ink;
    let c = rect.center() + vec2(0.0, s * 0.06 + face.lift);
    let (w, h) = (s * 0.84, s * 0.72);
    for side in [-1.0f32, 1.0] {
        painter.circle_filled(pos2(c.x + side * w * 0.36, c.y - h * 0.38), s * 0.14, ink);
    }
    let head = Rect::from_center_size(c, vec2(w, h));
    painter.rect(head, CornerRadius::same((s * 0.34) as u8), Color32::WHITE, Stroke::new((s * 0.035).max(1.2), ink), egui::StrokeKind::Middle);
    let ey = c.y - h * 0.06;
    let gaze = face.look.clamp(-1.0, 1.0) * w * 0.04;
    for side in [-1.0f32, 1.0] {
        let ex = c.x + side * w * 0.2;
        painter.circle_filled(pos2(ex, ey), s * 0.1, ink);
        painter.circle_filled(pos2(ex + side * s * 0.035, ey + s * 0.04), s * 0.09, ink);
        let e = pos2(ex + gaze, ey);
        if face.mood == Mood::Sleepy || face.blink > 0.5 {
            painter.add(Shape::line(arc(e - vec2(0.0, s * 0.02), s * 0.045, 25.0, 155.0), Stroke::new((s * 0.025).max(1.0), Color32::WHITE)));
        } else {
            let r = if face.mood == Mood::Excited { s * 0.055 } else { s * 0.045 };
            painter.circle_filled(e, r, Color32::WHITE);
            painter.circle_filled(e + vec2(s * 0.01, s * 0.008), r * 0.6, ink);
            painter.circle_filled(e + vec2(s * 0.018, -s * 0.012), r * 0.3, Color32::WHITE);
        }
        if face.mood == Mood::Worried {
            let y = ey - s * 0.15;
            painter.line_segment([pos2(ex - side * s * 0.08, y - s * 0.03), pos2(ex + side * s * 0.06, y)], Stroke::new((s * 0.03).max(1.0), ink));
        }
    }
    if !matches!(face.mood, Mood::Worried | Mood::Sleepy) {
        for side in [-1.0f32, 1.0] {
            painter.add(Shape::ellipse_filled(pos2(c.x + side * w * 0.33, c.y + h * 0.16), vec2(s * 0.06, s * 0.03), BLUSH));
        }
    }
    let ny = c.y + h * 0.12;
    painter.add(Shape::ellipse_filled(pos2(c.x, ny), vec2(s * 0.05, s * 0.03), ink));
    let m = ny + s * 0.07;
    let mouth = Stroke::new((s * 0.03).max(1.2), ink);
    match face.mood {
        Mood::Happy => {
            for side in [-1.0f32, 1.0] {
                painter.add(Shape::line(arc(pos2(c.x + side * s * 0.04, m - s * 0.02), s * 0.04, 20.0, 160.0), mouth));
            }
        }
        Mood::Excited => {
            painter.add(Shape::convex_polygon(arc(pos2(c.x, m - s * 0.02), s * 0.07, 0.0, 180.0), ink, Stroke::NONE));
            painter.add(Shape::ellipse_filled(pos2(c.x, m + s * 0.03), vec2(s * 0.035, s * 0.015), TONGUE));
        }
        Mood::Neutral => {
            painter.line_segment([pos2(c.x - s * 0.05, m), pos2(c.x + s * 0.05, m)], mouth);
        }
        Mood::Worried => {
            painter.add(Shape::line(arc(pos2(c.x, m + s * 0.05), s * 0.05, 210.0, 330.0), mouth));
            sweat(painter, pos2(head.right() - w * 0.08, head.top() + h * 0.25), s);
        }
        Mood::Sleepy => {
            painter.circle_stroke(pos2(c.x, m), s * 0.025, mouth);
            zzz(painter, pos2(head.right() - s * 0.06, head.top() - s * 0.02), s, p.muted);
        }
    }
}

/// The helper robot (Rusty and Synthwave).
fn paint_robot(painter: &egui::Painter, rect: Rect, face: Face, p: &Pal) {
    let s = rect.width().min(rect.height());
    let (base_skin, warm_skin, light_skin, deep_skin) = robot_skin(p);
    let cocoa = p.ink;
    let outline = Stroke::new((s * 0.028).max(1.2), cocoa);

    // Head sits a little low so the antenna fits above it.
    let c = rect.center() + vec2(0.0, s * 0.07 + face.lift);
    let (w, h) = (s * 0.8, s * 0.7);
    let head = Rect::from_center_size(c, vec2(w, h));

    // soft shadow that shrinks while the buddy is up in the air
    let shadow_w = s * (0.56 + face.lift.min(0.0) / s);
    painter.add(Shape::ellipse_filled(
        pos2(rect.center().x, rect.center().y + s * 0.47),
        vec2(shadow_w / 2.0, s * 0.03),
        Color32::from_black_alpha(60),
    ));

    // antenna: sways with the gaze, its light shows the mood
    let base = pos2(c.x, head.top() + s * 0.01);
    let sway = face.look * 0.35;
    let tip = base + vec2(sway.sin(), -sway.cos()) * s * 0.15;
    painter.line_segment([base, tip], Stroke::new((s * 0.03).max(1.2), cocoa));
    let bulb = match face.mood {
        Mood::Happy => MINT,
        Mood::Excited => SUN,
        Mood::Worried => p.red,
        Mood::Sleepy => SLATE,
        Mood::Neutral => light_skin,
    };
    if matches!(face.mood, Mood::Happy | Mood::Excited) {
        painter.circle_filled(tip, s * 0.1, bulb.gamma_multiply(0.25));
    }
    painter.circle(tip, s * 0.055, bulb, outline);

    // ear bolts on both sides
    for side in [-1.0f32, 1.0] {
        let ear = Rect::from_center_size(pos2(c.x + side * w * 0.5, c.y + s * 0.02), vec2(s * 0.09, s * 0.2));
        painter.rect(ear, CornerRadius::same((s * 0.04) as u8), deep_skin, outline, egui::StrokeKind::Middle);
    }

    // head with a dark outline and a glossy highlight
    let skin = if face.mood == Mood::Worried { warm_skin } else { base_skin };
    let radius = CornerRadius::same((s * 0.22) as u8);
    painter.rect(head, radius, skin, outline, egui::StrokeKind::Middle);
    let shade = Rect::from_min_max(pos2(head.left() + w * 0.12, head.bottom() - h * 0.16), pos2(head.right() - w * 0.12, head.bottom() - h * 0.06));
    painter.rect_filled(shade, CornerRadius::same((s * 0.04) as u8), deep_skin.gamma_multiply(0.35));
    painter.add(Shape::ellipse_filled(
        pos2(head.left() + w * 0.27, head.top() + h * 0.15),
        vec2(w * 0.13, h * 0.055),
        Color32::from_white_alpha(70),
    ));
    painter.circle_filled(pos2(head.left() + w * 0.46, head.top() + h * 0.13), s * 0.018, Color32::from_white_alpha(80));

    // eyes
    let ew = s * 0.12;
    let open_h = if face.mood == Mood::Excited { s * 0.19 } else { s * 0.17 };
    let gaze = face.look.clamp(-1.0, 1.0) * w * 0.08;
    let eye_y = c.y - h * 0.07;
    for side in [-1.0f32, 1.0] {
        let center = pos2(c.x + side * w * 0.2 + gaze, eye_y);
        if face.mood == Mood::Sleepy {
            // closed, curved like a resting smile
            painter.add(Shape::line(arc(center - vec2(0.0, ew * 0.35), ew * 0.6, 25.0, 155.0), outline));
            continue;
        }
        let eh = (open_h * (1.0 - face.blink)).max(s * 0.025);
        let eye = Rect::from_center_size(center, vec2(ew, eh));
        painter.rect_filled(eye, CornerRadius::same((ew / 2.0) as u8), cocoa);
        if eh > ew * 0.9 {
            painter.circle_filled(center + vec2(ew * 0.16, -eh * 0.22), ew * 0.24, Color32::from_white_alpha(235));
            painter.circle_filled(center + vec2(-ew * 0.14, eh * 0.22), ew * 0.11, Color32::from_white_alpha(150));
        }
        if face.mood == Mood::Worried {
            // brows tilted up towards the middle
            let y = eye_y - open_h * 0.75;
            let inner = pos2(center.x - side * ew * 0.7, y - s * 0.035);
            let outer = pos2(center.x + side * ew * 0.6, y);
            painter.line_segment([inner, outer], outline);
        }
    }

    // blush
    if face.mood != Mood::Worried {
        for side in [-1.0f32, 1.0] {
            painter.add(Shape::ellipse_filled(pos2(c.x + side * w * 0.33, c.y + h * 0.1), vec2(s * 0.07, s * 0.04), BLUSH));
        }
    }

    // mouth
    let m = c.y + h * 0.2;
    let mouth = Stroke::new((s * 0.04).max(1.5), cocoa);
    match face.mood {
        Mood::Happy => {
            painter.add(Shape::line(arc(pos2(c.x, m - s * 0.07), s * 0.09, 30.0, 150.0), mouth));
        }
        Mood::Excited => {
            let pts = arc(pos2(c.x, m - s * 0.035), s * 0.1, 0.0, 180.0);
            painter.add(Shape::convex_polygon(pts, cocoa, Stroke::NONE));
            painter.add(Shape::ellipse_filled(pos2(c.x, m + s * 0.035), vec2(s * 0.05, s * 0.025), TONGUE));
        }
        Mood::Worried => {
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let f = i as f32 / 12.0;
                    pos2(c.x - s * 0.08 + f * s * 0.16, m + (f * PI * 2.0).sin() * s * 0.015)
                })
                .collect();
            painter.add(Shape::line(pts, mouth));
        }
        Mood::Neutral => {
            painter.add(Shape::line(arc(pos2(c.x, m - s * 0.2), s * 0.2, 72.0, 108.0), mouth));
        }
        Mood::Sleepy => {
            painter.circle_stroke(pos2(c.x, m), s * 0.028, mouth);
            painter.text(
                pos2(head.right() - w * 0.02, head.top() - s * 0.04),
                egui::Align2::CENTER_CENTER,
                "z",
                egui::FontId::proportional((s * 0.2).max(8.0)),
                SLATE,
            );
        }
    }
}

/// Allocates a square and paints the face into it.
pub fn show(ui: &mut egui::Ui, size: f32, face: Face) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    paint(ui.painter(), rect, face);
    response
}
