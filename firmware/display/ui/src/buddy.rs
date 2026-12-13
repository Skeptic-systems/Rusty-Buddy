//! A little helper robot, drawn in one go so it can move smoothly: outlined head, ear
//! bolts, an antenna whose light shows the mood, shiny eyes. Same design as the face in
//! the desktop app. One timer drives all idle motion.

use core::ffi::c_void;

use libm::{cosf, fmodf, sinf};

use crate::app::*;
use crate::lv::*;
use crate::pal;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Happy,
    Excited,
    Neutral,
    Worried,
    Sleepy,
}

mod bpal {
    pub const PEACH_WARM: u32 = 0xF0A27E;
    pub const PEACH_DEEP: u32 = 0xD98E66;
    pub const PEACH_LIGHT: u32 = 0xFFDDC2;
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

unsafe extern "C" fn buddy_draw_cb(e: *mut lv_event_t) {
    let obj = event_target(e);
    let b = unsafe { &*(event_user(e) as *const Buddy) };
    let layer = event_layer(e);
    let a = coords(obj);
    let s = aw(&a) as f32;
    let (ox, oy) = (a.x1 as f32, a.y1 as f32);
    let mood = shown_mood(b);
    let big = s >= 48.0;
    let line = lround(s * 0.032).max(1);
    let t = b.t as f32;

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
    draw_line(layer, ptf(bx, by), tip, line + 2, pal::COCOA, OPA_COVER);
    draw_line(layer, ptf(bx, by), tip, line, bpal::PEACH_DEEP, OPA_COVER);
    let bulb = match mood {
        Mood::Happy => bpal::MINT,
        Mood::Excited => bpal::SUN,
        Mood::Worried => pal::RED,
        Mood::Sleepy => bpal::SLATE,
        Mood::Neutral => bpal::PEACH_LIGHT,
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
    draw_disc(layer, tip, br + line, pal::COCOA, OPA_COVER);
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
            bpal::PEACH_DEEP,
            OPA_COVER,
            line,
            pal::COCOA,
        );
    }

    // head with an outline, a shade along the chin and a glossy highlight
    let skin = if mood == Mood::Worried {
        bpal::PEACH_WARM
    } else {
        pal::PEACH
    };
    draw_box(
        layer,
        &head,
        lround(s * 0.21),
        skin,
        OPA_COVER,
        line,
        pal::COCOA,
    );
    if big {
        let shade = area(
            head.x1 + (w * 0.14) as i32,
            head.y2 - (h * 0.15) as i32,
            head.x2 - (w * 0.14) as i32,
            head.y2 - (h * 0.07) as i32,
        );
        draw_box(layer, &shade, lround(s * 0.04), bpal::PEACH_DEEP, 80, 0, 0);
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
                pal::COCOA,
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
            pal::COCOA,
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
                pal::COCOA,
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
                pal::COCOA,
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
                pal::COCOA,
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
                draw_line(layer, prev, p, mw, pal::COCOA, OPA_COVER);
                prev = p;
            }
            // a sweat drop slides down the temple
            let k = fmodf(t / 1700.0, 1.0);
            let d = ptf(
                head.x2 as f32 - w * 0.04,
                head.y1 as f32 + h * (0.12 + 0.3 * k),
            );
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
        Mood::Neutral => {
            draw_line(
                layer,
                ptf(cx - s * 0.07, m),
                ptf(cx + s * 0.07, m),
                mw,
                pal::COCOA,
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
                pal::COCOA,
                OPA_COVER,
                false,
            );
            // "z" letters float up and fade
            let font = if big { f16() } else { f12() };
            let lh = font_height(font);
            for i in 0..2 {
                let k = fmodf(t / 2200.0 + i as f32 * 0.5, 1.0);
                let opa = (230.0
                    * if k < 0.2 {
                        k / 0.2
                    } else {
                        1.0 - (k - 0.2) / 0.8
                    }) as u8;
                let zx = head.x2 as f32 - s * 0.16 + k * s * 0.1;
                let zy = head.y1 as f32 - s * 0.02 - k * s * 0.2;
                let za = area(zx as i32, zy as i32 - lh, zx as i32 + lh, zy as i32);
                draw_text(
                    layer,
                    &za,
                    font,
                    bpal::SLATE,
                    opa,
                    "z",
                    LV_TEXT_ALIGN_AUTO as _,
                );
            }
        }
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
