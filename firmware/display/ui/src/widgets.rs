//! Widgets shared by the screens: buttons, bars, the usage gauge, tool marks, the
//! tracker's app icon and text formatting.

use alloc::format;
use alloc::string::String;
use core::ffi::c_void;

use crate::app::*;
use crate::lv::*;
use crate::pal;
use crate::strings::S;

pub fn dot(parent: Obj, size_px: i32, color: u32) -> Obj {
    let d = box_(parent);
    size(d, size_px, size_px);
    radius(d, RADIUS_CIRCLE);
    bg(d, color, OPA_COVER);
    d
}

/// Square-ish touch button with a symbol or short text in the middle.
pub const BTN_RADIUS: i32 = 6;
pub fn icon_button(
    parent: Obj,
    w: i32,
    h: i32,
    font: Font,
    color: u32,
    text: &str,
    cb: EventCb,
) -> Obj {
    unsafe {
        let b = lv_obj_create(parent);
        lv_obj_remove_style_all(b);
        lv_obj_set_size(b, w, h);
        lv_obj_set_style_radius(b, BTN_RADIUS, 0);
        lv_obj_set_style_bg_opa(b, OPA_COVER, 0);
        lv_obj_set_style_bg_color(b, c(pal::CARD()), 0);
        lv_obj_set_style_bg_color(b, c(pal::CARD_EDGE()), LV_STATE_PRESSED as u32);
        lv_obj_set_style_border_width(b, 1, 0);
        lv_obj_set_style_border_color(b, c(pal::CARD_EDGE()), 0);
        lv_obj_set_ext_click_area(b, 8);
        on(b, cb, LV_EVENT_CLICKED, core::ptr::null_mut());
        center(label(b, font, color, text));
        b
    }
}

