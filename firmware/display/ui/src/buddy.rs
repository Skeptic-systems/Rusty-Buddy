//! A little helper robot, drawn in one go so it can move smoothly: outlined head, ear
//! bolts, an antenna whose light shows the mood, shiny eyes. Same design as the face in
//! the desktop app. One timer drives all idle motion.

use core::ffi::c_void;

use libm::{cosf, fmodf, sinf};

use crate::app::*;
use crate::lv::*;
use crate::pal::{self, Mascot};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Happy,
    Excited,
    Neutral,
    Worried,
    Sleepy,
}

mod bpal {
    pub const BLUSH: u32 = 0xE98A7A;
    pub const TONGUE: u32 = 0xE8737A;
    pub const MINT: u32 = 0x8CE0A6;
    pub const SUN: u32 = 0xFFD26A;
    pub const SLATE: u32 = 0x8E939C;
    pub const DROP: u32 = 0x8FD3FF;
}

pub struct Buddy {
    pub face: Obj,
    /// Only animated while this screen is shown.
    pub screen: Obj,
    pub mood: Mood,
    pub size: i32,
    /// Gaze, -100 (left) ..= 100 (right).
    pub look: i32,
    /// Mid-blink.
    pub closed: bool,
    /// Animation clock in ms.
    pub t: u32,
    /// px, negative = up.
    pub hop: i32,
    pub breath: i32,
    /// Antenna spring, 0..100, decays.
    pub wiggle: i32,
    /// Antenna light flash, 0..255, decays.
    pub ping: i32,
    /// lv_tick time; shows the excited face until then.
    pub excited_until: u32,
}

impl Buddy {
    pub const fn new() -> Self {
        Self {
            face: core::ptr::null_mut(),
            screen: core::ptr::null_mut(),
            mood: Mood::Sleepy,
            size: 32,
            look: 0,
            closed: false,
            t: 0,
            hop: 0,
            breath: 0,
            wiggle: 0,
            ping: 0,
            excited_until: 0,
        }
    }
}

pub static BUDDY: G<Buddy> = G::new(Buddy::new());
pub static SEARCH_BUDDY: G<Buddy> = G::new(Buddy::new());

pub fn shown_mood(b: &Buddy) -> Mood {
    if b.excited_until != 0 && (b.excited_until.wrapping_sub(tick()) as i32) > 0 {
        return Mood::Excited;
    }
    b.mood
}

fn area_at(cx: f32, cy: f32, w: f32, h: f32) -> lv_area_t {
    area(
        lround(cx - w / 2.0),
        lround(cy - h / 2.0),
        lround(cx + w / 2.0) - 1,
        lround(cy + h / 2.0) - 1,
    )
}

