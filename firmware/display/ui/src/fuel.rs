//! Fuel prices around the user's place. Two tiles on top: the cheapest price now and a
//! sketched curve of the last 24 hours per fuel; a tap on a tile sorts the list by that
//! fuel. Below, the stations with both prices, the cheapest one ringed by hand. The
//! chart button opens the trend page. Prices are tenths of a cent: 1789 = "1,78 9".

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use libm::{cosf, sinf};

use crate::app::*;
use crate::lv::*;
use crate::pal;
use crate::state::{FUEL_SLOTS, FuelSort, MAX_STATIONS, Station};
use crate::strings::{S, fill};
use crate::widgets::*;

/// Green like the nozzle (the theme's green).
#[allow(non_snake_case)]
pub fn PETROL() -> u32 {
    pal::GREEN()
}
/// Yellow like the nozzle (the theme's amber).
#[allow(non_snake_case)]
pub fn DIESEL() -> u32 {
    pal::AMBER()
}

const FUEL_ROW_H: i32 = 34;
const PRICE_COL: i32 = 64;

pub struct Fuel {
    pub scr: Obj,
    sub: Obj,
    pub clock: Obj,
    tiles: [Obj; 2],
    list: Obj,
    rows: [Obj; MAX_STATIONS],
    empty: Obj,
    empty_title: Obj,
    empty_body: Obj,
    pub link_dot: Obj,
    updated: Obj,
    trend_btn: Obj,
    trend: Obj,
    trend_timeout: *mut lv_timer_t,
    /// Station indices in list order.
    pub order: Vec<usize>,
}

const N: Obj = core::ptr::null_mut();
pub static FUEL: G<Fuel> = G::new(Fuel {
    scr: N,
    sub: N,
    clock: N,
    tiles: [N; 2],
    list: N,
    rows: [N; MAX_STATIONS],
    empty: N,
    empty_title: N,
    empty_body: N,
    link_dot: N,
    updated: N,
    trend_btn: N,
    trend: N,
    trend_timeout: core::ptr::null_mut(),
    order: Vec::new(),
});

pub fn fu() -> &'static mut Fuel {
    FUEL.get()
}

pub fn st_price(s: &Station, k: FuelSort) -> i32 {
    if k == FuelSort::Diesel {
        s.diesel
    } else {
        s.petrol
    }
}

pub fn fuel_color(k: FuelSort) -> u32 {
    if k == FuelSort::Diesel {
        DIESEL()
    } else {
        PETROL()
    }
}

fn fuel_hist(k: FuelSort) -> &'static [i32; FUEL_SLOTS] {
    if k == FuelSort::Diesel {
        &st().fuel.hist_diesel
    } else {
        &st().fuel.hist_petrol
    }
}

fn fuel_name(k: FuelSort) -> String {
    if k == FuelSort::Diesel {
        "Diesel".into()
    } else {
        format!("Super {}", st().fuel.petrol)
    }
}

/// Cheapest price of an open station right now, 0 if none sells it.
pub fn cheapest(k: FuelSort) -> i32 {
    st().fuel
        .st
        .iter()
        .filter(|s| s.open)
        .map(|s| st_price(s, k))
        .filter(|p| *p > 0)
        .min()
        .unwrap_or(0)
}

/// List order: open before closed, then by the chosen fuel's price, then by distance.
fn sort_list() {
    let f = &st().fuel;
    let mut order: Vec<usize> = (0..f.st.len()).collect();
    order.sort_by(|&a, &b| {
        let (x, y) = (&f.st[a], &f.st[b]);
        let (px, py) = (st_price(x, f.sort), st_price(y, f.sort));
        y.open
            .cmp(&x.open)
            .then((py > 0).cmp(&(px > 0)))
            .then(px.cmp(&py))
            .then(x.dist.cmp(&y.dist))
    });
    fu().order = order;
}

pub fn text_w(t: &str, f: Font) -> i32 {
    text_size(t, f).x
}

/// Shortens `src` with a trailing ".." until it fits `maxw`.
pub fn fit_text(src: &str, f: Font, maxw: i32) -> String {
    if text_w(src, f) <= maxw {
        return src.into();
    }
    let mut s: String = src.into();
    let mut out = String::from("..");
    while !s.is_empty() {
        s.pop();
        let t = s.trim_end();
        out = format!("{t}..");
        if text_w(&out, f) <= maxw {
            break;
        }
    }
    out
}

