//! Station map. A tap on a station opens its sketch map: the roads, rivers and parks
//! between your place and the station, drawn in by a pen, a dashed way from "you" to the
//! pump, a scale bar and the prices. The app does the geography and sends pixel lines
//! ("map" message); the display only draws them.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use libm::sqrtf;

use crate::app::*;
use crate::fuel::{draw_price, fu, fuel_color, pen_loop, st_price, text_w};
use crate::lv::*;
use crate::pal;
use crate::state::{FuelSort, Station};
use crate::strings::S;
use crate::widgets::*;

/// The map's colours come from the theme: paper, roads, rail, water, parks.
#[allow(non_snake_case)]
mod mappal {
    use crate::pal::t;
    pub fn PAPER() -> u32 {
        t().map[0]
    }
    pub fn MINOR() -> u32 {
        t().map[1]
    }
    pub fn TERTIARY() -> u32 {
        t().map[2]
    }
    pub fn MAIN() -> u32 {
        t().map[3]
    }
    pub fn MOTORWAY() -> u32 {
        t().map[4]
    }
    pub fn RAIL() -> u32 {
        t().map[5]
    }
    pub fn WATER() -> u32 {
        t().map[6]
    }
    pub fn PARK() -> u32 {
        t().map[7]
    }
}

/// The app's answer to a map request.
pub struct MapAnswer<'a> {
    pub id: &'a str,
    pub err: &'a str,
    pub hx: i32,
    pub hy: i32,
    pub sx: i32,
    pub sy: i32,
    /// Metres per 100 px.
    pub mpx: i32,
    pub lines: &'a str,
}

struct Map {
    station: Obj,
    canvas: Obj,
    overlay: Obj,
    note: Obj,
    buf: *mut lv_draw_buf_t,
    pen: *mut lv_timer_t,
    timeout: *mut lv_timer_t,
    wait: *mut lv_timer_t,
    /// A copy: new prices must not swap the station under the finger.
    st: Option<Station>,
    w: i32,
    h: i32,
    lines: Vec<u8>,
    pos: usize,
    kind: u8,
    have_prev: bool,
    prev: lv_point_t,
    rail_carry: f32,
    points: i32,
    drawn: i32,
    ready: bool,
    home: lv_point_t,
    spot: lv_point_t,
    mpx: i32,
}

const N: Obj = core::ptr::null_mut();
const T: *mut lv_timer_t = core::ptr::null_mut();
static MAP: G<Map> = G::new(Map {
    station: N,
    canvas: N,
    overlay: N,
    note: N,
    buf: core::ptr::null_mut(),
    pen: T,
    timeout: T,
    wait: T,
    st: None,
    w: 0,
    h: 0,
    lines: Vec::new(),
    pos: 0,
    kind: 3,
    have_prev: false,
    prev: lv_point_t { x: 0, y: 0 },
    rail_carry: 0.0,
    points: 0,
    drawn: 0,
    ready: false,
    home: lv_point_t { x: 0, y: 0 },
    spot: lv_point_t { x: 0, y: 0 },
    mpx: 0,
});

fn mp() -> &'static mut Map {
    MAP.get()
}

pub fn is_open() -> bool {
    !mp().station.is_null()
}

fn digit(c: u8) -> i32 {
    match c {
        b'A'..=b'Z' => (c - b'A') as i32,
        b'a'..=b'z' => (c - b'a') as i32 + 26,
        b'0'..=b'9' => (c - b'0') as i32 + 52,
        b'-' => 62,
        b'_' => 63,
        _ => 0,
    }
}

fn style(kind: u8) -> (u32, i32, u8) {
    match kind {
        0 => (mappal::MOTORWAY(), 4, OPA_COVER),
        1 => (mappal::MAIN(), 3, OPA_COVER),
        2 => (mappal::TERTIARY(), 2, OPA_COVER),
        4 => (mappal::RAIL(), 1, OPA_COVER),
        5 => (mappal::WATER(), 2, OPA_80),
        6 => (mappal::PARK(), 1, OPA_70),
        _ => (mappal::MINOR(), 1, OPA_COVER),
    }
}

