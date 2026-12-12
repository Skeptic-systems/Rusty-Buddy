//! The buddy face, drawn with egui shapes so it can move: it looks around while
//! searching, blinks, bounces when happy. A little helper robot: antenna with a mood light,
//! ear bolts, shiny eyes.

use std::f32::consts::PI;

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, pos2, vec2};

const PEACH: Color32 = Color32::from_rgb(0xF2, 0xB9, 0x8E);
const PEACH_WARM: Color32 = Color32::from_rgb(0xF0, 0xA2, 0x7E);
const COCOA: Color32 = Color32::from_rgb(0x3A, 0x2A, 0x20);
const BLUSH: Color32 = Color32::from_rgba_premultiplied(0x8C, 0x52, 0x49, 0x99);
const PEACH_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xDD, 0xC2);
const PEACH_DEEP: Color32 = Color32::from_rgb(0xD9, 0x8E, 0x66);
const TONGUE: Color32 = Color32::from_rgb(0xE8, 0x73, 0x7A);
const MINT: Color32 = Color32::from_rgb(0x8C, 0xE0, 0xA6);
const SUN: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x6A);
const CORAL: Color32 = Color32::from_rgb(0xE3, 0x6D, 0x5C);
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

pub fn paint(painter: &egui::Painter, rect: Rect, face: Face) {
    let s = rect.width().min(rect.height());
    let outline = Stroke::new((s * 0.028).max(1.2), COCOA);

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
    painter.line_segment([base, tip], Stroke::new((s * 0.03).max(1.2), COCOA));
    let bulb = match face.mood {
        Mood::Happy => MINT,
        Mood::Excited => SUN,
        Mood::Worried => CORAL,
        Mood::Sleepy => SLATE,
        Mood::Neutral => PEACH_LIGHT,
    };
    if matches!(face.mood, Mood::Happy | Mood::Excited) {
        painter.circle_filled(tip, s * 0.1, bulb.gamma_multiply(0.25));
    }
    painter.circle(tip, s * 0.055, bulb, outline);

    // ear bolts on both sides
    for side in [-1.0f32, 1.0] {
        let ear = Rect::from_center_size(pos2(c.x + side * w * 0.5, c.y + s * 0.02), vec2(s * 0.09, s * 0.2));
        painter.rect(ear, CornerRadius::same((s * 0.04) as u8), PEACH_DEEP, outline, egui::StrokeKind::Middle);
    }

    // head with a dark outline and a glossy highlight
    let skin = if face.mood == Mood::Worried { PEACH_WARM } else { PEACH };
    let radius = CornerRadius::same((s * 0.22) as u8);
    painter.rect(head, radius, skin, outline, egui::StrokeKind::Middle);
    let shade = Rect::from_min_max(pos2(head.left() + w * 0.12, head.bottom() - h * 0.16), pos2(head.right() - w * 0.12, head.bottom() - h * 0.06));
    painter.rect_filled(shade, CornerRadius::same((s * 0.04) as u8), PEACH_DEEP.gamma_multiply(0.35));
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
        painter.rect_filled(eye, CornerRadius::same((ew / 2.0) as u8), COCOA);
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
    let mouth = Stroke::new((s * 0.04).max(1.5), COCOA);
    match face.mood {
        Mood::Happy => {
            painter.add(Shape::line(arc(pos2(c.x, m - s * 0.07), s * 0.09, 30.0, 150.0), mouth));
        }
        Mood::Excited => {
            let pts = arc(pos2(c.x, m - s * 0.035), s * 0.1, 0.0, 180.0);
            painter.add(Shape::convex_polygon(pts, COCOA, Stroke::NONE));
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
