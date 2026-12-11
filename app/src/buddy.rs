//! The buddy face, drawn with egui shapes so it can move: it looks around while
//! searching, blinks, bounces when happy. Same proportions as the display's face.

use std::f32::consts::PI;

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, pos2, vec2};

const PEACH: Color32 = Color32::from_rgb(0xF2, 0xB9, 0x8E);
const PEACH_WARM: Color32 = Color32::from_rgb(0xF0, 0xA2, 0x7E);
const COCOA: Color32 = Color32::from_rgb(0x3A, 0x2A, 0x20);
const BLUSH: Color32 = Color32::from_rgba_premultiplied(0x8C, 0x52, 0x49, 0x99);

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

pub fn paint(painter: &egui::Painter, rect: Rect, face: Face) {
    let s = rect.width().min(rect.height());
    let c = rect.center() + vec2(0.0, face.lift);
    let body = Rect::from_center_size(c, vec2(s, s) * 0.9);

    // soft shadow that shrinks while the face is up in the air
    let shadow_w = s * (0.62 + face.lift.min(0.0) / s);
    painter.add(Shape::ellipse_filled(
        pos2(rect.center().x, rect.center().y + s * 0.47),
        vec2(shadow_w / 2.0, s * 0.035),
        Color32::from_black_alpha(70),
    ));

    let skin = if face.mood == Mood::Worried { PEACH_WARM } else { PEACH };
    painter.rect_filled(body, CornerRadius::same((s * 0.27) as u8), skin);

    // eyes
    let ew = s * 0.11;
    let open_h = if face.mood == Mood::Excited { s * 0.24 } else { s * 0.21 };
    let closed = face.mood == Mood::Sleepy;
    let eh = if closed { s * 0.025 } else { (open_h * (1.0 - face.blink)).max(s * 0.025) };
    let gaze = face.look.clamp(-1.0, 1.0) * s * 0.09;
    for side in [-1.0f32, 1.0] {
        let center = c + vec2(side * s * 0.18 + gaze, -s * 0.08);
        let eye = Rect::from_center_size(center, vec2(ew, eh));
        painter.rect_filled(eye, CornerRadius::same((ew / 2.0) as u8), COCOA);
        if face.mood == Mood::Excited && face.blink < 0.5 {
            painter.circle_filled(center + vec2(ew * 0.18, -eh * 0.22), ew * 0.22, Color32::from_white_alpha(220));
        }
    }

    // blush
    if face.mood != Mood::Sleepy {
        for side in [-1.0f32, 1.0] {
            painter.circle_filled(c + vec2(side * s * 0.29, s * 0.11), s * 0.07, BLUSH);
        }
    }

    // mouth
    let stroke = Stroke::new((s * 0.045).max(1.5), COCOA);
    match face.mood {
        Mood::Happy => {
            painter.add(Shape::line(arc(c + vec2(0.0, s * 0.04), s * 0.15, 25.0, 155.0), stroke));
        }
        Mood::Excited => {
            let pts = arc(c + vec2(0.0, s * 0.1), s * 0.12, 0.0, 180.0);
            painter.add(Shape::convex_polygon(pts, COCOA, Stroke::NONE));
        }
        Mood::Worried => {
            painter.add(Shape::line(arc(c + vec2(0.0, s * 0.3), s * 0.13, 210.0, 330.0), stroke));
        }
        Mood::Neutral | Mood::Sleepy => {
            let y = c.y + s * 0.17;
            painter.line_segment([pos2(c.x - s * 0.1, y), pos2(c.x + s * 0.1, y)], stroke);
        }
    }
}

/// Allocates a square and paints the face into it.
pub fn show(ui: &mut egui::Ui, size: f32, face: Face) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    paint(ui.painter(), rect, face);
    response
}