/// The helper robot: antenna with a mood light, ear bolts, shiny eyes.
fn draw_robot(layer: Layer, b: &Buddy, a: &lv_area_t, mood: Mood) {
    let s = aw(a) as f32;
    let (ox, oy) = (a.x1 as f32, a.y1 as f32);
    let big = s >= 48.0;
    let line = lround(s * 0.032).max(1);
    let t = b.t as f32;
    let k = skin();

    // Head sits a little low so the antenna fits above it.
    let (cx, cy) = (ox + s * 0.5, oy + s * 0.6);
    let (w, h) = (s * 0.8, s * 0.66);
    let head = area_at(cx, cy, w, h);

    // antenna: follows the gaze, sways a little, springs after a hop or a tap
    let sway = b.look as f32 / 100.0 * 0.35
        + sinf(t * 0.0026) * 0.06
        + b.wiggle as f32 / 100.0 * 0.55 * sinf(t * 0.022);
    let (bx, by) = (cx, (head.y1 + line) as f32);
    let len = s * 0.19;
    let tip = ptf(bx + sinf(sway) * len, by - cosf(sway) * len);
    // An outlined stem: plain cocoa would vanish on the dark background.
    draw_line(layer, ptf(bx, by), tip, line + 2, pal::COCOA(), OPA_COVER);
    draw_line(layer, ptf(bx, by), tip, line, k.deep, OPA_COVER);
    let bulb = match mood {
        Mood::Happy => bpal::MINT,
        Mood::Excited => bpal::SUN,
        Mood::Worried => pal::RED(),
        Mood::Sleepy => bpal::SLATE,
        Mood::Neutral => k.light,
    };
    let br = lround(s * 0.055).max(2);
    let mut glow = b.ping;
    if mood == Mood::Happy {
        glow = glow.max(50);
    }
    if mood == Mood::Excited {
        glow = glow.max(90 + (40.0 * sinf(t * 0.012)) as i32);
    }
    if mood == Mood::Worried {
        glow = glow.max(40 + (40.0 * sinf(t * 0.008)) as i32);
    }
    if glow > 0 {
        draw_disc(layer, tip, br * 2, bulb, glow.min(200) as u8);
    }
    draw_disc(layer, tip, br + line, pal::COCOA(), OPA_COVER);
    let bulb_opa = if mood == Mood::Sleepy {
        (150.0 + 60.0 * sinf(t * 0.0015)) as u8
    } else {
        OPA_COVER
    };
    draw_disc(layer, tip, br, bulb, bulb_opa);

    // ear bolts
    for side in [-1.0f32, 1.0] {
        let ear = area_at(cx + side * w * 0.5, cy + s * 0.02, s * 0.1, s * 0.21);
        draw_box(
            layer,
            &ear,
            lround(s * 0.04),
            k.deep,
            OPA_COVER,
            line,
            pal::COCOA(),
        );
    }

    // head with an outline, a shade along the chin and a glossy highlight
    let skin = if mood == Mood::Worried {
        k.warm
    } else {
        k.base
    };
    draw_box(
        layer,
        &head,
        lround(s * 0.21),
        skin,
        OPA_COVER,
        line,
        pal::COCOA(),
    );
    if big {
        let shade = area(
            head.x1 + (w * 0.14) as i32,
            head.y2 - (h * 0.15) as i32,
            head.x2 - (w * 0.14) as i32,
            head.y2 - (h * 0.07) as i32,
        );
        draw_box(layer, &shade, lround(s * 0.04), k.deep, 80, 0, 0);
        draw_box(
            layer,
            &area_at(
                head.x1 as f32 + w * 0.27,
                head.y1 as f32 + h * 0.15,
                w * 0.26,
                h * 0.1,
            ),
            RADIUS_CIRCLE,
            0xFFFFFF,
            70,
            0,
            0,
        );
        draw_disc(
            layer,
            ptf(head.x1 as f32 + w * 0.47, head.y1 as f32 + h * 0.13),
            lround(s * 0.018).max(1),
            0xFFFFFF,
            80,
        );
    }

    // eyes
    let ew = s * 0.12;
    let open_h = if mood == Mood::Excited {
        s * 0.19
    } else {
        s * 0.17
    };
    let gaze = b.look as f32 / 100.0 * w * 0.08;
    let ey = cy - h * 0.08;
    for side in [-1.0f32, 1.0] {
        let ex = cx + side * w * 0.2 + gaze;
        if mood == Mood::Sleepy {
            // closed, curved like a resting smile
            draw_arc(
                layer,
                ptf(ex, ey - ew * 0.35),
                lround(ew * 0.6),
                line,
                25,
                155,
                pal::COCOA(),
                OPA_COVER,
                true,
            );
            continue;
        }
        let eh = if b.closed {
            (s * 0.03).max(2.0)
        } else {
            open_h
        };
        draw_box(
            layer,
            &area_at(ex, ey, ew, eh),
            RADIUS_CIRCLE,
            pal::COCOA(),
            OPA_COVER,
            0,
            0,
        );
        if !b.closed {
            draw_disc(
                layer,
                ptf(ex + ew * 0.16, ey - eh * 0.22),
                lround(ew * 0.24).max(1),
                0xFFFFFF,
                235,
            );
            if big {
                draw_disc(
                    layer,
                    ptf(ex - ew * 0.14, ey + eh * 0.22),
                    lround(ew * 0.11),
                    0xFFFFFF,
                    150,
                );
            }
        }
        if mood == Mood::Worried {
            // brows tilted up towards the middle
            let y = ey - open_h * 0.78;
            draw_line(
                layer,
                ptf(ex - side * ew * 0.7, y - s * 0.035),
                ptf(ex + side * ew * 0.6, y),
                line,
                pal::COCOA(),
                OPA_COVER,
            );
        }
    }

    // blush
    if mood != Mood::Worried {
        for side in [-1.0f32, 1.0] {
            let opa = if mood == Mood::Sleepy { 90 } else { 150 };
            draw_box(
                layer,
                &area_at(cx + side * w * 0.33, cy + h * 0.1, s * 0.14, s * 0.08),
                RADIUS_CIRCLE,
                bpal::BLUSH,
                opa,
                0,
                0,
            );
        }
    }

    // mouth
    let m = cy + h * 0.2;
    let mw = lround(s * 0.04).max(1);
    match mood {
        Mood::Happy => {
            draw_arc(
                layer,
                ptf(cx, m - s * 0.07),
                lround(s * 0.09),
                mw,
                30,
                150,
                pal::COCOA(),
                OPA_COVER,
                true,
            );
        }
        Mood::Excited => {
            let r = lround(s * 0.1);
            draw_arc(
                layer,
                ptf(cx, m - s * 0.035),
                r,
                r,
                0,
                180,
                pal::COCOA(),
                OPA_COVER,
                false,
            );
            if big {
                draw_box(
                    layer,
                    &area_at(cx, m + s * 0.03, s * 0.1, s * 0.045),
                    RADIUS_CIRCLE,
                    bpal::TONGUE,
                    OPA_COVER,
                    0,
                    0,
                );
            }
        }
        Mood::Worried => {
            let mut prev = ptf(cx - s * 0.08, m);
            for i in 1..=8 {
                let f = i as f32 / 8.0;
                let p = ptf(
                    cx - s * 0.08 + f * s * 0.16,
                    m + sinf(f * 6.2832) * s * 0.015,
                );
                draw_line(layer, prev, p, mw, pal::COCOA(), OPA_COVER);
                prev = p;
            }
            sweat(
                layer,
                head.x2 as f32 - w * 0.04,
                head.y1 as f32 + h * 0.12,
                h * 0.3,
                s,
                t,
            );
        }
        Mood::Neutral => {
            draw_line(
                layer,
                ptf(cx - s * 0.07, m),
                ptf(cx + s * 0.07, m),
                mw,
                pal::COCOA(),
                OPA_COVER,
            );
        }
        Mood::Sleepy => {
            draw_arc(
                layer,
                ptf(cx, m),
                lround(s * 0.03).max(2),
                mw,
                0,
                359,
                pal::COCOA(),
                OPA_COVER,
                false,
            );
            zzz(
                layer,
                head.x2 as f32 - s * 0.16,
                head.y1 as f32 - s * 0.02,
                s,
                t,
            );
        }
    }
}