/// A price the way German price boards write it: "1,78" with the tenth of a cent
/// raised and small. Drawn left from `x` or, with `right`, ending at `x`; vertically
/// centred on `cy`. Returns the area it took.
pub fn draw_price(
    layer: Layer,
    x: i32,
    cy: i32,
    milli: i32,
    big: Font,
    small: Font,
    color: u32,
    right: bool,
    opa: u8,
) -> lv_area_t {
    let sep = if de() { ',' } else { '.' };
    let (main_t, sup) = if milli > 0 {
        (
            format!("{}{}{:02}", milli / 1000, sep, (milli / 10) % 100),
            format!("{}", milli % 10),
        )
    } else {
        ("--".into(), String::new())
    };
    let wm = text_w(&main_t, big);
    let ws = if sup.is_empty() {
        0
    } else {
        text_w(&sup, small) + 1
    };
    let hb = font_height(big);
    let x1 = if right { x - wm - ws } else { x };
    let am = area(x1, cy - hb / 2, x1 + wm - 1, cy - hb / 2 + hb - 1);
    draw_text(
        layer,
        &am,
        big,
        if milli > 0 { color } else { pal::FAINT() },
        opa,
        &main_t,
        LV_TEXT_ALIGN_LEFT as _,
    );
    if !sup.is_empty() {
        let hs = font_height(small);
        let top = am.y1 + (hb - hs) / 4; // raised: sits on the cap line
        draw_text(
            layer,
            &area(am.x2 + 2, top, am.x2 + 2 + ws, top + hs - 1),
            small,
            color,
            opa,
            &sup,
            LV_TEXT_ALIGN_LEFT as _,
        );
    }
    area(am.x1, am.y1, am.x2 + ws, am.y2)
}

/// A loop drawn around something with a pen: a bit uneven, the end runs past the start.
pub fn pen_loop(layer: Layer, ctr: lv_point_t, rx: i32, ry: i32, color: u32, w: i32) {
    const STEPS: i32 = 30;
    let mut prev = pt(0, 0);
    for i in 0..=STEPS {
        let a = 3.6 + (6.2832 + 0.8) * i as f32 / STEPS as f32;
        let wob = 1.0 + 0.06 * sinf(a * 2.0 + 0.7) + 0.07 * i as f32 / STEPS as f32; // spirals out a little
        let p = pt(
            lround(ctr.x as f32 + cosf(a) * rx as f32 * wob),
            lround(ctr.y as f32 + sinf(a) * ry as f32 * wob),
        );
        if i > 0 {
            draw_line(layer, prev, p, w, color, OPA_COVER);
        }
        prev = p;
    }
}

/// Price range of histories (non-zero values) widened so small moves do not look huge.
fn hist_range(hs: &[&[i32; FUEL_SLOTS]]) -> (i32, i32) {
    let (mut lo, mut hi) = (0, 0);
    for h in hs {
        for &v in h.iter() {
            if v <= 0 {
                continue;
            }
            if lo == 0 || v < lo {
                lo = v;
            }
            hi = hi.max(v);
        }
    }
    if lo == 0 {
        return (0, 0);
    }
    let min_span = 60; // 6 cents
    if hi - lo < min_span {
        let mid = (hi + lo) / 2;
        lo = mid - min_span / 2;
        hi = mid + min_span / 2;
    }
    let p = (hi - lo) / 8;
    (lo - p, hi + p)
}

fn hist_points(v: &[i32; FUEL_SLOTS]) -> usize {
    v.iter().filter(|x| **x > 0).count()
}