/// One stroke of the pen. Rails get their sleepers, every 6 px across the line.
fn segment(m: &mut Map, layer: Layer, a: lv_point_t, b: lv_point_t) {
    let (color, w, opa) = style(m.kind);
    draw_line(layer, a, b, w, color, opa);
    if m.kind == 4 {
        let (dx, dy) = ((b.x - a.x) as f32, (b.y - a.y) as f32);
        let len = sqrtf(dx * dx + dy * dy);
        if len < 0.5 {
            return;
        }
        let mut t = 6.0 - m.rail_carry;
        while t <= len {
            let (x, y) = (a.x as f32 + dx * t / len, a.y as f32 + dy * t / len);
            let (nx, ny) = (-dy / len * 2.5, dx / len * 2.5);
            draw_line(
                layer,
                ptf(x - nx, y - ny),
                ptf(x + nx, y + ny),
                1,
                color,
                opa,
            );
            t += 6.0;
        }
        m.rail_carry = len - (t - 6.0);
    }
}

/// Draws the next `budget` points of the line string into the canvas.
fn pen_step(mut budget: i32) {
    let m = mp();
    if m.canvas.is_null() || m.lines.is_empty() {
        return;
    }
    let mut layer_raw = Raw::<512>::new();
    let layer = layer_raw.ptr::<lv_layer_t>();
    unsafe { lv_canvas_init_layer(m.canvas, layer) };
    let len = m.lines.len();
    while budget > 0 && m.pos < len {
        let c = m.lines[m.pos];
        if c == b'.' {
            m.pos += 1;
            m.have_prev = false;
            continue;
        }
        if !m.have_prev && c.is_ascii_digit() && (m.pos == 0 || m.lines[m.pos - 1] == b'.') {
            m.kind = c - b'0';
            m.rail_carry = 0.0;
            m.pos += 1;
            continue;
        }
        if m.pos + 4 > len {
            m.pos = len;
            break;
        }
        let s = &m.lines[m.pos..m.pos + 4];
        let p = pt(
            digit(s[0]) * 64 + digit(s[1]) - 64,
            digit(s[2]) * 64 + digit(s[3]) - 64,
        );
        m.pos += 4;
        if m.have_prev {
            let prev = m.prev;
            segment(m, layer, prev, p);
        }
        m.prev = p;
        m.have_prev = true;
        m.drawn += 1;
        budget -= 1;
    }
    unsafe { lv_canvas_finish_layer(m.canvas, layer) };
    if !m.overlay.is_null() {
        invalidate(m.overlay);
    }
}

/// Distance for the scale bar: a round number between about 40 and 90 px.
fn scale(mpx: i32) -> (i32, String) {
    const STEPS: [i64; 11] = [50, 100, 200, 250, 500, 1000, 2000, 2500, 5000, 10000, 20000];
    let mpx = mpx.max(1) as i64;
    let mut m = STEPS[0];
    for s in STEPS {
        if s * 100 / mpx > 90 {
            break;
        }
        m = s;
    }
    let px = (m * 100 / mpx) as i32;
    let t = if m >= 1000 {
        if m % 1000 != 0 {
            format!(
                "{}{}{} km",
                m / 1000,
                if de() { ',' } else { '.' },
                (m % 1000) / 100
            )
        } else {
            format!("{} km", m / 1000)
        }
    } else {
        format!("{m} m")
    };
    (px, t)
}