struct Skin {
    base: u32,
    deep: u32,
    warm: u32,
    light: u32,
}

/// The robot's skin and its shades, from the theme.
fn skin() -> Skin {
    let base = pal::t().skin;
    if base == 0xF2B98E {
        // the original peach, shaded by hand
        return Skin {
            base,
            deep: 0xD98E66,
            warm: 0xF0A27E,
            light: 0xFFDDC2,
        };
    }
    Skin {
        base,
        deep: pal::mix(base, pal::COCOA(), 70),
        warm: pal::mix(base, pal::RED(), 80),
        light: pal::mix(base, 0xFFFFFF, 140),
    }
}

/// Two "z" letters floating up from (x, y) and fading.
fn zzz(layer: Layer, x: f32, y: f32, s: f32, t: f32) {
    let font = if s >= 48.0 { f16() } else { f12() };
    let lh = font_height(font);
    for i in 0..2 {
        let k = fmodf(t / 2200.0 + i as f32 * 0.5, 1.0);
        let opa = (230.0
            * if k < 0.2 {
                k / 0.2
            } else {
                1.0 - (k - 0.2) / 0.8
            }) as u8;
        let zx = x + k * s * 0.1;
        let zy = y - k * s * 0.2;
        let za = area(zx as i32, zy as i32 - lh, zx as i32 + lh, zy as i32);
        draw_text(
            layer,
            &za,
            font,
            if pal::light() {
                pal::MUTED()
            } else {
                bpal::SLATE
            },
            opa,
            "z",
            LV_TEXT_ALIGN_AUTO as _,
        );
    }
}

/// A sweat drop sliding down from (x, y) over `fall` pixels.
fn sweat(layer: Layer, x: f32, y: f32, fall: f32, s: f32, t: f32) {
    let k = fmodf(t / 1700.0, 1.0);
    let d = ptf(x, y + fall * k);
    let o = (220.0 * (1.0 - k)) as u8;
    let dr = lround(s * 0.04).max(2);
    draw_line(
        layer,
        pt(d.x, d.y - dr * 2),
        d,
        (dr / 2).max(1),
        bpal::DROP,
        o,
    );
    draw_disc(layer, d, dr, bpal::DROP, o);
}