pub fn make_bar(parent: Obj, height: i32) -> Obj {
    unsafe {
        let b = lv_bar_create(parent);
        lv_obj_remove_style_all(b);
        lv_obj_remove_flag(b, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_set_size(b, pct(100), height);
        let main = LV_PART_MAIN as u32;
        let ind = LV_PART_INDICATOR as u32;
        lv_obj_set_style_bg_opa(b, OPA_COVER, main);
        lv_obj_set_style_bg_color(b, c(pal::TRACK()), main);
        lv_obj_set_style_radius(b, height / 2, main);
        lv_obj_set_style_bg_opa(b, OPA_COVER, ind);
        lv_obj_set_style_radius(b, height / 2, ind);
        lv_obj_set_style_anim_duration(b, 600, main);
        lv_bar_set_range(b, 0, 100);
        b
    }
}

/// Traffic light for how full a limit is.
pub const LEVEL_WARN: i32 = 60;
pub const LEVEL_HIGH: i32 = 85;
pub fn level_color(used: i32) -> u32 {
    if used >= LEVEL_HIGH {
        pal::RED()
    } else if used >= LEVEL_WARN {
        pal::AMBER()
    } else {
        pal::GREEN()
    }
}

/// What a gauge or bar shows for a window that is `used` percent full: the part that
/// is left (default) or the part that is used. Colours always follow how full it is.
pub fn shown_value(used: i32) -> i32 {
    if used < 0 {
        return -1;
    }
    let used = used.min(100);
    if st().show_left { 100 - used } else { used }
}

// ------------------------------------------------------------------ gauge --

/// Gauges run clockwise over 270 degrees, from bottom left (135) to bottom right (45).
pub const GAUGE_START: i32 = 135;
pub const GAUGE_SWEEP: i32 = 270;
pub fn gauge_angle(pct: i32) -> i32 {
    GAUGE_START + GAUGE_SWEEP * pct / 100
}

const GAUGE_WIDTH: i32 = 8;

/// Usage gauge, drawn like a marker on a ruler: the track hints the green/amber/red
/// zones and is notched every 10 %, the filled part takes the colour of its level
/// with a light edge, and a dot with a soft halo marks the current value.
unsafe extern "C" fn gauge_draw_cb(e: *mut lv_event_t) {
    let obj = event_target(e);
    let layer = event_layer(e);
    let a = coords(obj);
    let ctr = area_center(&a);
    let w = GAUGE_WIDTH;
    let r = aw(&a) / 2 - 4; // outer edge; room for the halo
    let mid = r - w / 2;
    let used = user_data(obj) as i32; // < 0: unknown
    let shown = shown_value(used);

    let zones = [0, LEVEL_WARN, LEVEL_HIGH, 100];
    for z in 0..3 {
        draw_arc(
            layer,
            ctr,
            r,
            w,
            gauge_angle(zones[z]),
            gauge_angle(zones[z + 1]),
            level_color(zones[z]),
            OPA_30,
            false,
        );
    }
    let mut t = 10;
    while t < 100 {
        if !(shown >= 0 && t <= shown + 3) {
            let ang = gauge_angle(t);
            draw_line(
                layer,
                polar(ctr, r + 1, ang),
                polar(ctr, r - w - 1, ang),
                2,
                pal::CARD(),
                OPA_COVER,
            );
        }
        t += 10;
    }
    if used < 0 {
        return;
    }
    let col = level_color(used);
    let end = gauge_angle(shown);
    draw_arc(
        layer,
        ctr,
        r,
        w,
        GAUGE_START,
        end.max(GAUGE_START + 2),
        col,
        OPA_COVER,
        true,
    );
    // light edge along the outside, like the bright caps on the cost bars
    draw_arc(
        layer,
        ctr,
        r,
        2,
        GAUGE_START + 3,
        end - 2,
        lighten(col, OPA_40),
        OPA_70,
        true,
    );
    let knob = polar(ctr, mid, end);
    draw_disc(layer, knob, w / 2 + 4, col, OPA_30);
    draw_disc(layer, knob, w / 2 + 1, col, OPA_COVER);
    draw_disc(layer, knob, 2, pal::TEXT(), OPA_COVER);
}

unsafe extern "C" fn gauge_anim_cb(obj: *mut c_void, v: i32) {
    set_user_data(obj as Obj, v as isize);
    invalidate(obj as Obj);
}

pub fn make_gauge(parent: Obj, size_px: i32) -> Obj {
    let g = box_(parent);
    size(g, size_px, size_px);
    set_user_data(g, -1);
    on(g, gauge_draw_cb, LV_EVENT_DRAW_MAIN, core::ptr::null_mut());
    g
}

pub fn gauge_set(g: Obj, used: i32) {
    let cur = user_data(g) as i32;
    unsafe {
        lv_anim_delete(g as *mut c_void, Some(gauge_anim_cb));
        if used < 0 || cur < 0 || cur == used {
            gauge_anim_cb(g as *mut c_void, used);
            return;
        }
        let mut a_raw = Raw::<256>::new();
        let a = a_raw.ptr::<lv_anim_t>();
        lv_anim_init(a);
        lv_anim_set_var(a, g as *mut c_void);
        lv_anim_set_exec_cb(a, Some(gauge_anim_cb));
        lv_anim_set_values(a, cur, used);
        lv_anim_set_duration(a, 600);
        lv_anim_set_path_cb(a, Some(lv_anim_path_ease_out));
        lv_anim_start(a);
    }
}

// ---------------------------------------------------------------- battery --

/// A limit drawn as a battery lying on its side: ten cells, lit for what the gauge
/// shows (what is left, or what is used), coloured by how full the limit is.
unsafe extern "C" fn battery_draw_cb(e: *mut lv_event_t) {
    let obj = event_target(e);
    let layer = event_layer(e);
    let a = coords(obj);
    let used = user_data(obj) as i32;
    let shown = shown_value(used);
    let h = ah(&a);
    let nub_w = (h / 6).max(3);
    let body = area(a.x1, a.y1, a.x2 - nub_w - 1, a.y2);
    let edge = if used >= LEVEL_HIGH {
        pal::RED()
    } else {
        pal::MUTED()
    };
    draw_box(
        layer,
        &area(body.x2 + 1, a.y1 + h * 3 / 10, a.x2, a.y2 - h * 3 / 10),
        2,
        edge,
        OPA_COVER,
        0,
        0,
    );
    draw_box(layer, &body, 5, pal::CARD(), OPA_COVER, 2, edge);
    let inner = area(body.x1 + 4, body.y1 + 4, body.x2 - 4, body.y2 - 4);
    const CELLS: i32 = 10;
    let gap = 2;
    let cw = (aw(&inner) - gap * (CELLS - 1)) as f32 / CELLS as f32;
    let lit = if shown <= 0 {
        0
    } else {
        ((shown + 9) / 10).min(CELLS)
    };
    let col = if used >= 0 {
        level_color(used)
    } else {
        pal::TRACK()
    };
    for i in 0..CELLS {
        let x1 = inner.x1 + (i as f32 * (cw + gap as f32)) as i32;
        let x2 = inner.x1 + ((i + 1) as f32 * (cw + gap as f32) - gap as f32) as i32 - 1;
        let cell = area(x1, inner.y1, x2.max(x1), inner.y2);
        if i < lit {
            draw_box(layer, &cell, 2, col, OPA_COVER, 0, 0);
            // a light cap on top of each lit cell
            draw_line(
                layer,
                pt(cell.x1 + 1, cell.y1 + 1),
                pt(cell.x2 - 1, cell.y1 + 1),
                1,
                lighten(col, OPA_50),
                OPA_COVER,
            );
        } else {
            draw_box(layer, &cell, 2, pal::TRACK(), OPA_COVER, 0, 0);
        }
    }
}

pub fn make_battery(parent: Obj, w: i32, h: i32) -> Obj {
    let b = box_(parent);
    size(b, w, h);
    set_user_data(b, -1);
    on(b, battery_draw_cb, LV_EVENT_DRAW_MAIN, NULL);
    b
}

pub fn battery_set(b: Obj, used: i32) {
    set_user_data(b, used as isize);
    invalidate(b);
}

// ------------------------------------------------------------- tool marks --

/// Small logo next to a tool's name: Claude's spark, Codex's prompt, a dot for
/// anything else. A red dot in the corner flags a tool whose last reading failed.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MarkKind {
    Dot = 0,
    Claude = 1,
    Codex = 2,
}

