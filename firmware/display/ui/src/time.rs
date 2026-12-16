//! Time tracking. The customer card says who the time is for (tap it to pick another),
//! the big round button starts and stops the timer. The app keeps the records; the
//! display only counts the running timer between messages.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use libm::{sinf, sqrtf};

use crate::app::*;
use crate::lv::*;
use crate::pal;
use crate::strings::{S, fill};
use crate::widgets::*;

// --------------------------------------------------------------- icons --

/// The customer icons, shared with the desktop app (one icon per line, see the file).
const TIME_ICONS: &str = include_str!("../../../src/time_icons.inc");
const MAX_ICONS: usize = 32;

fn icon_cmds() -> &'static Vec<&'static str> {
    static ICONS: G<Option<Vec<&'static str>>> = G::new(None);
    ICONS.get().get_or_insert_with(|| {
        let body = TIME_ICONS.trim_start().trim_start_matches("R\"RBICONS(");
        let body = body.split(")RBICONS\"").next().unwrap_or("");
        body.lines()
            .map(str::trim_start)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split_once(':').map(|(_, c)| c))
            .take(MAX_ICONS)
            .collect()
    })
}

pub fn ring(layer: Layer, c: lv_point_t, r: i32, w: i32, color: u32, opa: u8) {
    draw_arc_exact(layer, c, r, w, 0, 360, color, opa, false);
}

/// Hatching inside a circle: the same slanted strokes as hatch(), cut at the edge.
fn hatch_disc(layer: Layer, c: lv_point_t, r: i32, color: u32, opa: u8) {
    if r < 2 {
        return;
    }
    let s2 = core::f32::consts::SQRT_2;
    let k0 = c.x + c.y;
    let rs = (r as f32 * s2) as i32;
    let mut k = k0 - rs + 2;
    while k < k0 + rs {
        let off = (k - k0) as f32 / 2.0; // the stroke's point nearest the centre is c + (off, off)
        let d2 = (r * r) as f32 - 2.0 * off * off;
        if d2 > 1.0 {
            let h = sqrtf(d2) / s2;
            let (cx, cy) = (c.x as f32, c.y as f32);
            draw_line(
                layer,
                ptf(cx + off - h, cy + off + h),
                ptf(cx + off + h, cy + off - h),
                1,
                color,
                opa,
            );
        }
        k += 5;
    }
}

/// Hatching inside a closed shape: each stroke runs between the shape's edges.
fn hatch_poly(layer: Layer, p: &[lv_point_t], color: u32, opa: u8) {
    let n = p.len();
    let lo = p.iter().map(|q| q.x + q.y).min().unwrap_or(0);
    let hi = p.iter().map(|q| q.x + q.y).max().unwrap_or(0);
    let mut k = lo + 3;
    while k < hi {
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..n {
            if xs.len() >= 16 {
                break;
            }
            let (a, b) = (p[i], p[(i + 1) % n]);
            let fa = (a.x + a.y - k) as f32 + 0.25;
            let fb = (b.x + b.y - k) as f32 + 0.25;
            if (fa < 0.0) == (fb < 0.0) {
                continue;
            }
            xs.push(a.x as f32 + (b.x - a.x) as f32 * fa / (fa - fb));
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
        let kf = k as f32;
        let mut i = 0;
        while i + 1 < xs.len() {
            if xs[i + 1] - xs[i] >= 1.5 {
                draw_line(
                    layer,
                    ptf(xs[i] + 0.7, kf - xs[i] - 0.7),
                    ptf(xs[i + 1] - 0.7, kf - xs[i + 1] + 0.7),
                    1,
                    color,
                    opa,
                );
            }
            i += 2;
        }
        k += 5;
    }
}

/// A light wash under a shape: triangles from its middle (fine for the icons' shapes).
fn tint_poly(layer: Layer, p: &[lv_point_t], color: u32, opa: u8) {
    let n = p.len() as f32;
    let cx = p.iter().map(|q| q.x as f32).sum::<f32>() / n;
    let cy = p.iter().map(|q| q.y as f32).sum::<f32>() / n;
    unsafe {
        let mut d = lv_draw_triangle_dsc_t::default();
        lv_draw_triangle_dsc_init(&mut d);
        d.bg_color = c(color);
        d.bg_opa = opa;
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            d.p[0].x = cx as _;
            d.p[0].y = cy as _;
            d.p[1].x = a.x as _;
            d.p[1].y = a.y as _;
            d.p[2].x = b.x as _;
            d.p[2].y = b.y as _;
            lv_draw_triangle(layer, &d);
        }
    }
}

/// Reads the leading integers "12,34,-5" of a command, like strtol in a loop.
fn numbers(s: &str) -> Vec<i32> {
    let mut v = Vec::new();
    for part in s.split(',') {
        let len = part
            .char_indices()
            .take_while(|(i, ch)| ch.is_ascii_digit() || (*i == 0 && *ch == '-'))
            .count();
        match part[..len].parse::<i32>() {
            Ok(x) if v.len() < 40 => v.push(x),
            _ => break,
        }
        if len != part.len() {
            break;
        }
    }
    v
}