/// The price curve: a pen line with hatching under it and a dot for "now".
fn draw_curve(
    layer: Layer,
    a: &lv_area_t,
    v: &[i32; FUEL_SLOTS],
    lo: i32,
    hi: i32,
    color: u32,
    w: i32,
    fill: bool,
    now_dot: bool,
) {
    let span = (hi - lo).max(1);
    let (aw_, ah_) = (aw(a) - 1, ah(a) - 1);
    let xx = |i: usize| a.x1 + (aw_ as i64 * i as i64 / (FUEL_SLOTS as i64 - 1)) as i32;
    let yy = |p: i32| a.y2 - (ah_ as i64 * (p - lo) as i64 / span as i64) as i32;
    if fill {
        // pen hatching: short vertical strokes, every third pixel
        for i in 0..FUEL_SLOTS - 1 {
            if v[i] <= 0 || v[i + 1] <= 0 {
                continue;
            }
            let (x1, x2, y1, y2) = (xx(i), xx(i + 1), yy(v[i]), yy(v[i + 1]));
            let mut x = x1 + (3 - (x1 - a.x1) % 3) % 3;
            while x < x2 {
                let y = y1 + (y2 - y1) * (x - x1) / (x2 - x1).max(1);
                if a.y2 - y > 3 {
                    draw_line(layer, pt(x, y + w), pt(x, a.y2), 1, color, OPA_40);
                }
                x += 3;
            }
        }
    }
    for i in 0..FUEL_SLOTS - 1 {
        if v[i] <= 0 || v[i + 1] <= 0 {
            continue;
        }
        draw_line(
            layer,
            pt(xx(i), yy(v[i])),
            pt(xx(i + 1), yy(v[i + 1])),
            w,
            color,
            OPA_COVER,
        );
    }
    if let Some(last) = (0..FUEL_SLOTS).rev().find(|&i| v[i] > 0)
        && now_dot
    {
        let p = pt(xx(last), yy(v[last]));
        draw_disc(layer, p, w + 3, color, OPA_30);
        draw_disc(layer, p, w + 1, color, OPA_COVER);
    }
}

/// The fuel app's logo: a pump drawn with a pen. Hatched body with a bright top edge,
/// a window, the base, the hose and the nozzle. Same design as in the desktop app.
pub fn draw_pump(layer: Layer, box_a: &lv_area_t, color: u32, bgc: u32) {
    let s = aw(box_a).min(ah(box_a)) as f32;
    let ctr = area_center(box_a);
    let (ox, oy) = (ctr.x as f32 - s / 2.0, ctr.y as f32 - s / 2.0);
    let p = |x: f32, y: f32| pt(lround(ox + x * s), lround(oy + y * s));
    let lw = lround(s / 16.0).max(2);
    let (b1, b2) = (p(0.18, 0.14), p(0.62, 0.86));
    let body = area(b1.x, b1.y, b2.x, b2.y);
    let rad = lround(s / 11.0).max(2);
    draw_box(layer, &body, rad, color, OPA_20, 0, 0);
    let inner = area(body.x1 + lw, body.y1 + lw, body.x2 - lw, body.y2 - lw);
    hatch(layer, &inner, color, OPA_60);
    draw_box(layer, &body, rad, color, OPA_TRANSP, lw, color);
    // bright pencil edge on top
    draw_line(
        layer,
        pt(body.x1 + rad, body.y1 + lw / 2),
        pt(body.x2 - rad, body.y1 + lw / 2),
        lw,
        lighten(color, OPA_50),
        OPA_COVER,
    );
    // window with the price
    let (w1, w2) = (p(0.27, 0.26), p(0.53, 0.46));
    draw_box(
        layer,
        &area(w1.x, w1.y, w2.x, w2.y),
        (rad / 2).max(1),
        bgc,
        OPA_COVER,
        (lw - 1).max(1),
        color,
    );
    // base
    draw_line(
        layer,
        p(0.08, 0.88),
        p(0.72, 0.88),
        lw + 1,
        color,
        OPA_COVER,
    );
    // hose: out of the side, down, back up to the nozzle holder
    let hose = [
        p(0.62, 0.32),
        p(0.73, 0.32),
        p(0.80, 0.40),
        p(0.80, 0.68),
        p(0.85, 0.74),
        p(0.90, 0.68),
        p(0.90, 0.32),
    ];
    for w in hose.windows(2) {
        draw_line(layer, w[0], w[1], lw, color, OPA_COVER);
    }
    draw_line(
        layer,
        p(0.84, 0.31),
        p(0.95, 0.19),
        lw + 1,
        color,
        OPA_COVER,
    );
}

pub unsafe extern "C" fn pump_mark_draw_cb(e: *mut lv_event_t) {
    let a = coords(event_target(e));
    draw_pump(event_layer(e), &a, event_user(e) as usize as u32, pal::BG());
}

fn sort_of(e: *mut lv_event_t) -> FuelSort {
    if event_user(e) as usize == 1 {
        FuelSort::Diesel
    } else {
        FuelSort::Petrol
    }
}