pub fn mark_kind(id: &str) -> MarkKind {
    let id = id.as_bytes();
    let starts = |p: &[u8]| id.len() >= p.len() && id[..p.len()].eq_ignore_ascii_case(p);
    if starts(b"claude") {
        MarkKind::Claude
    } else if starts(b"codex") {
        MarkKind::Codex
    } else {
        MarkKind::Dot
    }
}

unsafe extern "C" fn mark_draw_cb(e: *mut lv_event_t) {
    let obj = event_target(e);
    let layer = event_layer(e);
    let a = coords(obj);
    let ud = user_data(obj) as usize;
    let kind = (ud & 0xFF) as u8;
    let failed = ud & 0x100 != 0;
    let color = style_bg_color(obj);
    let s = aw(&a);
    let ctr = area_center(&a);

    if kind == MarkKind::Claude as u8 {
        // Spark: rays of uneven length around a small core, like a hand-drawn asterisk.
        const LEN: [i32; 12] = [100, 72, 90, 66, 96, 78, 100, 70, 88, 76, 94, 68];
        let r = s / 2;
        let w = 2;
        for (i, len) in LEN.iter().enumerate() {
            let i = i as i32;
            let deg = i * 30 + if i & 1 != 0 { 8 } else { 0 } + 270;
            draw_line(
                layer,
                polar(ctr, r / 5, deg),
                polar(ctr, (r - w / 2) * len / 100, deg),
                w,
                color,
                OPA_COVER,
            );
        }
        draw_disc(layer, ctr, (s / 8).max(2), color, OPA_COVER);
    } else if kind == MarkKind::Codex as u8 {
        // Prompt in a rounded tile: ">_".
        draw_box(layer, &a, s / 3, color, OPA_COVER, 0, 0);
        let lw = 2;
        let h = s * 2 / 9; // half height of the chevron
        let p1 = pt(a.x1 + s * 22 / 100, ctr.y - h);
        let p2 = pt(a.x1 + s * 44 / 100, ctr.y);
        let p3 = pt(a.x1 + s * 22 / 100, ctr.y + h);
        draw_line(layer, p1, p2, lw, pal::BG(), OPA_COVER);
        draw_line(layer, p2, p3, lw, pal::BG(), OPA_COVER);
        draw_line(
            layer,
            pt(a.x1 + s * 54 / 100, ctr.y + h),
            pt(a.x1 + s * 78 / 100, ctr.y + h),
            lw,
            pal::BG(),
            OPA_COVER,
        );
    } else {
        draw_disc(layer, ctr, s / 3, color, OPA_COVER);
    }
    if failed {
        let corner = pt(a.x2 - s / 6, a.y2 - s / 6);
        draw_disc(layer, corner, s / 5 + 1, pal::BG(), OPA_COVER);
        draw_disc(layer, corner, s / 5, pal::RED(), OPA_COVER);
    }
}