/// Little house for "you": walls, roof, door, drawn with the pen.
fn draw_house(layer: Layer, c: lv_point_t, color: u32) {
    draw_disc(layer, c, 13, mappal::PAPER(), OPA_80);
    draw_box(
        layer,
        &area(c.x - 6, c.y - 2, c.x + 6, c.y + 8),
        1,
        pal::BG(),
        OPA_COVER,
        2,
        color,
    );
    draw_line(
        layer,
        pt(c.x - 9, c.y),
        pt(c.x, c.y - 9),
        2,
        color,
        OPA_COVER,
    );
    draw_line(
        layer,
        pt(c.x, c.y - 9),
        pt(c.x + 9, c.y),
        2,
        color,
        OPA_COVER,
    );
    draw_line(
        layer,
        pt(c.x, c.y + 3),
        pt(c.x, c.y + 7),
        3,
        color,
        OPA_COVER,
    );
}

/// A text on a small dark pill, kept inside `bounds`; placed above `at`, or below when
/// there is no room. Returns its area.
fn tag(layer: Layer, b: &lv_area_t, at: lv_point_t, gap: i32, t: &str, color: u32) -> lv_area_t {
    let (w, h) = (text_w(t, f12()) + 12, 18);
    let x = (b.x1 + 2).max((at.x - w / 2).min(b.x2 - 2 - w));
    let mut y = at.y - gap - h;
    if y < b.y1 + 2 {
        y = at.y + gap;
    }
    let r = area(x, y, x + w - 1, y + h - 1);
    draw_box(layer, &r, 6, pal::BG(), OPA_90, 1, pal::CARD_EDGE());
    draw_text(
        layer,
        &area(x + 6, y + 2, r.x2 - 4, r.y2),
        f12(),
        color,
        OPA_COVER,
        t,
        LV_TEXT_ALIGN_LEFT as _,
    );
    r
}

fn text(layer: Layer, a: lv_area_t, t: &str, color: u32) {
    draw_text(
        layer,
        &a,
        f12(),
        color,
        OPA_COVER,
        t,
        LV_TEXT_ALIGN_LEFT as _,
    );
}