unsafe extern "C" fn tile_draw_cb(e: *mut lv_event_t) {
    let obj = event_target(e);
    let layer = event_layer(e);
    let k = sort_of(e);
    let sel = st().fuel.sort == k;
    let col = fuel_color(k);
    let a = coords(obj);
    let w = aw(&a);

    if sel {
        // chosen: the drawn look of the desktop chips, a hatched wash with a bright edge
        hatch(
            layer,
            &area(a.x1 + 3, a.y1 + 3, a.x2 - 3, a.y2 - 3),
            col,
            OPA_10,
        );
        draw_line(
            layer,
            pt(a.x1 + 8, a.y1 + 1),
            pt(a.x2 - 8, a.y1 + 1),
            2,
            col,
            OPA_COVER,
        );
    }
    draw_disc(layer, pt(a.x1 + 13, a.y1 + 14), 4, col, OPA_COVER);
    draw_text(
        layer,
        &area(a.x1 + 22, a.y1 + 6, a.x2 - 4, a.y1 + 22),
        f12(),
        if sel { pal::TEXT() } else { pal::MUTED() },
        OPA_COVER,
        &fuel_name(k),
        LV_TEXT_ALIGN_LEFT as _,
    );
    let roomy = w >= 140;
    draw_price(
        layer,
        a.x1 + 9,
        a.y2 - 18,
        cheapest(k),
        if roomy { f20() } else { f16() },
        f12(),
        if sel { pal::TEXT() } else { pal::MUTED() },
        false,
        OPA_COVER,
    );

    // the last 24 hours, sketched on the right
    let h = fuel_hist(k);
    if hist_points(h) >= 2 {
        let (lo, hi) = hist_range(&[h]);
        let sp = area(a.x1 + w * 54 / 100, a.y1 + 10, a.x2 - 9, a.y2 - 9);
        draw_curve(layer, &sp, h, lo, hi, col, 2, true, true);
    }
}

unsafe extern "C" fn tile_clicked_cb(e: *mut lv_event_t) {
    let k = sort_of(e);
    if st().fuel.sort == k {
        return;
    }
    st().fuel.sort = k;
    (hooks().fuel_sort)(k);
    on_fuel();
    unsafe { lv_obj_scroll_to_y(fu().list, 0, LV_ANIM_ON) };
}

unsafe extern "C" fn row_draw_cb(e: *mut lv_event_t) {
    let obj = event_target(e);
    let layer = event_layer(e);
    let slot = event_user(e) as usize;
    let f = &st().fuel;
    let Some(&idx) = fu().order.get(slot) else {
        return;
    };
    let Some(s) = f.st.get(idx) else { return };
    let a = coords(obj);
    let opa = if s.open { OPA_COVER } else { OPA_50 };
    let cy = (a.y1 + a.y2) / 2;
    let text_right = a.x2 - 2 * PRICE_COL - 4;

    let name = fit_text(&s.name, f14(), text_right - a.x1 - 4);
    draw_text(
        layer,
        &area(a.x1 + 4, a.y1 + 2, text_right, a.y1 + 19),
        f14(),
        pal::TEXT(),
        opa,
        &name,
        LV_TEXT_ALIGN_LEFT as _,
    );
    let sep = if de() { ',' } else { '.' };
    let line = if s.open {
        format!("{}{}{} km · {}", s.dist / 10, sep, s.dist % 10, s.street)
    } else {
        format!(
            "{} · {}{}{} km",
            tr(S::Closed),
            s.dist / 10,
            sep,
            s.dist % 10
        )
    };
    let line = fit_text(&line, f12(), text_right - a.x1 - 4);
    draw_text(
        layer,
        &area(a.x1 + 4, a.y1 + 19, text_right, a.y2),
        f12(),
        if s.open { pal::MUTED() } else { pal::FAINT() },
        opa,
        &line,
        LV_TEXT_ALIGN_LEFT as _,
    );

    // prices in the order of the tiles: petrol, then diesel
    for k in [FuelSort::Petrol, FuelSort::Diesel] {
        let sel = f.sort == k;
        let right = a.x2 - if k == FuelSort::Petrol { PRICE_COL } else { 0 } - 10;
        let price = st_price(s, k);
        let pa = draw_price(
            layer,
            right,
            cy,
            price,
            if sel { f16() } else { f14() },
            f12(),
            if sel { pal::TEXT() } else { pal::MUTED() },
            true,
            opa,
        );
        if sel && s.open && price > 0 && price == cheapest(k) {
            pen_loop(
                layer,
                area_center(&pa),
                aw(&pa) / 2 + 7,
                ah(&pa) / 2 + 2,
                fuel_color(k),
                2,
            );
        }
    }
    // dashed rule between rows
    if slot + 1 < f.st.len() {
        unsafe {
            let mut l = lv_draw_line_dsc_t::default();
            lv_draw_line_dsc_init(&mut l);
            l.color = c(pal::CARD_EDGE());
            l.width = 1;
            l.dash_width = 4;
            l.dash_gap = 3;
            l.p1.x = (a.x1 + 4) as _;
            l.p1.y = a.y2 as _;
            l.p2.x = (a.x2 - 4) as _;
            l.p2.y = a.y2 as _;
            lv_draw_line(layer, &l);
        }
    }
}