pub fn make_mark(parent: Obj, size_px: i32) -> Obj {
    let m = box_(parent);
    size(m, size_px, size_px);
    on(m, mark_draw_cb, LV_EVENT_DRAW_MAIN, core::ptr::null_mut());
    m
}

pub fn mark_set(m: Obj, id: &str, color: u32, ok: bool) {
    // Colour rides along as an (undrawn) style value, kind and state in the user data.
    unsafe { lv_obj_set_style_bg_color(m, c(color), 0) };
    set_user_data(m, (mark_kind(id) as isize) | if ok { 0 } else { 0x100 });
    invalidate(m);
}

pub fn mark(parent: Obj, size_px: i32, id: &str, color: u32, ok: bool) -> Obj {
    let m = make_mark(parent, size_px);
    mark_set(m, id, color, ok);
    m
}

/// App icon of the usage tracker, drawn with a pen: a three-zone dial whose zones are
/// outlined and hatched like the cost bars, and a needle with a little overshoot.
pub unsafe extern "C" fn tracker_icon_draw_cb(e: *mut lv_event_t) {
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let s = aw(&a);
    let mut ctr = area_center(&a);
    ctr.y += s / 12;
    let r = s * 8 / 20;
    let w = (s / 7).max(7);
    let zones = [0, LEVEL_WARN, LEVEL_HIGH, 100];
    for z in 0..3 {
        let col = level_color(zones[z] + 1);
        let from = gauge_angle(zones[z]) + if z > 0 { 4 } else { 0 };
        let to = gauge_angle(zones[z + 1]);
        draw_arc(layer, ctr, r, w, from, to, col, OPA_20, false);
        // hatching: slanted strokes across the band
        let mut deg = from + 3;
        while deg < to - 1 {
            draw_line(
                layer,
                polar(ctr, r - 2, deg + 4),
                polar(ctr, r - w + 2, deg),
                1,
                col,
                OPA_80,
            );
            deg += 8;
        }
        // pen outline: outer and inner edge, the outer one bright
        draw_arc(
            layer,
            ctr,
            r,
            2,
            from,
            to,
            lighten(col, OPA_40),
            OPA_COVER,
            true,
        );
        draw_arc(layer, ctr, r - w + 2, 2, from, to, col, OPA_COVER, true);
    }
    // needle at about 70 %, drawn twice a hair apart like a quick pen stroke
    let tip = polar(ctr, r - w / 2, gauge_angle(70));
    draw_line(layer, ctr, tip, 3, pal::TEXT(), OPA_COVER);
    draw_line(
        layer,
        pt(ctr.x + 1, ctr.y),
        pt(tip.x + 1, tip.y + 1),
        1,
        pal::TEXT(),
        OPA_60,
    );
    draw_disc(layer, ctr, w / 2 + 2, pal::PEACH(), OPA_COVER);
    draw_disc(layer, ctr, 2, pal::COCOA(), OPA_COVER);
}

// ------------------------------------------------------------------ text --

pub fn fmt_duration(secs: i64) -> String {
    if secs < 60 {
        "<1m".into()
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86400 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}d {}h", secs / 86400, (secs % 86400) / 3600)
    }
}

pub fn fmt_reset(reset: i64) -> String {
    if reset <= 0 || !st().clock_valid {
        return String::new();
    }
    let left = (reset - now_unix()).max(0);
    format!("{} {}", tr(S::ResetIn), fmt_duration(left))
}