/// The blocky pixel critter of the Claude theme: a wide body, arms out to the sides,
/// four little legs. Everything snaps to its pixel grid.
fn draw_critter(layer: Layer, b: &Buddy, a: &lv_area_t, mood: Mood) {
    let s = aw(a);
    let t = b.t as f32;
    let px = (s / 13).max(2);
    // 12 x 8 cells, centred
    let x0 = a.x1 + (s - 12 * px) / 2;
    let y0 = a.y1 + (s - 8 * px) / 2 + px / 2;
    let body = pal::PEACH();
    let ink = pal::COCOA();
    let asleep = mood == Mood::Sleepy;
    let opa = if asleep { 200 } else { OPA_COVER };
    let cell = |x: i32, y: i32, w: i32, h: i32, col: u32, o: u8| {
        draw_box(
            layer,
            &area(
                x0 + x * px,
                y0 + y * px,
                x0 + (x + w) * px - 1,
                y0 + (y + h) * px - 1,
            ),
            0,
            col,
            o,
            0,
            0,
        );
    };
    // body
    cell(2, 1, 8, 5, body, opa);
    // arms: out to the sides, up when excited, a little wave when happy
    let wave = mood == Mood::Happy && fmodf(t / 900.0, 2.0) < 0.35;
    match mood {
        Mood::Excited => {
            cell(0, 2, 2, 1, body, opa);
            cell(10, 2, 2, 1, body, opa);
            cell(0, 1, 1, 1, body, opa);
            cell(11, 1, 1, 1, body, opa);
        }
        _ if wave => {
            cell(0, 3, 2, 1, body, opa);
            cell(10, 2, 2, 1, body, opa);
            cell(11, 1, 1, 1, body, opa);
        }
        Mood::Sleepy => {
            cell(1, 4, 1, 1, body, opa);
            cell(10, 4, 1, 1, body, opa);
        }
        _ => {
            cell(0, 3, 2, 1, body, opa);
            cell(10, 3, 2, 1, body, opa);
        }
    }
    // legs: the critter walks on the spot when happy
    let step = (mood == Mood::Happy || mood == Mood::Excited) && fmodf(t / 320.0, 2.0) < 1.0;
    for (i, lx) in [2, 4, 7, 9].iter().enumerate() {
        let short = step && i % 2 == 0;
        cell(*lx, 6, 1, if short { 1 } else { 2 }, body, opa);
    }
    // eyes, following the gaze by one pixel
    let g = if b.look > 40 {
        1
    } else if b.look < -40 {
        -1
    } else {
        0
    };
    for ex in [3 + g, 7 + g] {
        match mood {
            Mood::Sleepy => cell(ex, 3, 2, 1, ink, OPA_COVER),
            Mood::Excited => {
                // happy "^" eyes
                cell(ex, 3, 1, 1, ink, OPA_COVER);
                cell(ex + 1, 2, 1, 1, ink, OPA_COVER);
                cell(ex + 2, 3, 1, 1, ink, OPA_COVER);
            }
            _ if b.closed => cell(ex, 3, 2, 1, ink, OPA_COVER),
            Mood::Worried => cell(ex + 1, 2, 1, 1, ink, OPA_COVER),
            _ => cell(ex + 1, 2, 1, 2, ink, OPA_COVER),
        }
    }
    match mood {
        Mood::Worried => {
            sweat(
                layer,
                (x0 + 11 * px) as f32,
                (y0 + px / 2) as f32,
                (px * 3) as f32,
                s as f32,
                t,
            );
        }
        Mood::Sleepy => zzz(layer, (x0 + 10 * px) as f32, y0 as f32, s as f32, t),
        _ => {}
    }
    // fresh data: a few sparkle pixels above the head
    if b.ping > 0 {
        let o = b.ping.min(255) as u8;
        let spark = pal::mix(body, 0xFFFFFF, 120);
        cell(1, 0, 1, 1, spark, o);
        cell(5, -1, 1, 1, spark, o);
        cell(10, 0, 1, 1, spark, o);
    }
}

/// Chevron (">" with dir 1, "<" with -1) centred on (x, y).
fn chevron(layer: Layer, x: f32, y: f32, w: f32, h: f32, dir: f32, lw: i32, col: u32) {
    let tip = ptf(x + dir * w / 2.0, y);
    draw_line(
        layer,
        ptf(x - dir * w / 2.0, y - h / 2.0),
        tip,
        lw,
        col,
        OPA_COVER,
    );
    draw_line(
        layer,
        tip,
        ptf(x - dir * w / 2.0, y + h / 2.0),
        lw,
        col,
        OPA_COVER,
    );
}