/// Little chart glyph for the trend button: a zigzag over a baseline.
unsafe extern "C" fn trend_glyph_draw_cb(e: *mut lv_event_t) {
    let a = coords(event_target(e));
    let layer = event_layer(e);
    let ctr = area_center(&a);
    let p = [
        pt(ctr.x - 9, ctr.y + 2),
        pt(ctr.x - 4, ctr.y - 3),
        pt(ctr.x + 1, ctr.y + 1),
        pt(ctr.x + 8, ctr.y - 6),
    ];
    for w in p.windows(2) {
        draw_line(layer, w[0], w[1], 2, pal::PEACH(), OPA_COVER);
    }
    draw_line(
        layer,
        pt(ctr.x - 10, ctr.y + 7),
        pt(ctr.x + 10, ctr.y + 7),
        1,
        pal::MUTED(),
        OPA_COVER,
    );
}

unsafe extern "C" fn row_clicked_cb(e: *mut lv_event_t) {
    crate::map::open_station(event_user(e) as usize);
}

unsafe extern "C" fn trend_open_cb(_: *mut lv_event_t) {
    open_trend();
}

pub fn build() {
    let l = ly();
    let f = fu();
    f.scr = plain_screen();
    flex_col(f.scr);

    // header: logo, title and place, clock
    let header = box_(f.scr);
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
        pump_mark_draw_cb,
        LV_EVENT_DRAW_MAIN,
        pal::PEACH() as usize as *mut _,
    );
    let titles = box_(header);
    grow(titles, 1);
    height(titles, SIZE_CONTENT);
    flex_col(titles);
    label(titles, f14(), pal::TEXT(), tr(S::AppFuel));
    f.sub = label(titles, f12(), pal::MUTED(), "");
    width(f.sub, pct(100));
    long_mode(f.sub, LV_LABEL_LONG_DOT);
    f.clock = label(header, f20(), pal::TEXT(), "--:--");

    // tiles
    let tiles = box_(f.scr);
    size(tiles, pct(100), if l.landscape { 56 } else { 64 });
    pad_hor(tiles, 8);
    pad_column(tiles, 8);
    flex_row(tiles);
    for k in [FuelSort::Petrol, FuelSort::Diesel] {
        let t = obj_create(tiles);
        unsafe {
            lv_obj_remove_style_all(t);
            lv_obj_set_style_bg_color(t, c(pal::CARD_EDGE()), LV_STATE_PRESSED as u32);
        }
        remove_flag(t, LV_OBJ_FLAG_SCROLLABLE);
        add_flag(t, LV_OBJ_FLAG_CLICKABLE);
        grow(t, 1);
        height(t, pct(100));
        radius(t, 10);
        bg(t, pal::CARD(), OPA_COVER);
        border(t, 1, pal::CARD_EDGE());
        let ki = if k == FuelSort::Diesel { 1usize } else { 0 };
        on(t, tile_draw_cb, LV_EVENT_DRAW_MAIN_END, ki as *mut _);
        on(t, tile_clicked_cb, LV_EVENT_CLICKED, ki as *mut _);
        f.tiles[ki] = t;
    }

    // station list
    f.list = box_(f.scr);
    width(f.list, pct(100));
    grow(f.list, 1);
    pad_hor(f.list, 6);
    unsafe {
        lv_obj_set_style_pad_top(f.list, 2, 0);
        lv_obj_set_scroll_dir(f.list, LV_DIR_VER);
        lv_obj_set_scroll_snap_y(f.list, LV_SCROLL_SNAP_START);
        lv_obj_set_scrollbar_mode(f.list, LV_SCROLLBAR_MODE_OFF);
    }
    flex_col(f.list);
    add_flag(f.list, LV_OBJ_FLAG_SCROLLABLE);
    add_flag(f.list, LV_OBJ_FLAG_CLICKABLE);
    for i in 0..MAX_STATIONS {
        let r = box_(f.list);
        size(r, pct(100), FUEL_ROW_H);
        add_flag(r, LV_OBJ_FLAG_SNAPPABLE);
        on(r, row_draw_cb, LV_EVENT_DRAW_MAIN, i as *mut _);
        add_flag(r, LV_OBJ_FLAG_CLICKABLE);
        unsafe {
            lv_obj_set_style_radius(r, 6, 0);
            lv_obj_set_style_bg_color(r, c(pal::CARD()), LV_STATE_PRESSED as u32);
            lv_obj_set_style_bg_opa(r, OPA_COVER, LV_STATE_PRESSED as u32);
        }
        on(r, row_clicked_cb, LV_EVENT_CLICKED, i as *mut _);
        hide(r, true);
        f.rows[i] = r;
    }

    // empty state over tiles and list
    f.empty = box_(f.scr);
    add_flag(f.empty, LV_OBJ_FLAG_FLOATING);
    size(f.empty, pct(100), l.h - HEADER_H - FOOTER_H);
    pos(f.empty, 0, HEADER_H);
    bg(f.empty, pal::BG(), OPA_COVER);
    pad_hor(f.empty, 16);
    flex_col(f.empty);
    flex_align(
        f.empty,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_row(f.empty, 6);
    let big = box_(f.empty);
    size(big, 64, 64);
    on(
        big,
        pump_mark_draw_cb,
        LV_EVENT_DRAW_MAIN,
        pal::PEACH() as usize as *mut _,
    );
    f.empty_title = label(f.empty, f20(), pal::PEACH(), "");
    f.empty_body = label(f.empty, f14(), pal::MUTED(), "");
    width(f.empty_body, pct(100));
    long_mode(f.empty_body, LV_LABEL_LONG_WRAP);
    text_align(f.empty_body, LV_TEXT_ALIGN_CENTER);

    // footer
    let footer = box_(f.scr);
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
    f.link_dot = dot(footer, 7, pal::FAINT());
    f.updated = label(footer, f12(), pal::MUTED(), "");
    grow(f.updated, 1);
    long_mode(f.updated, LV_LABEL_LONG_DOT);
    f.trend_btn = icon_button(footer, 38, 28, f14(), pal::PEACH(), "", trend_open_cb);
    on(
        f.trend_btn,
        trend_glyph_draw_cb,
        LV_EVENT_DRAW_MAIN_END,
        NULL,
    );
    crate::home::apps_button(footer);
}