/// A customer icon (see time_icons.inc) drawn with a pen into `box_a`.
pub fn draw_cust_icon(layer: Layer, box_a: &lv_area_t, idx: i32, color: u32, bgc: u32) {
    let icons = icon_cmds();
    if icons.is_empty() {
        return;
    }
    let idx = if idx < 0 || idx as usize >= icons.len() {
        0
    } else {
        idx as usize
    };
    let s = aw(box_a).min(ah(box_a)) as f32;
    let mid = area_center(box_a);
    let (ox, oy) = (mid.x as f32 - s / 2.0, mid.y as f32 - s / 2.0);
    let p = |x: i32, y: i32| ptf(ox + x as f32 * s / 100.0, oy + y as f32 * s / 100.0);
    let r_ = |r: i32| lround(r as f32 * s / 100.0);
    let lw = lround(s / 16.0).max(2);
    let rad = lround(s / 12.0).max(2);
    let bright = lighten(color, OPA_50);
    for cmd in icons[idx].split(' ').filter(|w| !w.is_empty()) {
        let op = cmd.as_bytes()[0];
        let v = numbers(&cmd[1..]);
        let n = v.len();
        match op {
            b'L' | b'T' => {
                let mut i = 0;
                while i + 3 < n {
                    draw_line(
                        layer,
                        p(v[i], v[i + 1]),
                        p(v[i + 2], v[i + 3]),
                        if op == b'T' { lw * 2 } else { lw },
                        color,
                        OPA_COVER,
                    );
                    i += 2;
                }
            }
            b'P' => {
                let m = (n / 2).min(20);
                if m < 3 {
                    continue;
                }
                let pts: Vec<lv_point_t> = (0..m).map(|i| p(v[2 * i], v[2 * i + 1])).collect();
                tint_poly(layer, &pts, color, OPA_20);
                hatch_poly(layer, &pts, color, OPA_60);
                for i in 0..m {
                    draw_line(layer, pts[i], pts[(i + 1) % m], lw, color, OPA_COVER);
                }
            }
            b'F' | b'W' => {
                if n < 4 {
                    continue;
                }
                let (a, b) = (p(v[0], v[1]), p(v[2], v[3]));
                let bx = area(a.x, a.y, b.x, b.y);
                if op == b'W' {
                    draw_box(
                        layer,
                        &bx,
                        (rad / 2).max(1),
                        bgc,
                        OPA_COVER,
                        (lw - 1).max(1),
                        color,
                    );
                    continue;
                }
                draw_box(layer, &bx, rad, color, OPA_20, 0, 0);
                hatch(
                    layer,
                    &area(bx.x1 + lw, bx.y1 + lw, bx.x2 - lw, bx.y2 - lw),
                    color,
                    OPA_60,
                );
                draw_box(layer, &bx, rad, color, OPA_TRANSP, lw, color);
                draw_line(
                    layer,
                    pt(bx.x1 + rad, bx.y1 + lw / 2),
                    pt(bx.x2 - rad, bx.y1 + lw / 2),
                    lw,
                    bright,
                    OPA_COVER,
                );
            }
            b'O' | b'B' | b'C' | b'D' => {
                if n < 3 {
                    continue;
                }
                let c = p(v[0], v[1]);
                let r = r_(v[2]).max(2);
                match op {
                    b'D' => draw_disc(layer, c, r, color, OPA_COVER),
                    b'B' => {
                        draw_disc(layer, c, r, bgc, OPA_COVER);
                        ring(layer, c, r + lw / 2, lw, color, OPA_COVER);
                    }
                    _ => {
                        if op == b'O' {
                            draw_disc(layer, c, r, color, OPA_20);
                            hatch_disc(layer, c, r - lw, color, OPA_60);
                        }
                        ring(layer, c, r + lw / 2, lw, color, OPA_COVER);
                    }
                }
            }
            b'A' => {
                if n < 5 {
                    continue;
                }
                let full = v[4] - v[3] >= 360;
                let (from, to) = if full {
                    (0, 360)
                } else {
                    (v[3] % 360, v[4] % 360)
                };
                draw_arc_exact(
                    layer,
                    p(v[0], v[1]),
                    r_(v[2]) + lw / 2,
                    lw,
                    from,
                    to,
                    color,
                    OPA_COVER,
                    true,
                );
            }
            _ => {}
        }
    }
}