unsafe extern "C" fn overlay_draw_cb(e: *mut lv_event_t) {
    let m = mp();
    if !m.ready {
        return;
    }
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let home = pt(a.x1 + m.home.x, a.y1 + m.home.y);
    let spot = pt(a.x1 + m.spot.x, a.y1 + m.spot.y);
    let progress = if m.points > 0 {
        (m.drawn as f32 / m.points as f32).min(1.0)
    } else {
        1.0
    };

    // the way there, dashed by hand, growing with the drawing
    let (dx, dy) = ((spot.x - home.x) as f32, (spot.y - home.y) as f32);
    let full = sqrtf(dx * dx + dy * dy);
    let len = full * progress;
    if full > 1.0 {
        let mut t = 12.0;
        while t < len - 10.0 {
            let t2 = (t + 5.0).min(len - 10.0);
            let (hx, hy) = (home.x as f32, home.y as f32);
            draw_line(
                layer,
                ptf(hx + dx * t / full, hy + dy * t / full),
                ptf(hx + dx * t2 / full, hy + dy * t2 / full),
                2,
                pal::TEXT(),
                OPA_COVER,
            );
            t += 9.0;
        }
    }

    // compass and scale, top right and bottom left
    let n = pt(a.x2 - 16, a.y1 + 22);
    draw_box(
        layer,
        &area(n.x - 11, n.y - 13, n.x + 11, n.y + 24),
        8,
        pal::BG(),
        OPA_70,
        0,
        0,
    );
    draw_line(
        layer,
        pt(n.x, n.y + 8),
        pt(n.x, n.y - 8),
        2,
        pal::MUTED(),
        OPA_COVER,
    );
    draw_line(
        layer,
        pt(n.x - 4, n.y - 4),
        pt(n.x, n.y - 9),
        2,
        pal::MUTED(),
        OPA_COVER,
    );
    draw_line(
        layer,
        pt(n.x + 4, n.y - 4),
        pt(n.x, n.y - 9),
        2,
        pal::MUTED(),
        OPA_COVER,
    );
    draw_text(
        layer,
        &area(n.x - 10, n.y + 9, n.x + 10, n.y + 24),
        f12(),
        pal::MUTED(),
        OPA_COVER,
        "N",
        LV_TEXT_ALIGN_CENTER as _,
    );
    if m.mpx > 0 {
        let (px, t) = scale(m.mpx);
        let (x, y) = (a.x1 + 10, a.y2 - 10);
        let tw = text_w(&t, f12());
        draw_box(
            layer,
            &area(x - 4, y - 20, x + tw + 4, y - 5),
            5,
            pal::BG(),
            OPA_70,
            0,
            0,
        );
        draw_line(layer, pt(x, y), pt(x + px, y), 5, pal::BG(), OPA_70);
        draw_line(layer, pt(x, y), pt(x + px, y), 2, pal::TEXT(), OPA_COVER);
        draw_line(layer, pt(x, y - 4), pt(x, y + 1), 2, pal::TEXT(), OPA_COVER);
        draw_line(
            layer,
            pt(x + px, y - 4),
            pt(x + px, y + 1),
            2,
            pal::TEXT(),
            OPA_COVER,
        );
        text(layer, area(x, y - 20, x + 80, y - 5), &t, pal::TEXT());
    }
    let osm = "© OpenStreetMap";
    let ow = text_w(osm, f12());
    draw_box(
        layer,
        &area(a.x2 - ow - 10, a.y2 - 16, a.x2 + 6, a.y2 + 6),
        6,
        pal::BG(),
        OPA_70,
        0,
        0,
    );
    text(
        layer,
        area(a.x2 - ow - 5, a.y2 - 15, a.x2, a.y2),
        osm,
        pal::MUTED(),
    );

    // you, and the station ringed by hand with its name on a tag
    draw_house(layer, home, pal::TEXT());
    draw_disc(layer, spot, 7, pal::PEACH(), OPA_COVER);
    draw_disc(layer, spot, 3, pal::BG(), OPA_COVER);
    pen_loop(layer, spot, 13, 12, pal::PEACH(), 2);
    let name = m.st.as_ref().map(|s| s.name.as_str()).unwrap_or("");
    let tg = tag(layer, &a, spot, 16, name, pal::TEXT());
    // "you" beside the house, on the side away from the station
    let you_t = tr(S::You);
    let yw = text_w(you_t, f12()) + 12;
    let away = if spot.x >= home.x {
        home.x - 16 - yw
    } else {
        home.x + 16
    };
    let toward = if spot.x >= home.x {
        home.x + 16
    } else {
        home.x - 16 - yw
    };
    let spots = [
        area(away, home.y - 9, away + yw - 1, home.y + 8),
        area(toward, home.y - 9, toward + yw - 1, home.y + 8),
        area(
            home.x - yw / 2,
            home.y - 34,
            home.x - yw / 2 + yw - 1,
            home.y - 17,
        ),
    ];
    for you in spots {
        let overlap = you.x1 <= tg.x2 && tg.x1 <= you.x2 && you.y1 <= tg.y2 && tg.y1 <= you.y2;
        if overlap || you.x1 <= a.x1 || you.x2 >= a.x2 || you.y1 <= a.y1 || you.y2 >= a.y2 {
            continue;
        }
        draw_box(layer, &you, 6, pal::BG(), OPA_90, 1, pal::CARD_EDGE());
        text(
            layer,
            area(you.x1 + 6, you.y1 + 1, you.x2, you.y2),
            you_t,
            pal::MUTED(),
        );
        break;
    }
}

pub fn close_station() {
    let m = mp();
    if m.station.is_null() {
        return;
    }
    timer_delete(&mut m.pen);
    timer_delete(&mut m.timeout);
    timer_delete(&mut m.wait);
    let old = m.station;
    m.station = N;
    m.canvas = N;
    m.overlay = N;
    m.note = N;
    m.lines = Vec::new();
    m.ready = false;
    load_anim(fu().scr, LV_SCR_LOAD_ANIM_MOVE_RIGHT, 180);
    delete_later(old, 250); // the canvas frees its buffer when it goes
}