pub fn tick() {
    let f = fu();
    if f.scr.is_null() {
        return;
    }
    unsafe { lv_label_set_text(f.clock, lv_label_get_text(crate::home::hm().clock)) };
    let fd = &st().fuel;
    let when = if fd.updated > 0 && st().clock_valid {
        fmt_clock(fd.updated)
    } else {
        String::new()
    };
    let text = if !fd.st.is_empty() && !fd.err.is_empty() {
        // old prices, new problem (offline): say both
        text_color(f.updated, pal::AMBER());
        format!("{} · {} {}", fd.err, tr(S::Updated), when)
    } else {
        text_color(f.updated, pal::MUTED());
        if when.is_empty() {
            String::new()
        } else {
            format!("{} {}", tr(S::Updated), when)
        }
    };
    set_text(f.updated, &text);
}

// ------------------------------------------------------------ trend page --

pub fn close_trend() {
    let f = fu();
    if f.trend.is_null() {
        return;
    }
    timer_delete(&mut f.trend_timeout);
    let old = f.trend;
    f.trend = N;
    load_anim(f.scr, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 180);
    delete_later(old, 250);
}

pub fn trend_open() -> bool {
    !fu().trend.is_null()
}

/// Start time of a history slot, rounded to the half hour.
fn slot_time(i: usize) -> i64 {
    let t = now_unix() - (FUEL_SLOTS - i) as i64 * 1800;
    t / 1800 * 1800
}

/// Latest of equal lows.
fn hist_low_index(v: &[i32; FUEL_SLOTS]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, &x) in v.iter().enumerate() {
        if x > 0 && best.is_none_or(|b| x <= v[b]) {
            best = Some(i);
        }
    }
    best
}