/// The Time app's logo: a stopwatch drawn with a pen, hatched rim, a clean face with
/// marks, the hand at `hand_deg` (clockwise from 12) and the crown on top.
pub fn draw_stopwatch(layer: Layer, box_a: &lv_area_t, color: u32, bgc: u32, hand_deg: i32) {
    let s = aw(box_a).min(ah(box_a)) as f32;
    let mid = area_center(box_a);
    let (ox, oy) = (mid.x as f32 - s / 2.0, mid.y as f32 - s / 2.0);
    let p = |x: f32, y: f32| ptf(ox + x * s, oy + y * s);
    let lw = lround(s / 16.0).max(2);
    let c = p(0.5, 0.57);
    let r = lround(s * 0.36);
    // crown and side button
    draw_line(layer, p(0.5, 0.21), p(0.5, 0.13), lw, color, OPA_COVER);
    draw_line(
        layer,
        p(0.40, 0.10),
        p(0.60, 0.10),
        lw + 1,
        color,
        OPA_COVER,
    );
    draw_line(
        layer,
        polar(c, r + lw, 315),
        polar(c, r + lw + lround(s * 0.07), 315),
        lw + 1,
        color,
        OPA_COVER,
    );
    // body: hatched rim, clean face
    draw_disc(layer, c, r, color, OPA_20);
    hatch_disc(layer, c, r - lw, color, OPA_60);
    let face = lround(r as f32 * 0.74);
    draw_disc(layer, c, face, bgc, OPA_COVER);
    ring(layer, c, r + lw / 2, lw, color, OPA_COVER);
    ring(layer, c, face, (lw - 1).max(1), color, OPA_COVER);
    for i in (0..12).step_by(3) {
        draw_line(
            layer,
            polar(c, face - 2, i * 30 + 270),
            polar(c, face - 2 - (face / 4).max(2), i * 30 + 270),
            1,
            color,
            OPA_COVER,
        );
    }
    draw_line(
        layer,
        c,
        polar(c, face - lw - 1, (hand_deg + 270) % 360),
        lw,
        color,
        OPA_COVER,
    );
    draw_disc(layer, c, lw, color, OPA_COVER);
}

// -------------------------------------------------------------- screen --

pub struct Time {
    pub scr: Obj,
    sub: Obj,
    clock: Obj,
    icon: Obj,
    name: Obj,
    today: Obj,
    open: Obj,
    bill: Obj,
    btn: Obj,
    empty: Obj,
    pub link_dot: Obj,
    status: Obj,
    toast: Obj,
    toast_y: i32,
    pub picker: Obj,
    picker_timeout: *mut lv_timer_t,
    /// The customer picked on the display, empty = follow the app.
    sel_id: String,
    /// Tick until which the footer says the app is missing.
    no_app_until: u32,
}

const N: Obj = core::ptr::null_mut();
static TIME: G<Time> = G::new(Time {
    scr: N,
    sub: N,
    clock: N,
    icon: N,
    name: N,
    today: N,
    open: N,
    bill: N,
    btn: N,
    empty: N,
    link_dot: N,
    status: N,
    toast: N,
    toast_y: 0,
    picker: N,
    picker_timeout: core::ptr::null_mut(),
    sel_id: String::new(),
    no_app_until: 0,
});

pub fn tm() -> &'static mut Time {
    TIME.get()
}

fn find(id: &str) -> Option<usize> {
    if id.is_empty() {
        return None;
    }
    st().time.c.iter().position(|c| c.id == id)
}

/// The customer the screen is about: picked here, else the running one, else the last one.
fn selected() -> Option<usize> {
    let t = &st().time;
    if t.c.is_empty() {
        return None;
    }
    Some(
        find(&tm().sel_id)
            .or_else(|| find(&t.run_id))
            .or_else(|| find(&t.last))
            .unwrap_or(0),
    )
}

fn running(i: Option<usize>) -> bool {
    let t = &st().time;
    i.is_some_and(|i| !t.run_id.is_empty() && t.c.get(i).is_some_and(|c| c.id == t.run_id))
}

fn elapsed() -> i64 {
    let t = &st().time;
    if t.run_id.is_empty() || !st().clock_valid {
        return 0;
    }
    (now_unix() - t.run_start).max(0)
}

fn local_midnight(t: i64) -> i64 {
    let local = t + st().tz_offset as i64;
    t - local.rem_euclid(86400)
}

fn running_today() -> i64 {
    if elapsed() == 0 {
        return 0;
    }
    let now = now_unix();
    (now - st().time.run_start.max(local_midnight(now))).max(0)
}

fn cust_open(i: usize) -> i64 {
    st().time.c[i].open as i64 + if running(Some(i)) { elapsed() } else { 0 }
}
fn cust_today(i: usize) -> i64 {
    st().time.c[i].today as i64 + if running(Some(i)) { running_today() } else { 0 }
}

/// "2:05 h"
fn fmt_hm(secs: i64) -> String {
    let m = secs.max(0) / 60;
    format!("{}:{:02} h", m / 60, m % 60)
}