/// The Codex theme's terminal window with a face of prompt characters.
fn draw_term(layer: Layer, b: &Buddy, a: &lv_area_t, mood: Mood) {
    let s = aw(a) as f32;
    let t = b.t as f32;
    let (cx, cy) = (a.x1 as f32 + s * 0.5, a.y1 as f32 + s * 0.54);
    let (w, h) = (s * 0.88, s * 0.72);
    let win = area_at(cx, cy, w, h);
    let lw = lround(s * 0.045).max(2);
    let fg = match mood {
        Mood::Worried => pal::RED(),
        Mood::Sleepy => pal::MUTED(),
        _ => pal::PEACH(),
    };
    // glow while fresh data comes in
    if b.ping > 0 {
        draw_box(
            layer,
            &area(win.x1 - 3, win.y1 - 3, win.x2 + 3, win.y2 + 3),
            lround(s * 0.12),
            fg,
            (b.ping / 4) as u8,
            0,
            0,
        );
    }
    draw_box(
        layer,
        &win,
        lround(s * 0.1),
        pal::COCOA(),
        OPA_COVER,
        lw,
        fg,
    );
    // title bar with three dots
    let bar_h = h * 0.2;
    let by = win.y1 as f32 + bar_h;
    draw_line(
        layer,
        ptf(win.x1 as f32 + 1.0, by),
        ptf(win.x2 as f32 - 1.0, by),
        (lw / 2).max(1),
        fg,
        OPA_60,
    );
    let dr = lround(s * 0.025).max(1);
    for i in 0..3 {
        draw_disc(
            layer,
            ptf(
                win.x1 as f32 + w * (0.13 + 0.1 * i as f32),
                win.y1 as f32 + bar_h * 0.55,
            ),
            dr,
            fg,
            if i == 0 { OPA_COVER } else { OPA_50 },
        );
    }
    // face
    let fy = by + (win.y2 as f32 - by) * 0.42;
    let gaze = b.look as f32 / 100.0 * w * 0.06;
    let (ew, eh) = (s * 0.1, s * 0.16);
    for side in [-1.0f32, 1.0] {
        let ex = cx + side * w * 0.2 + gaze;
        match mood {
            Mood::Sleepy => draw_line(
                layer,
                ptf(ex - ew * 0.6, fy),
                ptf(ex + ew * 0.6, fy),
                lw,
                fg,
                OPA_COVER,
            ),
            Mood::Excited => chevron(layer, ex, fy, ew, eh, -side, lw, fg),
            _ if b.closed => draw_line(
                layer,
                ptf(ex - ew * 0.5, fy),
                ptf(ex + ew * 0.5, fy),
                lw,
                fg,
                OPA_COVER,
            ),
            Mood::Happy => {
                // "^"
                let tip = ptf(ex, fy - eh * 0.3);
                draw_line(
                    layer,
                    ptf(ex - ew * 0.6, fy + eh * 0.15),
                    tip,
                    lw,
                    fg,
                    OPA_COVER,
                );
                draw_line(
                    layer,
                    tip,
                    ptf(ex + ew * 0.6, fy + eh * 0.15),
                    lw,
                    fg,
                    OPA_COVER,
                );
            }
            Mood::Worried => {
                draw_box(
                    layer,
                    &area_at(ex, fy, ew * 0.7, ew * 0.7),
                    1,
                    fg,
                    OPA_COVER,
                    0,
                    0,
                );
            }
            Mood::Neutral => {
                draw_box(
                    layer,
                    &area_at(ex, fy, ew * 0.8, eh),
                    1,
                    fg,
                    OPA_COVER,
                    0,
                    0,
                );
            }
        }
    }
    // mouth: a blinking cursor, a wave when worried
    let my = fy + s * 0.15;
    match mood {
        Mood::Worried => {
            let mut prev = ptf(cx - s * 0.1, my);
            for i in 1..=8 {
                let f = i as f32 / 8.0;
                let p = ptf(cx - s * 0.1 + f * s * 0.2, my + sinf(f * 6.2832) * s * 0.02);
                draw_line(layer, prev, p, (lw - 1).max(1), fg, OPA_COVER);
                prev = p;
            }
        }
        Mood::Excited => {
            draw_box(
                layer,
                &area_at(cx, my - s * 0.01, s * 0.14, s * 0.08),
                lround(s * 0.03),
                fg,
                OPA_COVER,
                0,
                0,
            );
        }
        Mood::Sleepy => {
            zzz(
                layer,
                win.x2 as f32 - s * 0.14,
                win.y1 as f32 + s * 0.04,
                s,
                t,
            );
        }
        _ => {
            if fmodf(t / 530.0, 2.0) < 1.2 {
                draw_line(
                    layer,
                    ptf(cx - s * 0.06, my),
                    ptf(cx + s * 0.08, my),
                    lw,
                    fg,
                    OPA_COVER,
                );
            }
        }
    }
}