fn other(k: FuelSort) -> FuelSort {
    if k == FuelSort::Diesel {
        FuelSort::Petrol
    } else {
        FuelSort::Diesel
    }
}

unsafe extern "C" fn trend_chart_draw_cb(e: *mut lv_event_t) {
    let f = &st().fuel;
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let sel = f.sort;
    let hs = [fuel_hist(sel), fuel_hist(other(sel))];
    if hist_points(hs[0]) < 2 && hist_points(hs[1]) < 2 {
        let my = (a.y1 + a.y2) / 2;
        draw_text(
            layer,
            &area(a.x1, my - 8, a.x2, my + 10),
            f14(),
            pal::MUTED(),
            OPA_COVER,
            tr(S::TrendEmpty),
            LV_TEXT_ALIGN_CENTER as _,
        );
        return;
    }
    let (lo, hi) = hist_range(&hs);
    let p = area(a.x1 + 2, a.y1 + 22, a.x2 - 6, a.y2 - 4);

    // guide lines every 5 cents, dashed like the cost chart's average
    let span = (hi - lo).max(1);
    let mut g = (lo / 50 + 1) * 50;
    while g < hi {
        let y = p.y2 - ((ah(&p) - 1) as i64 * (g - lo) as i64 / span as i64) as i32;
        unsafe {
            let mut l = lv_draw_line_dsc_t::default();
            lv_draw_line_dsc_init(&mut l);
            l.color = c(pal::CARD_EDGE());
            l.width = 1;
            l.dash_width = 4;
            l.dash_gap = 3;
            l.p1.x = p.x1 as _;
            l.p1.y = y as _;
            l.p2.x = p.x2 as _;
            l.p2.y = y as _;
            lv_draw_line(layer, &l);
        }
        let t = format!(
            "{}{}{:02}",
            g / 1000,
            if de() { ',' } else { '.' },
            (g / 10) % 100
        );
        draw_text(
            layer,
            &area(p.x1, y - 15, p.x1 + 40, y - 1),
            f12(),
            pal::FAINT(),
            OPA_COVER,
            &t,
            LV_TEXT_ALIGN_LEFT as _,
        );
        g += 50;
    }

    draw_curve(
        layer,
        &p,
        hs[1],
        lo,
        hi,
        fuel_color(other(sel)),
        2,
        false,
        true,
    );
    draw_curve(layer, &p, hs[0], lo, hi, fuel_color(sel), 3, true, true);

    // the day's low of the chosen fuel: ringed, with its price and time on a pill
    if let Some(li) = hist_low_index(hs[0]) {
        let x = p.x1 + ((aw(&p) - 1) as i64 * li as i64 / (FUEL_SLOTS as i64 - 1)) as i32;
        let y = p.y2 - ((ah(&p) - 1) as i64 * (hs[0][li] - lo) as i64 / span as i64) as i32;
        pen_loop(layer, pt(x, y), 8, 7, pal::TEXT(), 2);
        let when = fmt_clock(slot_time(li));
        // pill under the low, kept inside the chart
        let (pw, ph) = (84, 20);
        let px = p.x1.max((x - pw / 2).min(p.x2 - pw));
        let mut py = (y + 12).min(p.y2 - ph);
        if py < y + 8 {
            py = y - 12 - ph;
        }
        let pill = area(px, py, px + pw - 1, py + ph - 1);
        draw_box(layer, &pill, 6, pal::BG(), OPA_COVER, 1, pal::CARD_EDGE());
        let pr = draw_price(
            layer,
            px + 6,
            py + ph / 2,
            hs[0][li],
            f14(),
            f12(),
            pal::TEXT(),
            false,
            OPA_COVER,
        );
        draw_text(
            layer,
            &area(pr.x2 + 6, py + 3, pill.x2 - 4, pill.y2),
            f12(),
            pal::MUTED(),
            OPA_COVER,
            &when,
            LV_TEXT_ALIGN_LEFT as _,
        );
    }
}

unsafe extern "C" fn close_trend_cb(_: *mut lv_event_t) {
    close_trend();
}

unsafe extern "C" fn trend_timeout_cb(_: *mut lv_timer_t) {
    close_trend();
}