/// "1:02:03"
fn fmt_hms(secs: i64) -> String {
    let s = secs.max(0);
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// "12.12." or "Dec 12" for a unix time, in local time.
fn fmt_date(t: i64) -> String {
    let local = t + st().tz_offset as i64;
    // days since 1970 to a civil date (H. Hinnant)
    let days = local.div_euclid(86400) + 719468;
    let era = days.div_euclid(146097);
    let doe = (days - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    const MON: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    if de() {
        format!("{d:02}.{m:02}.")
    } else {
        format!("{} {}", MON[((m - 1) % 12) as usize], d)
    }
}

/// The running timer goes into the totals (the app answers with the same a moment later).
fn fold_running() {
    let (el, rt) = (elapsed(), running_today());
    if let Some(i) = find(&st().time.run_id) {
        let c = &mut st().time.c[i];
        c.open += el as i32;
        c.today += rt as i32;
    }
    let t = &mut st().time;
    t.run_id.clear();
    t.run_start = 0;
}

unsafe extern "C" fn cust_icon_draw_cb(e: *mut lv_event_t) {
    let o = event_target(e);
    let idx = user_data(o) as i32;
    if idx < 0 {
        return;
    }
    let a = coords(o);
    let k = aw(&a) / 6;
    draw_cust_icon(
        event_layer(e),
        &area(a.x1 + k, a.y1 + k, a.x2 - k, a.y2 - k),
        idx,
        pal::PEACH(),
        pal::t().icon_shadow,
    );
}

/// A customer's icon on the warm square of the launcher tiles. User data: the icon number.
pub fn cust_icon(parent: Obj, size_px: i32, idx: i32) -> Obj {
    let icon = box_(parent);
    size(icon, size_px, size_px);
    radius(icon, size_px / 4);
    bg(icon, pal::t().icon_top, OPA_COVER);
    unsafe {
        lv_obj_set_style_bg_grad_color(icon, c(pal::t().icon_bot), 0);
        lv_obj_set_style_bg_grad_dir(icon, LV_GRAD_DIR_VER, 0);
    }
    border(icon, 1, pal::t().icon_edge);
    set_user_data(icon, idx as isize);
    on(icon, cust_icon_draw_cb, LV_EVENT_DRAW_MAIN_END, NULL);
    icon
}

/// The big button: a hatched dial around the middle. Idle it shows a drawn play
/// triangle; running, a hand sweeps the band once a minute and the time counts up.
unsafe extern "C" fn btn_draw_cb(e: *mut lv_event_t) {
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let ctr = area_center(&a);
    let big_r = aw(&a) / 2;
    let Some(sel) = selected() else { return };
    let run = running(Some(sel));
    let col = if run { pal::GREEN() } else { pal::PEACH() };
    let bright = lighten(col, OPA_40);
    let r = big_r - 7; // outer edge of the band
    let bw = (big_r / 6).max(9);
    let el = if run { elapsed() } else { 0 };
    let sweep = if run { (el % 60) as i32 * 6 } else { 360 };

    // band: a light wash with pen hatching, strong where the hand has been
    ring(layer, ctr, r, bw, col, OPA_20);
    for deg in (0..360).step_by(7) {
        let done = !run || ((deg + 90) % 360) <= sweep;
        draw_line(
            layer,
            polar(ctr, r - 2, deg + 4),
            polar(ctr, r - bw + 2, deg),
            1,
            col,
            if done { OPA_80 } else { OPA_30 },
        );
    }
    ring(layer, ctr, r, 2, bright, OPA_COVER);
    ring(
        layer,
        ctr,
        r - bw + 2,
        2,
        col,
        if run { OPA_COVER } else { OPA_70 },
    );
    if run {
        // marks every 5 seconds, the sweep so far and a knob at its end
        for i in 0..12 {
            let major = i % 3 == 0;
            draw_line(
                layer,
                polar(ctr, r - bw - 3, i * 30),
                polar(ctr, r - bw - if major { 9 } else { 6 }, i * 30),
                if major { 2 } else { 1 },
                pal::MUTED(),
                OPA_COVER,
            );
        }
        if sweep > 2 {
            draw_arc(layer, ctr, r, bw, 270, 270 + sweep, col, OPA_70, false);
        }
        let knob = polar(ctr, r - bw / 2, (270 + sweep) % 360);
        draw_disc(layer, knob, bw / 2 + 4, col, OPA_30);
        draw_disc(layer, knob, bw / 2 + 1, col, OPA_COVER);
        draw_disc(layer, knob, 2, pal::TEXT(), OPA_COVER);

        let t = fmt_hms(el);
        let big = if big_r >= 66 { f28() } else { f20() };
        let hb = font_height(big);
        draw_text(
            layer,
            &area(a.x1, ctr.y - hb / 2 - 8, a.x2, ctr.y + hb / 2 - 8),
            big,
            pal::TEXT(),
            OPA_COVER,
            &t,
            LV_TEXT_ALIGN_CENTER as _,
        );
        // stop: a small square drawn with a pen, then the word
        let y = ctr.y + hb / 2 + 2;
        let tw = text_size(tr(S::Stop), f14()).x;
        let x = ctr.x - (tw + 16) / 2;
        draw_box(
            layer,
            &area(x, y + 4, x + 9, y + 13),
            2,
            pal::RED(),
            OPA_40,
            2,
            pal::RED(),
        );
        draw_text(
            layer,
            &area(x + 16, y, x + 16 + tw + 2, y + 18),
            f14(),
            pal::MUTED(),
            OPA_COVER,
            tr(S::Stop),
            LV_TEXT_ALIGN_LEFT as _,
        );
    } else {
        // play: a hatched triangle with a pen outline, a little right of centre
        let h = big_r * 30 / 100;
        let tri = [
            pt(ctr.x - h * 6 / 10, ctr.y - h - 6),
            pt(ctr.x + h * 9 / 10, ctr.y - 6),
            pt(ctr.x - h * 6 / 10, ctr.y + h - 6),
        ];
        tint_poly(layer, &tri, col, OPA_30);
        hatch_poly(layer, &tri, col, OPA_70);
        for i in 0..3 {
            draw_line(layer, tri[i], tri[(i + 1) % 3], 3, col, OPA_COVER);
        }
        draw_text(
            layer,
            &area(a.x1, ctr.y + h + 2, a.x2, ctr.y + h + 22),
            f16(),
            pal::TEXT(),
            OPA_COVER,
            tr(S::Start),
            LV_TEXT_ALIGN_CENTER as _,
        );
    }
}

unsafe extern "C" fn toast_exec_cb(o: *mut core::ffi::c_void, v: i32) {
    let o = o as Obj;
    unsafe {
        lv_obj_set_y(o, tm().toast_y - v * 44 / 100);
        lv_obj_set_style_opa(
            o,
            if v < 60 {
                OPA_COVER
            } else {
                (255 - (v - 60) * 255 / 40) as u8
            },
            0,
        );
    }
}

unsafe extern "C" fn toast_done_cb(a: *mut lv_anim_t) {
    let _ = a;
    hide(tm().toast, true);
}

/// "+0:42 h" floats up from the button when a time was recorded.
fn toast(secs: i64) {
    let t = tm();
    let hm = if secs < 60 {
        format!("{secs} s")
    } else {
        fmt_hm(secs)
    };
    set_text(t.toast, &format!("+{hm}"));
    hide(t.toast, false);
    unsafe {
        lv_obj_update_layout(t.scr);
        let b = coords(t.btn);
        t.toast_y = b.y1 + ah(&b) / 2 - 12;
        pos(
            t.toast,
            (b.x1 + b.x2) / 2 - lv_obj_get_width(t.toast) / 2,
            t.toast_y,
        );
        let mut an_raw = Raw::<256>::new();
        let an = an_raw.ptr::<lv_anim_t>();
        lv_anim_init(an);
        lv_anim_set_var(an, t.toast as *mut _);
        lv_anim_set_values(an, 0, 100);
        lv_anim_set_duration(an, 1600);
        lv_anim_set_path_cb(an, Some(lv_anim_path_ease_out));
        lv_anim_set_exec_cb(an, Some(toast_exec_cb));
        lv_anim_set_completed_cb(an, Some(toast_done_cb));
        lv_anim_start(an);
    }
}

unsafe extern "C" fn btn_clicked_cb(_: *mut lv_event_t) {
    let Some(sel) = selected() else { return };
    if ly().link != LinkState::Connected {
        // Nobody to write the time down: say so rather than count into the void.
        tm().no_app_until = tick().wrapping_add(3000);
        tick_screen();
        return;
    }
    let id = st().time.c[sel].id.clone();
    tm().sel_id = id.clone();
    if running(Some(sel)) {
        let el = elapsed();
        fold_running();
        (hooks().time_action)(false, "");
        if el >= 5 {
            toast(el);
        }
    } else {
        fold_running();
        let now = now_unix();
        let t = &mut st().time;
        t.run_id = id.clone();
        t.last = id.clone();
        t.run_start = now;
        (hooks().time_action)(true, &id);
    }
    on_time();
}

unsafe extern "C" fn stopwatch_logo_draw_cb(e: *mut lv_event_t) {
    let a = coords(event_target(e));
    draw_stopwatch(
        event_layer(e),
        &a,
        pal::PEACH(),
        pal::BG(),
        event_user(e) as usize as i32,
    );
}

unsafe extern "C" fn card_clicked_cb(_: *mut lv_event_t) {
    open_picker();
}

pub fn build() {
    let l = ly();
    let t = tm();
    t.scr = plain_screen();
    flex_col(t.scr);

    // header: logo, title and today's total, clock
    let header = box_(t.scr);
    size(header, pct(100), HEADER_H);
    pad_hor(header, 10);
    flex_row(header);
    flex_align(
        header,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_column(header, 8);
    let logo = box_(header);
    size(logo, 30, 30);
    on(
        logo,
        stopwatch_logo_draw_cb,
        LV_EVENT_DRAW_MAIN,
        60usize as *mut _,
    );
    let titles = box_(header);
    grow(titles, 1);
    height(titles, SIZE_CONTENT);
    flex_col(titles);
    label(titles, f14(), pal::TEXT(), tr(S::AppTime));
    t.sub = label(titles, f12(), pal::MUTED(), "");
    width(t.sub, pct(100));
    long_mode(t.sub, LV_LABEL_LONG_DOT);
    t.clock = label(header, f20(), pal::TEXT(), "--:--");

    // body: the customer card and the big button, side by side or stacked
    let body = box_(t.scr);
    width(body, pct(100));
    grow(body, 1);
    pad_hor(body, 8);
    pad_ver(body, if l.landscape { 6 } else { 4 });
    pad_gap(body, 8);
    flex_flow(
        body,
        if l.landscape {
            LV_FLEX_FLOW_ROW
        } else {
            LV_FLEX_FLOW_COLUMN
        },
    );
    flex_align(
        body,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );

    let btn = if l.landscape { 146 } else { 150 };
    let card = obj_create(body);
    unsafe {
        lv_obj_remove_style_all(card);
        lv_obj_set_style_bg_color(card, c(pal::CARD_PRESS()), LV_STATE_PRESSED as u32);
    }
    remove_flag(card, LV_OBJ_FLAG_SCROLLABLE);
    add_flag(card, LV_OBJ_FLAG_CLICKABLE);
    bg(card, pal::CARD(), OPA_COVER);
    border(card, 1, pal::CARD_EDGE());
    radius(card, 14);
    pad(card, 8);
    pad_gap(card, if l.landscape { 2 } else { 10 });
    on(card, card_clicked_cb, LV_EVENT_CLICKED, NULL);
    if l.landscape {
        grow(card, 1);
        height(card, pct(100));
        flex_col(card);
    } else {
        size(card, pct(100), 80);
        flex_row(card);
        flex_align(
            card,
            LV_FLEX_ALIGN_START,
            LV_FLEX_ALIGN_CENTER,
            LV_FLEX_ALIGN_CENTER,
        );
    }
    // icon, and a chevron that says "tap to switch"
    let top = box_(card);
    size(
        top,
        if l.landscape { pct(100) } else { SIZE_CONTENT },
        SIZE_CONTENT,
    );
    flex_row(top);
    flex_align(
        top,
        LV_FLEX_ALIGN_SPACE_BETWEEN,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_START,
    );
    t.icon = cust_icon(top, if l.landscape { 42 } else { 52 }, -1);
    let mut text = card;
    if !l.landscape {
        text = box_(card);
        grow(text, 1);
        height(text, SIZE_CONTENT);
        flex_col(text);
        pad_row(text, 1);
    }
    t.name = label(text, f16(), pal::TEXT(), "");
    width(t.name, pct(100));
    long_mode(t.name, LV_LABEL_LONG_DOT);
    if l.landscape {
        unsafe { lv_obj_set_style_margin_top(t.name, 4, 0) };
    }
    t.today = label(text, f12(), pal::MUTED(), "");
    t.open = label(text, f12(), pal::TEXT(), "");
    t.bill = label(text, f12(), pal::FAINT(), "");
    for o in [t.today, t.open, t.bill] {
        width(o, pct(100));
        long_mode(o, LV_LABEL_LONG_DOT);
    }
    label(
        if l.landscape { top } else { card },
        f14(),
        pal::FAINT(),
        sym(LV_SYMBOL_RIGHT),
    );

    let holder = box_(body);
    if l.landscape {
        size(holder, btn, btn);
    } else {
        width(holder, pct(100));
        grow(holder, 1);
    }
    t.btn = obj_create(holder);
    unsafe {
        lv_obj_remove_style_all(t.btn);
        lv_obj_set_style_bg_color(t.btn, c(pal::CARD_PRESS()), LV_STATE_PRESSED as u32);
    }
    remove_flag(t.btn, LV_OBJ_FLAG_SCROLLABLE);
    add_flag(t.btn, LV_OBJ_FLAG_CLICKABLE);
    size(t.btn, btn, btn);
    center(t.btn);
    radius(t.btn, RADIUS_CIRCLE);
    bg(t.btn, pal::CARD(), OPA_COVER);
    border(t.btn, 1, pal::CARD_EDGE());
    on(t.btn, btn_draw_cb, LV_EVENT_DRAW_MAIN_END, NULL);
    on(t.btn, btn_clicked_cb, LV_EVENT_CLICKED, NULL);

    t.toast = label(t.scr, f20(), pal::GREEN(), "");
    add_flag(t.toast, LV_OBJ_FLAG_FLOATING);
    hide(t.toast, true);

    // empty state over the body
    t.empty = box_(t.scr);
    add_flag(t.empty, LV_OBJ_FLAG_FLOATING);
    size(t.empty, pct(100), l.h - HEADER_H - FOOTER_H);
    pos(t.empty, 0, HEADER_H);
    bg(t.empty, pal::BG(), OPA_COVER);
    pad_hor(t.empty, 16);
    flex_col(t.empty);
    flex_align(
        t.empty,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_row(t.empty, 6);
    let big = box_(t.empty);
    size(big, 64, 64);
    on(
        big,
        stopwatch_logo_draw_cb,
        LV_EVENT_DRAW_MAIN,
        100usize as *mut _,
    );
    label(t.empty, f20(), pal::PEACH(), tr(S::TimeEmptyTitle));
    let eb = label(t.empty, f14(), pal::MUTED(), tr(S::TimeEmptyBody));
    width(eb, pct(100));
    long_mode(eb, LV_LABEL_LONG_WRAP);
    text_align(eb, LV_TEXT_ALIGN_CENTER);

    // footer
    let footer = box_(t.scr);
    size(footer, pct(100), FOOTER_H);
    pad_hor(footer, 10);
    flex_row(footer);
    flex_align(
        footer,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_column(footer, 6);
    t.link_dot = dot(footer, 7, pal::FAINT());
    t.status = label(footer, f12(), pal::MUTED(), "");
    grow(t.status, 1);
    long_mode(t.status, LV_LABEL_LONG_DOT);
    crate::home::apps_button(footer);
}

/// Once a second: clock, totals, the running time.
pub fn tick_screen() {
    let tt = tm();
    if tt.scr.is_null() {
        return;
    }
    let home = crate::home::hm();
    unsafe { lv_label_set_text(tt.clock, lv_label_get_text(home.clock)) };
    let t = &st().time;
    let today: i64 = (0..t.c.len()).map(cust_today).sum();
    let n = format!("{}", t.c.len());
    set_text(
        tt.sub,
        &if t.c.is_empty() {
            String::new()
        } else {
            fill(tr(S::TimeTodayFmt), &[&fmt_hm(today), &n])
        },
    );

    let sel = selected();
    if let Some(sel) = sel {
        set_text(
            tt.today,
            &fill(tr(S::TodayFmt), &[&fmt_hm(cust_today(sel))]),
        );
        set_text(tt.open, &fill(tr(S::OpenFmt), &[&fmt_hm(cust_open(sel))]));
        text_color(
            tt.open,
            if running(Some(sel)) {
                pal::GREEN()
            } else {
                pal::TEXT()
            },
        );
        let c = &t.c[sel];
        if c.bill_at > 0 {
            // the last bill: a tick, its day and what it counted
            set_text(
                tt.bill,
                &format!(
                    "{} {} · {}",
                    sym(LV_SYMBOL_OK),
                    fmt_date(c.bill_at),
                    fmt_hm(c.bill_secs as i64)
                ),
            );
        } else {
            set_text(tt.bill, "");
        }
        if !t.run_id.is_empty() {
            invalidate(tt.btn);
        }
    }

    // footer: a problem first, else what runs, else the link
    if tt.no_app_until != 0 && (tt.no_app_until.wrapping_sub(tick()) as i32) > 0 {
        set_text(tt.status, tr(S::NoApp));
        text_color(tt.status, pal::RED());
    } else if !t.run_id.is_empty() && st().clock_valid {
        let line = fill(tr(S::RunningSince), &[&fmt_clock(t.run_start)]);
        match find(&t.run_id) {
            Some(r) if Some(r) != sel => {
                set_text(tt.status, &format!("{} · {}", t.c[r].name, line))
            }
            _ => set_text(tt.status, &line),
        }
        text_color(tt.status, pal::GREEN());
    } else {
        unsafe { lv_label_set_text(tt.status, lv_label_get_text(home.link_label)) };
        text_color(tt.status, pal::MUTED());
    }
}

// ------------------------------------------------------------ customer list --

pub fn close_picker() {
    let t = tm();
    if t.picker.is_null() {
        return;
    }
    timer_delete(&mut t.picker_timeout);
    let old = t.picker;
    t.picker = N;
    load_anim(t.scr, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 180);
    delete_later(old, 250);
}

/// The tile of the shown customer gets the wavy pen line, a running one a green light.
unsafe extern "C" fn picker_tile_draw_cb(e: *mut lv_event_t) {
    let i = event_user(e) as usize;
    let layer = event_layer(e);
    let a = coords(event_target(e));
    if running(Some(i)) {
        let p = pt(a.x2 - 10, a.y1 + 10);
        draw_disc(layer, p, 7, pal::GREEN(), OPA_30);
        draw_disc(layer, p, 4, pal::GREEN(), OPA_COVER);
    }
    if Some(i) == selected() {
        let (cx, y) = ((a.x1 + a.x2) / 2, a.y2 - 6);
        let mut prev = pt(cx - 17, y);
        let mut x = cx - 14;
        while x <= cx + 17 {
            let q = ptf(x as f32, y as f32 + sinf((x - cx) as f32 * 0.45) * 1.3);
            draw_line(layer, prev, q, 2, pal::PEACH(), OPA_COVER);
            prev = q;
            x += 3;
        }
    }
}

unsafe extern "C" fn close_picker_cb(_: *mut lv_event_t) {
    close_picker();
}
unsafe extern "C" fn close_picker_timer_cb(_: *mut lv_timer_t) {
    close_picker();
}
unsafe extern "C" fn picker_tile_clicked_cb(e: *mut lv_event_t) {
    let i = event_user(e) as usize;
    if let Some(c) = st().time.c.get(i) {
        tm().sel_id = c.id.clone();
    }
    close_picker();
    on_time();
}

fn build_picker() {
    let l = ly();
    let t = &st().time;
    let scr = plain_screen();
    flex_col(scr);

    let header = box_(scr);
    size(header, pct(100), 40);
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
        close_picker_cb,
    );
    let title = label(header, f20(), pal::TEXT(), tr(S::Customers));
    grow(title, 1);
    label(header, f12(), pal::MUTED(), &format!("{}", t.c.len()));

    let grid = box_(scr);
    width(grid, pct(100));
    grow(grid, 1);
    pad_hor(grid, 10);
    unsafe {
        lv_obj_set_style_pad_bottom(grid, 10, 0);
        lv_obj_set_scroll_dir(grid, LV_DIR_VER);
        lv_obj_set_scrollbar_mode(grid, LV_SCROLLBAR_MODE_ACTIVE);
    }
    pad_gap(grid, 8);
    flex_flow(grid, LV_FLEX_FLOW_ROW_WRAP);
    add_flag(grid, LV_OBJ_FLAG_SCROLLABLE);
    add_flag(grid, LV_OBJ_FLAG_CLICKABLE);
    let cols = if l.landscape { 3 } else { 2 };
    let tw = (l.w - 20 - 8 * (cols - 1)) / cols;
    for (i, cu) in t.c.iter().enumerate() {
        let tile = obj_create(grid);
        unsafe {
            lv_obj_remove_style_all(tile);
            lv_obj_set_style_bg_color(tile, c(pal::CARD_EDGE()), LV_STATE_PRESSED as u32);
        }
        remove_flag(tile, LV_OBJ_FLAG_SCROLLABLE);
        add_flag(tile, LV_OBJ_FLAG_CLICKABLE);
        size(tile, tw, 100);
        radius(tile, 10);
        bg(tile, pal::CARD(), OPA_COVER);
        border(tile, 1, pal::CARD_EDGE());
        pad_hor(tile, 4);
        pad_row(tile, 3);
        flex_col(tile);
        flex_align(
            tile,
            LV_FLEX_ALIGN_CENTER,
            LV_FLEX_ALIGN_CENTER,
            LV_FLEX_ALIGN_CENTER,
        );
        on(
            tile,
            picker_tile_draw_cb,
            LV_EVENT_DRAW_MAIN_END,
            i as *mut _,
        );
        on(tile, picker_tile_clicked_cb, LV_EVENT_CLICKED, i as *mut _);
        cust_icon(tile, 40, cu.icon as i32);
        let name = label(tile, f14(), pal::TEXT(), &cu.name);
        size(name, pct(100), 18);
        long_mode(name, LV_LABEL_LONG_DOT);
        text_align(name, LV_TEXT_ALIGN_CENTER);
        let open = label(
            tile,
            f12(),
            if running(Some(i)) {
                pal::GREEN()
            } else {
                pal::MUTED()
            },
            &fmt_hm(cust_open(i)),
        );
        unsafe { lv_obj_set_style_margin_bottom(open, 7, 0) };
    }

    let tt = tm();
    let old = tt.picker;
    tt.picker = scr;
    if old.is_null() {
        load_anim(scr, LV_SCR_LOAD_ANIM_MOVE_TOP, 180);
    } else {
        load_anim(scr, LV_SCR_LOAD_ANIM_NONE, 0);
        delete_later(old, 100);
    }
}

fn open_picker() {
    if st().time.c.is_empty() {
        return;
    }
    build_picker();
    one_shot(&mut tm().picker_timeout, close_picker_timer_cb, 45000);
}

/// Call after `st().time` changed (new time message).
pub fn on_time() {
    let tt = tm();
    if tt.scr.is_null() {
        return;
    }
    let t = &st().time;
    if !t.c.is_empty() {
        hide(tt.empty, true);
    } else {
        hide(tt.empty, false);
        close_picker();
    }
    // a customer deleted in the app is no longer picked
    if !tt.sel_id.is_empty() && find(&tt.sel_id).is_none() {
        tt.sel_id.clear();
    }
    let sel = selected();
    set_user_data(tt.icon, sel.map(|s| t.c[s].icon as isize).unwrap_or(-1));
    invalidate(tt.icon);
    set_text(tt.name, sel.map(|s| t.c[s].name.as_str()).unwrap_or(""));
    invalidate(tt.btn);
    if !tt.picker.is_null() && active_screen() == tt.picker {
        build_picker();
    }
    tick_screen();
}

/// Launcher icon of the Time app.
pub unsafe extern "C" fn stopwatch_icon_draw_cb(e: *mut lv_event_t) {
    let a = coords(event_target(e));
    draw_stopwatch(
        event_layer(e),
        &area(a.x1 + 9, a.y1 + 8, a.x2 - 9, a.y2 - 10),
        pal::PEACH(),
        pal::t().icon_shadow,
        60,
    );
}

/// Launcher tile of the Time app: a green light while a timer runs.
pub unsafe extern "C" fn tile_draw_cb(e: *mut lv_event_t) {
    if st().time.run_id.is_empty() {
        return;
    }
    let a = coords(event_target(e));
    let p = pt(a.x2 - 11, a.y1 + 11);
    draw_disc(event_layer(e), p, 7, pal::GREEN(), OPA_30);
    draw_disc(event_layer(e), p, 4, pal::GREEN(), OPA_COVER);
}