pub fn fmt_clock(unix_s: i64) -> String {
    let local = unix_s + st().tz_offset as i64;
    let day = local.rem_euclid(86400);
    format!("{:02}:{:02}", day / 3600, (day % 3600) / 60)
}

pub fn fmt_ago(when: i64) -> String {
    if when <= 0 || !st().clock_valid {
        return String::new();
    }
    let age = (now_unix() - when).max(0);
    if age < 60 {
        return format!("{} {}", tr(S::Updated), tr(S::JustNow));
    }
    let d = fmt_duration(age);
    if de() {
        format!("{} vor {}", tr(S::Updated), d)
    } else {
        format!("{} {} {}", tr(S::Updated), d, tr(S::Ago))
    }
}

/// Footer version: "now", "2m", "3h", "2d".
pub fn fmt_age_short(when: i64) -> String {
    if when <= 0 || !st().clock_valid {
        return String::new();
    }
    let age = (now_unix() - when).max(0);
    if age < 60 {
        tr(S::Now).into()
    } else if age < 3600 {
        format!("{}m", age / 60)
    } else if age < 86400 {
        format!("{}h", age / 3600)
    } else {
        format!("{}d", age / 86400)
    }
}

pub fn fmt_money(cents: i32) -> String {
    let cents = cents.max(0);
    if cents >= 1_000_000 {
        format!("${}.{}k", cents / 100_000, (cents / 10_000) % 10)
    } else if cents >= 10_000 {
        format!("${}", (cents + 50) / 100)
    } else {
        format!("${}.{:02}", cents / 100, cents % 100)
    }
}

// --------------------------------------------------------------- screens --

pub fn plain_screen() -> Obj {
    let scr = screen();
    unsafe {
        lv_obj_remove_style_all(scr);
        lv_obj_remove_flag(scr, LV_OBJ_FLAG_SCROLLABLE);
    }
    bg(scr, pal::BG(), OPA_COVER);
    paper(scr);
    scr
}

/// Notebook lines and a margin behind the screen's content, for themes with ruled paper.
unsafe extern "C" fn ruled_draw_cb(e: *mut lv_event_t) {
    let (line, margin) = pal::t().ruled;
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let mut y = a.y1 + HEADER_H;
    while y < a.y2 {
        draw_line(layer, pt(a.x1, y), pt(a.x2, y), 1, line, OPA_COVER);
        y += 22;
    }
    if margin != 0 {
        let x = a.x1 + 22;
        draw_line(layer, pt(x, a.y1), pt(x, a.y2), 1, margin, OPA_COVER);
        draw_line(layer, pt(x + 3, a.y1), pt(x + 3, a.y2), 1, margin, OPA_60);
    }
}

/// Gives `scr` the theme's ruled paper (nothing for plain themes).
pub fn paper(scr: Obj) {
    if pal::t().ruled.0 != 0 {
        on(scr, ruled_draw_cb, LV_EVENT_DRAW_MAIN_END, NULL);
    }
}

pub fn text_button(parent: Obj, text: &str, primary: bool, cb: EventCb) -> Obj {
    unsafe {
        let b = lv_obj_create(parent);
        lv_obj_remove_style_all(b);
        lv_obj_set_size(b, SIZE_CONTENT, 38);
        pad_hor(b, 20);
        lv_obj_set_style_radius(b, BTN_RADIUS, 0);
        lv_obj_set_style_bg_opa(b, OPA_COVER, 0);
        lv_obj_set_style_bg_color(b, c(if primary { pal::BTN() } else { pal::CARD() }), 0);
        lv_obj_set_style_bg_color(
            b,
            c(if primary {
                pal::BTN_PRESS()
            } else {
                pal::CARD_EDGE()
            }),
            LV_STATE_PRESSED as u32,
        );
        lv_obj_set_style_border_width(b, if primary { 0 } else { 1 }, 0);
        lv_obj_set_style_border_color(b, c(pal::CARD_EDGE()), 0);
        lv_obj_set_ext_click_area(b, 6);
        on(b, cb, LV_EVENT_CLICKED, NULL);
        let l = label(
            b,
            f14(),
            if primary { pal::ON_BTN() } else { pal::MUTED() },
            text,
        );
        center(l);
        b
    }
}