fn note(t: &str, color: u32) {
    let m = mp();
    if m.note.is_null() {
        return;
    }
    set_text(m.note, t);
    text_color(m.note, color);
    hide(m.note, t.is_empty());
}

/// One price with its fuel's dot, for the strip under the map.
unsafe extern "C" fn price_draw_cb(e: *mut lv_event_t) {
    let Some(s) = mp().st.as_ref() else { return };
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let k = if event_user(e) as usize == 1 {
        FuelSort::Diesel
    } else {
        FuelSort::Petrol
    };
    let cy = (a.y1 + a.y2) / 2;
    let name = if k == FuelSort::Diesel {
        "Diesel".into()
    } else {
        format!("Super {}", st().fuel.petrol)
    };
    draw_disc(layer, pt(a.x1 + 4, a.y1 + 8), 4, fuel_color(k), OPA_COVER);
    text(
        layer,
        area(a.x1 + 12, a.y1, a.x2, a.y1 + 15),
        &name,
        pal::MUTED(),
    );
    draw_price(
        layer,
        a.x1 + 1,
        cy + 8,
        st_price(s, k),
        f16(),
        f12(),
        if s.open { pal::TEXT() } else { pal::MUTED() },
        false,
        OPA_COVER,
    );
}

unsafe extern "C" fn close_cb(_: *mut lv_event_t) {
    close_station();
}
unsafe extern "C" fn close_timer_cb(_: *mut lv_timer_t) {
    close_station();
}
unsafe extern "C" fn canvas_delete_cb(e: *mut lv_event_t) {
    let b = event_user(e) as *mut lv_draw_buf_t;
    let m = mp();
    if b == m.buf {
        m.buf = core::ptr::null_mut();
    }
    unsafe { lv_draw_buf_destroy(b) };
}
unsafe extern "C" fn wait_cb(_: *mut lv_timer_t) {
    if !mp().ready {
        note(tr(S::MapNone), pal::MUTED());
    }
}