/// A battery with a face; its charge is what is left of the tightest limit.
fn draw_battery(layer: Layer, b: &Buddy, a: &lv_area_t, mood: Mood) {
    let s = aw(a) as f32;
    let t = b.t as f32;
    let (cx, cy) = (a.x1 as f32 + s * 0.5, a.y1 as f32 + s * 0.56);
    let (w, h) = (s * 0.56, s * 0.78);
    let body = area_at(cx, cy, w, h);
    let lw = lround(s * 0.045).max(2);
    let outline = pal::TEXT();
    let casing = pal::mix(pal::CARD(), pal::TEXT(), 40);
    // nub
    draw_box(
        layer,
        &area_at(cx, body.y1 as f32 - s * 0.03, w * 0.4, s * 0.08),
        lround(s * 0.02),
        outline,
        OPA_COVER,
        0,
        0,
    );
    draw_box(
        layer,
        &body,
        lround(s * 0.1),
        casing,
        OPA_COVER,
        lw,
        outline,
    );
    // charge, from the bottom
    let used = if st().have_data {
        crate::home::worst_used()
    } else {
        50
    };
    let left = (100 - used).clamp(0, 100) as f32;
    let inner = area(
        body.x1 + lw + 1,
        body.y1 + lw + 1,
        body.x2 - lw - 1,
        body.y2 - lw - 1,
    );
    let ih = ah(&inner) as f32;
    let fill_h = (ih * left / 100.0).max(if left > 0.0 { 3.0 } else { 0.0 });
    let col = crate::widgets::level_color(used);
    if fill_h > 0.0 {
        let fa = area(inner.x1, inner.y2 - fill_h as i32, inner.x2, inner.y2);
        draw_box(
            layer,
            &fa,
            lround(s * 0.05),
            col,
            if mood == Mood::Sleepy {
                OPA_50
            } else {
                OPA_COVER
            },
            0,
            0,
        );
        // a bubble rising through the charge
        if mood != Mood::Sleepy && fill_h > s * 0.12 {
            let k = fmodf(t / 1400.0, 1.0);
            let by = inner.y2 as f32 - k * (fill_h - s * 0.04);
            draw_disc(
                layer,
                ptf(inner.x1 as f32 + w * 0.22, by),
                lround(s * 0.022).max(1),
                0xFFFFFF,
                (120.0 * (1.0 - k)) as u8,
            );
        }
    }
    // a gleam along the left side
    draw_line(
        layer,
        ptf(inner.x1 as f32 + s * 0.04, inner.y1 as f32 + s * 0.05),
        ptf(inner.x1 as f32 + s * 0.04, inner.y1 as f32 + ih * 0.35),
        lround(s * 0.025).max(1),
        0xFFFFFF,
        OPA_40,
    );
    // face
    let ink = pal::COCOA();
    let ey = body.y1 as f32 + h * 0.36;
    let ew = s * 0.07;
    let gaze = b.look as f32 / 100.0 * w * 0.08;
    for side in [-1.0f32, 1.0] {
        let ex = cx + side * w * 0.22 + gaze;
        if mood == Mood::Sleepy || b.closed {
            draw_arc(
                layer,
                ptf(ex, ey - ew * 0.4),
                lround(ew * 0.7),
                lw - 1,
                25,
                155,
                ink,
                OPA_COVER,
                true,
            );
            continue;
        }
        let eh = if mood == Mood::Excited {
            s * 0.13
        } else {
            s * 0.11
        };
        draw_box(
            layer,
            &area_at(ex, ey, ew, eh),
            RADIUS_CIRCLE,
            ink,
            OPA_COVER,
            0,
            0,
        );
        draw_disc(
            layer,
            ptf(ex + ew * 0.18, ey - eh * 0.2),
            lround(ew * 0.25).max(1),
            0xFFFFFF,
            220,
        );
        if mood == Mood::Worried {
            let y = ey - eh * 0.8;
            draw_line(
                layer,
                ptf(ex - side * ew * 0.9, y - s * 0.03),
                ptf(ex + side * ew * 0.7, y),
                (lw - 1).max(1),
                ink,
                OPA_COVER,
            );
        }
    }
    let my = body.y1 as f32 + h * 0.56;
    let mw = (lw - 1).max(1);
    match mood {
        Mood::Happy => draw_arc(
            layer,
            ptf(cx, my - s * 0.06),
            lround(s * 0.08),
            mw,
            30,
            150,
            ink,
            OPA_COVER,
            true,
        ),
        Mood::Excited => {
            let r = lround(s * 0.085);
            draw_arc(
                layer,
                ptf(cx, my - s * 0.03),
                r,
                r,
                0,
                180,
                ink,
                OPA_COVER,
                false,
            );
            // a little lightning bolt beside the battery
            let (zx, zy) = (body.x2 as f32 + s * 0.1, body.y1 as f32 + s * 0.08);
            let col = pal::AMBER();
            draw_line(
                layer,
                ptf(zx + s * 0.04, zy),
                ptf(zx - s * 0.02, zy + s * 0.1),
                mw + 1,
                col,
                OPA_COVER,
            );
            draw_line(
                layer,
                ptf(zx - s * 0.02, zy + s * 0.1),
                ptf(zx + s * 0.03, zy + s * 0.1),
                mw + 1,
                col,
                OPA_COVER,
            );
            draw_line(
                layer,
                ptf(zx + s * 0.03, zy + s * 0.1),
                ptf(zx - s * 0.03, zy + s * 0.2),
                mw + 1,
                col,
                OPA_COVER,
            );
        }
        Mood::Neutral => draw_line(
            layer,
            ptf(cx - s * 0.06, my),
            ptf(cx + s * 0.06, my),
            mw,
            ink,
            OPA_COVER,
        ),
        Mood::Worried => {
            draw_arc(
                layer,
                ptf(cx, my + s * 0.06),
                lround(s * 0.07),
                mw,
                210,
                330,
                ink,
                OPA_COVER,
                true,
            );
            sweat(
                layer,
                body.x2 as f32 + s * 0.06,
                body.y1 as f32 + s * 0.1,
                h * 0.3,
                s,
                t,
            );
        }
        Mood::Sleepy => {
            draw_disc(layer, ptf(cx, my), lround(s * 0.025).max(2), ink, OPA_COVER);
            zzz(layer, body.x2 as f32, body.y1 as f32, s, t);
        }
    }
}