/// Loads `scr` with an animation (`ms` = 0: at once).
pub fn load_anim(scr: Obj, anim: lv_screen_load_anim_t, ms: u32) {
    unsafe { lv_screen_load_anim(scr, anim, ms, 0, false) }
}

pub fn delete_later(o: Obj, ms: u32) {
    if !o.is_null() {
        unsafe { lv_obj_delete_delayed(o, ms) }
    }
}

/// A timer that fires once and stays allocated (deleted by whoever owns `slot`).
pub fn one_shot(slot: &mut *mut lv_timer_t, cb: unsafe extern "C" fn(*mut lv_timer_t), ms: u32) {
    timer_delete(slot);
    let t = timer(cb, ms);
    unsafe {
        lv_timer_set_repeat_count(t, 1);
        lv_timer_set_auto_delete(t, false);
    }
    *slot = t;
}

/// Hand-drawn hatching: slanted strokes across `a`, clipped to it.
pub fn hatch(layer: Layer, a: &lv_area_t, color: u32, opa: u8) {
    unsafe {
        let saved = rb_layer_clip(layer);
        let clip = area(
            a.x1.max(saved.x1),
            a.y1.max(saved.y1),
            a.x2.min(saved.x2),
            a.y2.min(saved.y2),
        );
        if clip.x1 > clip.x2 || clip.y1 > clip.y2 {
            return;
        }
        rb_layer_set_clip(layer, &clip);
        let mut ln = lv_draw_line_dsc_t::default();
        lv_draw_line_dsc_init(&mut ln);
        ln.color = c(color);
        ln.opa = opa;
        ln.width = 1;
        let h = ah(a);
        let mut x = a.x1 - h;
        while x <= a.x2 {
            ln.p1.x = x as _;
            ln.p1.y = (a.y2 + 1) as _;
            ln.p2.x = (x + h + 1) as _;
            ln.p2.y = a.y1 as _;
            lv_draw_line(layer, &ln);
            x += 5;
        }
        rb_layer_set_clip(layer, &saved);
    }
}

pub fn text_size(text: &str, font: Font) -> lv_point_t {
    let t = cstr(text);
    let mut p = lv_point_t::default();
    unsafe {
        lv_text_get_size(
            &mut p,
            t.as_ptr().cast(),
            font,
            0,
            0,
            LV_COORD_MAX as i32,
            LV_TEXT_FLAG_NONE as _,
        )
    };
    p
}

/// Small text centred on cx (kept inside `bounds`), optionally on a pill so lines stay readable.
pub fn chart_text(
    layer: Layer,
    bounds: &lv_area_t,
    cx: i32,
    bottom: i32,
    text: &str,
    color: u32,
    pill: bool,
) {
    let sz = text_size(text, f12());
    let padx = if pill { 4 } else { 0 };
    let mut x1 = cx - sz.x / 2 - padx;
    x1 = bounds.x1.max(x1.min(bounds.x2 - sz.x - 2 * padx));
    let a = area(x1 + padx, bottom - sz.y, x1 + padx + sz.x - 1, bottom - 1);
    if pill {
        unsafe {
            let mut r = lv_draw_rect_dsc_t::default();
            lv_draw_rect_dsc_init(&mut r);
            r.bg_color = c(pal::BG());
            r.border_color = c(pal::CARD_EDGE());
            r.border_width = 1;
            r.radius = 4;
            let p = area(a.x1 - padx, a.y1 - 1, a.x2 + padx, a.y2 + 1);
            lv_draw_rect(layer, &r, &p);
        }
    }
    draw_text(
        layer,
        &a,
        f12(),
        color,
        OPA_COVER,
        text,
        LV_TEXT_ALIGN_AUTO as _,
    );
}

/// Header row used by the sub pages: back button, title, a small caption on the right.
pub fn page_header(scr: Obj, h: i32, back: EventCb) -> Obj {
    let header = box_(scr);
    size(header, pct(100), h);
    pad_hor(header, 8);
    flex_row(header);
    flex_align(
        header,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_column(header, 8);
    icon_button(
        header,
        40,
        32,
        f16(),
        pal::TEXT(),
        sym(LV_SYMBOL_LEFT),
        back,
    );
    header
}