pub fn open_station(slot: usize) {
    let f = &st().fuel;
    let Some(&idx) = fu().order.get(slot) else {
        return;
    };
    let Some(s) = f.st.get(idx) else { return };
    let s = s.clone();
    if is_open() {
        close_station();
    }
    let m = mp();

    let scr = plain_screen();
    flex_col(scr);
    add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
    on(scr, close_cb, LV_EVENT_CLICKED, NULL);

    // header: back, name, street
    let header = box_(scr);
    size(header, pct(100), 44);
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
        close_cb,
    );
    let titles = box_(header);
    grow(titles, 1);
    height(titles, SIZE_CONTENT);
    flex_col(titles);
    let title = label(titles, f16(), pal::TEXT(), &s.name);
    width(title, pct(100));
    long_mode(title, LV_LABEL_LONG_DOT);
    let street = label(titles, f12(), pal::MUTED(), &s.street);
    width(street, pct(100));
    long_mode(street, LV_LABEL_LONG_DOT);
    let sep = if de() { ',' } else { '.' };
    let dist = format!("{}{}{} km", s.dist / 10, sep, s.dist % 10);

    // the map: a canvas the pen draws into, markers on a layer above
    let card = box_(scr);
    width(card, pct(100));
    grow(card, 1);
    pad_hor(card, 8);
    let frame = box_(card);
    size(frame, pct(100), pct(100));
    radius(frame, 10);
    unsafe {
        lv_obj_set_style_clip_corner(frame, true, 0);
        lv_obj_set_style_border_post(frame, true, 0);
    }
    bg(frame, mappal::PAPER(), OPA_COVER);
    border(frame, 1, pal::CARD_EDGE());

    // under the map: distance and state, both prices
    let strip = box_(scr);
    size(strip, pct(100), 42);
    pad_hor(strip, 12);
    flex_row(strip);
    flex_align(
        strip,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_column(strip, 10);
    let where_ = box_(strip);
    grow(where_, 1);
    height(where_, SIZE_CONTENT);
    flex_col(where_);
    label(where_, f16(), pal::PEACH(), &dist);
    label(
        where_,
        f12(),
        if s.open { pal::GREEN() } else { pal::AMBER() },
        tr(if s.open { S::Open } else { S::Closed }),
    );
    for k in 0usize..2 {
        let p = box_(strip);
        size(p, 66, 36);
        on(p, price_draw_cb, LV_EVENT_DRAW_MAIN, k as *mut _);
    }
    m.st = Some(s);

    unsafe {
        lv_obj_update_layout(scr);
        m.w = lv_obj_get_content_width(frame);
        m.h = lv_obj_get_content_height(frame);
        m.buf = lv_draw_buf_create(m.w as u32, m.h as u32, LV_COLOR_FORMAT_RGB565 as _, 0);
        if !m.buf.is_null() {
            m.canvas = lv_canvas_create(frame);
            lv_canvas_set_draw_buf(m.canvas, m.buf);
            lv_canvas_fill_bg(m.canvas, c(mappal::PAPER()), OPA_COVER);
            on(m.canvas, canvas_delete_cb, LV_EVENT_DELETE, m.buf as *mut _);
        }
    }
    m.overlay = box_(frame);
    add_flag(m.overlay, LV_OBJ_FLAG_FLOATING);
    size(m.overlay, m.w, m.h);
    pos(m.overlay, 0, 0);
    on(m.overlay, overlay_draw_cb, LV_EVENT_DRAW_MAIN, NULL);
    m.note = label(frame, f14(), pal::MUTED(), tr(S::MapDrawing));
    width(m.note, pct(90));
    long_mode(m.note, LV_LABEL_LONG_WRAP);
    text_align(m.note, LV_TEXT_ALIGN_CENTER);
    center(m.note);

    m.station = scr;
    load_anim(scr, LV_SCR_LOAD_ANIM_MOVE_LEFT, 180);

    m.ready = false;
    let id = m.st.as_ref().map(|s| s.id.clone()).unwrap_or_default();
    if m.buf.is_null() || id.is_empty() {
        note(tr(S::MapNone), pal::MUTED());
    } else {
        (hooks().map_request)(&id, m.w, m.h);
        one_shot(&mut m.wait, wait_cb, 15000);
    }
    one_shot(&mut m.timeout, close_timer_cb, 60000);
}

unsafe extern "C" fn pen_cb(_: *mut lv_timer_t) {
    let m = mp();
    pen_step(30.max(m.points / 24));
    if m.pos >= m.lines.len() {
        m.drawn = m.points;
        invalidate(m.overlay);
        timer_delete(&mut m.pen);
    }
}

pub fn on_map(a: &MapAnswer) {
    let m = mp();
    if m.station.is_null() || m.st.as_ref().is_none_or(|s| s.id != a.id) {
        return;
    }
    timer_delete(&mut m.wait);
    if !a.err.is_empty() {
        note(a.err, pal::AMBER());
        return;
    }
    m.lines = a.lines.as_bytes().to_vec();
    m.pos = 0;
    m.have_prev = false;
    m.drawn = 0;
    m.points = 0;
    let l = &m.lines;
    let mut i = 0;
    while i < l.len() {
        if l[i] == b'.' || (l[i].is_ascii_digit() && (i == 0 || l[i - 1] == b'.')) {
            i += 1;
        } else {
            m.points += 1;
            i += 4;
        }
    }
    m.home = pt(a.hx, a.hy);
    m.spot = pt(a.sx, a.sy);
    m.mpx = a.mpx;
    m.ready = true;
    note("", pal::MUTED());
    if !m.canvas.is_null() {
        unsafe { lv_canvas_fill_bg(m.canvas, c(mappal::PAPER()), OPA_COVER) };
    }
    // the pen: about one second from the first stroke to the last
    timer_delete(&mut m.pen);
    m.pen = timer(pen_cb, 40);
    invalidate(m.overlay);
}