/// The panda of the light theme: round head, ears, eye patches.
fn draw_panda(layer: Layer, b: &Buddy, a: &lv_area_t, mood: Mood) {
    let s = aw(a) as f32;
    let t = b.t as f32;
    let big = s >= 48.0;
    let ink = pal::COCOA();
    let line = lround(s * 0.035).max(1);
    let (cx, cy) = (a.x1 as f32 + s * 0.5, a.y1 as f32 + s * 0.56);
    let (w, h) = (s * 0.84, s * 0.72);
    // ears (behind the head), they twitch when fresh data comes in
    let twitch = if b.ping > 0 {
        b.ping as f32 / 255.0 * s * 0.03
    } else {
        0.0
    };
    for side in [-1.0f32, 1.0] {
        draw_disc(
            layer,
            ptf(cx + side * w * 0.36, cy - h * 0.38 - twitch),
            lround(s * 0.14),
            ink,
            OPA_COVER,
        );
    }
    let head = area_at(cx, cy, w, h);
    draw_box(
        layer,
        &head,
        lround(s * 0.34),
        0xFFFFFF,
        OPA_COVER,
        line,
        ink,
    );
    // eye patches, slanted outwards and down
    let ey = cy - h * 0.06;
    let gaze = b.look as f32 / 100.0 * w * 0.04;
    for side in [-1.0f32, 1.0] {
        let ex = cx + side * w * 0.2;
        draw_disc(layer, ptf(ex, ey), lround(s * 0.1), ink, OPA_COVER);
        draw_disc(
            layer,
            ptf(ex + side * s * 0.035, ey + s * 0.04),
            lround(s * 0.09),
            ink,
            OPA_COVER,
        );
        let px = ex + gaze;
        if mood == Mood::Sleepy || b.closed {
            draw_arc(
                layer,
                ptf(px, ey - s * 0.02),
                lround(s * 0.045),
                (line - 1).max(1),
                25,
                155,
                0xFFFFFF,
                OPA_COVER,
                true,
            );
        } else {
            let r = lround(if mood == Mood::Excited {
                s * 0.055
            } else {
                s * 0.045
            })
            .max(2);
            draw_disc(layer, ptf(px, ey), r, 0xFFFFFF, OPA_COVER);
            draw_disc(
                layer,
                ptf(px + s * 0.01, ey + s * 0.008),
                (r * 6 / 10).max(1),
                ink,
                OPA_COVER,
            );
            if big {
                draw_disc(
                    layer,
                    ptf(px + s * 0.018, ey - s * 0.012),
                    (r / 3).max(1),
                    0xFFFFFF,
                    OPA_COVER,
                );
            }
        }
        if mood == Mood::Worried {
            let y = ey - s * 0.15;
            draw_line(
                layer,
                ptf(ex - side * s * 0.08, y - s * 0.03),
                ptf(ex + side * s * 0.06, y),
                line,
                ink,
                OPA_COVER,
            );
        }
    }
    // blush
    if mood != Mood::Worried && mood != Mood::Sleepy {
        for side in [-1.0f32, 1.0] {
            draw_box(
                layer,
                &area_at(cx + side * w * 0.33, cy + h * 0.16, s * 0.12, s * 0.06),
                RADIUS_CIRCLE,
                bpal::BLUSH,
                120,
                0,
                0,
            );
        }
    }
    // nose
    let ny = cy + h * 0.12;
    draw_box(
        layer,
        &area_at(cx, ny, s * 0.1, s * 0.06),
        RADIUS_CIRCLE,
        ink,
        OPA_COVER,
        0,
        0,
    );
    // mouth
    let m = ny + s * 0.07;
    let mw = (line - 1).max(1);
    match mood {
        Mood::Happy => {
            for side in [-1.0f32, 1.0] {
                draw_arc(
                    layer,
                    ptf(cx + side * s * 0.04, m - s * 0.02),
                    lround(s * 0.04),
                    mw,
                    20,
                    160,
                    ink,
                    OPA_COVER,
                    true,
                );
            }
        }
        Mood::Excited => {
            let r = lround(s * 0.07);
            draw_arc(
                layer,
                ptf(cx, m - s * 0.02),
                r,
                r,
                0,
                180,
                ink,
                OPA_COVER,
                false,
            );
            if big {
                draw_box(
                    layer,
                    &area_at(cx, m + s * 0.03, s * 0.07, s * 0.03),
                    RADIUS_CIRCLE,
                    bpal::TONGUE,
                    OPA_COVER,
                    0,
                    0,
                );
            }
        }
        Mood::Neutral => draw_line(
            layer,
            ptf(cx - s * 0.05, m),
            ptf(cx + s * 0.05, m),
            mw,
            ink,
            OPA_COVER,
        ),
        Mood::Worried => {
            draw_arc(
                layer,
                ptf(cx, m + s * 0.05),
                lround(s * 0.05),
                mw,
                210,
                330,
                ink,
                OPA_COVER,
                true,
            );
            sweat(
                layer,
                head.x2 as f32 - w * 0.08,
                head.y1 as f32 + h * 0.15,
                h * 0.3,
                s,
                t,
            );
        }
        Mood::Sleepy => {
            draw_arc(
                layer,
                ptf(cx, m),
                lround(s * 0.025).max(2),
                mw,
                0,
                359,
                ink,
                OPA_COVER,
                false,
            );
            zzz(layer, head.x2 as f32 - s * 0.12, head.y1 as f32, s, t);
        }
    }
}