fn build_trend() {
    let f = &st().fuel;
    let scr = plain_screen();
    flex_col(scr);
    add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
    on(scr, close_trend_cb, LV_EVENT_CLICKED, NULL);

    let header = page_header(scr, 40, close_trend_cb);
    let title = label(header, f20(), pal::TEXT(), tr(S::Trend));
    grow(title, 1);
    label(header, f12(), pal::MUTED(), "24 h");

    let ar = box_(scr);
    width(ar, pct(100));
    grow(ar, 1);
    pad_hor(ar, 10);
    flex_col(ar);
    let ch = box_(ar);
    width(ch, pct(100));
    grow(ch, 1);
    on(ch, trend_chart_draw_cb, LV_EVENT_DRAW_MAIN, NULL);

    let xrow = box_(ar);
    size(xrow, pct(100), SIZE_CONTENT);
    flex_row(xrow);
    flex_align(
        xrow,
        LV_FLEX_ALIGN_SPACE_BETWEEN,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    label(xrow, f12(), pal::MUTED(), &fmt_clock(slot_time(0)));
    label(
        xrow,
        f12(),
        pal::MUTED(),
        &fmt_clock(slot_time(FUEL_SLOTS / 2)),
    );
    label(xrow, f12(), pal::MUTED(), tr(S::Now));

    // legend: which line is which, and when each was cheapest
    let legend = box_(scr);
    size(legend, pct(100), SIZE_CONTENT);
    pad_hor(legend, 10);
    pad_ver(legend, 5);
    pad_column(legend, 6);
    pad_row(legend, 2);
    flex_flow(legend, LV_FLEX_FLOW_ROW_WRAP);
    flex_align(
        legend,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    for k in [f.sort, other(f.sort)] {
        let item = box_(legend); // dot and text stay together when the row wraps
        size(item, SIZE_CONTENT, SIZE_CONTENT);
        flex_row(item);
        flex_align(
            item,
            LV_FLEX_ALIGN_START,
            LV_FLEX_ALIGN_CENTER,
            LV_FLEX_ALIGN_CENTER,
        );
        pad_column(item, 6);
        dot(item, 8, fuel_color(k));
        let gap = if k == f.sort { "   " } else { "" };
        let line = match hist_low_index(fuel_hist(k)) {
            Some(li) => format!(
                "{} {}{}",
                fuel_name(k),
                fill(tr(S::LowAt), &[&fmt_clock(slot_time(li))]),
                gap
            ),
            None => format!("{}{}", fuel_name(k), gap),
        };
        label(
            item,
            f12(),
            if k == f.sort {
                pal::TEXT()
            } else {
                pal::MUTED()
            },
            &line,
        );
    }
    let src = label(scr, f12(), pal::FAINT(), "MTS-K · Tankerkönig · TankPuls");
    add_flag(src, LV_OBJ_FLAG_FLOATING);
    align(src, LV_ALIGN_TOP_RIGHT, -10, 42);

    let fs = fu();
    let old = fs.trend;
    fs.trend = scr;
    if old.is_null() {
        load_anim(scr, LV_SCR_LOAD_ANIM_MOVE_TOP, 180);
    } else {
        load_anim(scr, LV_SCR_LOAD_ANIM_NONE, 0);
        delete_later(old, 100);
    }
}

pub fn open_trend() {
    build_trend();
    one_shot(&mut fu().trend_timeout, trend_timeout_cb, 45000);
}

/// Call after `st().fuel` changed (new fuel message).
pub fn on_fuel() {
    let fs = fu();
    if fs.scr.is_null() {
        return;
    }
    let f = &st().fuel;
    if f.set && !f.place.is_empty() {
        set_text(fs.sub, &format!("{} · {} km", f.place, f.radius));
    } else {
        set_text(fs.sub, "");
    }
    sort_list();
    for (i, r) in fs.rows.iter().enumerate() {
        hide(*r, i >= f.st.len());
        invalidate(*r);
    }
    for t in fs.tiles {
        invalidate(t);
    }

    // nothing to list: say why
    if !f.st.is_empty() {
        hide(fs.empty, true);
    } else {
        let (title, body): (&str, &str) = if !f.received || !f.set {
            (tr(S::FuelSetupTitle), tr(S::FuelSetupBody))
        } else if !f.err.is_empty() {
            (&f.err, tr(S::FuelCheck))
        } else {
            (tr(S::FuelLoading), "")
        };
        set_text(fs.empty_title, title);
        set_text(fs.empty_body, body);
        hide(fs.empty, false);
    }
    hide(fs.trend_btn, f.st.is_empty());
    if !fs.trend.is_null() {
        build_trend();
    }
    tick();
}