unsafe extern "C" fn buddy_draw_cb(e: *mut lv_event_t) {
    let b = unsafe { &*(event_user(e) as *const Buddy) };
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let mood = shown_mood(b);
    match pal::t().mascot {
        Mascot::Robot => draw_robot(layer, b, &a, mood),
        Mascot::Critter => draw_critter(layer, b, &a, mood),
        Mascot::Term => draw_term(layer, b, &a, mood),
        Mascot::Battery => draw_battery(layer, b, &a, mood),
        Mascot::Panda => draw_panda(layer, b, &a, mood),
    }
}

pub fn eyes(b: &mut Buddy, closed: bool) {
    b.closed = closed;
    invalidate(b.face);
}

/// Animation callbacks: `v` is -100..100 for the gaze, pixels for the hop.
pub unsafe extern "C" fn look_anim_cb(var: *mut c_void, v: i32) {
    unsafe { (*(var as *mut Buddy)).look = v };
}

unsafe extern "C" fn hop_anim_cb(var: *mut c_void, v: i32) {
    let b = unsafe { &mut *(var as *mut Buddy) };
    b.hop = v;
    unsafe { lv_obj_set_style_translate_y(b.face, b.hop + b.breath, 0) };
}

pub fn hop(b: &mut Buddy, height: i32, times: u32) {
    unsafe {
        let mut a_raw = Raw::<256>::new();
        let a = a_raw.ptr::<lv_anim_t>();
        lv_anim_init(a);
        lv_anim_set_var(a, b as *mut Buddy as *mut c_void);
        lv_anim_set_exec_cb(a, Some(hop_anim_cb));
        lv_anim_set_values(a, 0, -height);
        lv_anim_set_duration(a, 200);
        lv_anim_set_playback_duration(a, 220);
        lv_anim_set_repeat_count(a, times);
        lv_anim_set_path_cb(a, Some(lv_anim_path_ease_out));
        lv_anim_start(a);
    }
    b.wiggle = 100;
}

pub fn set_mood(b: &mut Buddy, m: Mood) {
    if b.mood != m && !b.face.is_null() {
        b.wiggle = b.wiggle.max(70); // a little "boing" when the mood changes
    }
    b.mood = m;
    b.closed = false;
    invalidate(b.face);
}

/// Tapping the buddy makes it happy for a moment.
pub fn poke(b: &mut Buddy) {
    b.excited_until = tick().wrapping_add(1600);
    b.ping = 255;
    let h = (b.size / 8).max(3);
    hop(b, h, 1);
}

fn buddy_tick(b: &mut Buddy, dt: u32) {
    if b.face.is_null() {
        return;
    }
    b.t = b.t.wrapping_add(dt);
    if b.wiggle > 0 {
        b.wiggle = (b.wiggle - 3).max(0);
    }
    if b.ping > 0 {
        b.ping = (b.ping - 12).max(0);
    }
    if b.excited_until != 0 && (b.excited_until.wrapping_sub(tick()) as i32) <= 0 {
        b.excited_until = 0;
    }
    // breathing: slow and deep when asleep, light otherwise
    let asleep = shown_mood(b) == Mood::Sleepy;
    let period = if asleep { 3600.0 } else { 2400.0 };
    let breath = lround(sinf(b.t as f32 * 6.2832 / period) * if b.size >= 48 { 2.0 } else { 1.0 });
    if breath != b.breath {
        b.breath = breath;
        unsafe { lv_obj_set_style_translate_y(b.face, b.hop + b.breath, 0) };
    }
    if unsafe { lv_screen_active() } == b.screen {
        invalidate(b.face);
    }
}

unsafe extern "C" fn ext_draw_cb(e: *mut lv_event_t) {
    unsafe { lv_event_set_ext_draw_size(e, 4) };
}

unsafe extern "C" fn ticker_cb(_: *mut lv_timer_t) {
    buddy_tick(BUDDY.get(), 40);
    buddy_tick(SEARCH_BUDDY.get(), 40);
}

static TICKER: G<*mut lv_timer_t> = G::new(core::ptr::null_mut());

pub fn create(b: &mut Buddy, parent: Obj, size_px: i32) {
    b.size = size_px;
    b.face = box_(parent);
    b.screen = unsafe { lv_obj_get_screen(parent) };
    size(b.face, size_px, size_px);
    on(
        b.face,
        buddy_draw_cb,
        LV_EVENT_DRAW_MAIN,
        b as *mut Buddy as *mut c_void,
    );
    // The "z" and the glow reach a little past the box.
    on(
        b.face,
        ext_draw_cb,
        LV_EVENT_REFR_EXT_DRAW_SIZE,
        core::ptr::null_mut(),
    );
    unsafe { lv_obj_refresh_ext_draw_size(b.face) };
    if TICKER.get().is_null() {
        *TICKER.get() = unsafe { lv_timer_create(Some(ticker_cb), 40, core::ptr::null_mut()) };
    }
}

pub unsafe extern "C" fn blink_end_cb(t: *mut lv_timer_t) {
    eyes(BUDDY.get(), false);
    let sb = SEARCH_BUDDY.get();
    if !sb.face.is_null() {
        eyes(sb, false);
    }
    unsafe { lv_timer_delete(t) };
}
