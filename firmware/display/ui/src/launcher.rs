//! The app overview: one tile per app (tracker, fuel, time) and empty slots for the
//! next ones. Opened by the footer button or a swipe up from the bottom edge; a swipe
//! down or 45 s without a touch goes back to the app it came from.

use libm::sinf;

use crate::app::*;
use crate::lv::*;
use crate::pal;
use crate::strings::S;
use crate::widgets::*;

struct Launcher {
    scr: Obj,
    clock: Obj,
    timeout: *mut lv_timer_t,
}

static LAUNCHER: G<Launcher> = G::new(Launcher {
    scr: NULLO,
    clock: NULLO,
    timeout: core::ptr::null_mut(),
});
const NULLO: Obj = core::ptr::null_mut();

fn la() -> &'static mut Launcher {
    LAUNCHER.get()
}

pub fn screen() -> Obj {
    la().scr
}

pub fn clock() -> Obj {
    la().clock
}

/// The screen of app `i`: 0 tracker, 1 fuel, 2 time.
fn app_screen(i: usize) -> Obj {
    match i {
        1 => crate::fuel::fu().scr,
        2 => crate::time::tm().scr,
        _ => crate::home::hm().home,
    }
}

pub fn close() {
    let l = la();
    if l.scr.is_null() || active_screen() != l.scr {
        return;
    }
    if !l.timeout.is_null() {
        unsafe { lv_timer_pause(l.timeout) };
    }
    load_anim(*CURRENT_APP.get(), LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 200);
}

unsafe extern "C" fn open_app_cb(e: *mut lv_event_t) {
    *CURRENT_APP.get() = app_screen(event_user(e) as usize);
    close();
}

/// Wavy pen underline under the name of the app that is open.
unsafe extern "C" fn app_mark_draw_cb(e: *mut lv_event_t) {
    if app_screen(event_user(e) as usize) != *CURRENT_APP.get() {
        return;
    }
    let a = coords(event_target(e));
    let cy = (a.y1 + a.y2) / 2;
    let mut prev = pt(a.x1, cy);
    let mut x = a.x1 + 3;
    while x <= a.x2 {
        let q = ptf(x as f32, cy as f32 + sinf((x - a.x1) as f32 * 0.45) * 1.3);
        draw_line(event_layer(e), prev, q, 2, pal::PEACH(), OPA_COVER);
        prev = q;
        x += 3;
    }
}

fn app_tile(parent: Obj, w: i32, h: i32) -> Obj {
    let t = obj_create(parent);
    unsafe { lv_obj_remove_style_all(t) };
    remove_flag(t, LV_OBJ_FLAG_SCROLLABLE);
    size(t, w, h);
    flex_col(t);
    flex_align(
        t,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_row(t, 8);
    t
}

/// One app on the launcher: a tile with its drawn icon on a warm square and its name.
fn app_entry(grid: Obj, w: i32, h: i32, icon_cb: EventCb, name: &str, app: usize) -> Obj {
    let t = app_tile(grid, w, h);
    add_flag(t, LV_OBJ_FLAG_CLICKABLE);
    radius(t, 10);
    bg(t, pal::CARD(), OPA_COVER);
    unsafe { lv_obj_set_style_bg_color(t, c(pal::CARD_EDGE()), LV_STATE_PRESSED as u32) };
    border(t, 1, pal::CARD_EDGE());
    pad_row(t, 6);
    on(t, open_app_cb, LV_EVENT_CLICKED, app as *mut _);
    let icon = box_(t);
    size(icon, 58, 58);
    radius(icon, 14);
    bg(icon, pal::t().icon_top, OPA_COVER);
    unsafe {
        lv_obj_set_style_bg_grad_color(icon, c(pal::t().icon_bot), 0);
        lv_obj_set_style_bg_grad_dir(icon, LV_GRAD_DIR_VER, 0);
    }
    border(icon, 1, pal::t().icon_edge);
    on(icon, icon_cb, LV_EVENT_DRAW_MAIN_END, NULL);
    label(t, f14(), pal::TEXT(), name);
    let mark = box_(t);
    size(mark, 34, 5);
    on(mark, app_mark_draw_cb, LV_EVENT_DRAW_MAIN, app as *mut _);
    t
}

unsafe extern "C" fn pump_icon_draw_cb(e: *mut lv_event_t) {
    let a = coords(event_target(e));
    crate::fuel::draw_pump(
        event_layer(e),
        &area(a.x1 + 10, a.y1 + 9, a.x2 - 9, a.y2 - 10),
        pal::PEACH(),
        pal::t().icon_shadow,
    );
}

/// Empty slot for a future app: a dashed outline, sketched rather than boxed.
unsafe extern "C" fn slot_draw_cb(e: *mut lv_event_t) {
    let layer = event_layer(e);
    let a = coords(event_target(e));
    let k = 8; // open corners
    let seg = [
        [a.x1 + k, a.y1, a.x2 - k, a.y1],
        [a.x1 + k, a.y2, a.x2 - k, a.y2],
        [a.x1, a.y1 + k, a.x1, a.y2 - k],
        [a.x2, a.y1 + k, a.x2, a.y2 - k],
    ];
    unsafe {
        let mut l = lv_draw_line_dsc_t::default();
        lv_draw_line_dsc_init(&mut l);
        l.color = c(pal::CARD_EDGE());
        l.width = 1;
        l.dash_width = 5;
        l.dash_gap = 4;
        for s in seg {
            l.p1.x = s[0] as _;
            l.p1.y = s[1] as _;
            l.p2.x = s[2] as _;
            l.p2.y = s[3] as _;
            lv_draw_line(layer, &l);
        }
    }
}

unsafe extern "C" fn close_cb(_: *mut lv_event_t) {
    close();
}
unsafe extern "C" fn timeout_cb(_: *mut lv_timer_t) {
    close();
}

pub fn build() {
    let ly_ = ly();
    let l = la();
    l.scr = plain_screen();
    flex_col(l.scr);

    let header = box_(l.scr);
    size(header, pct(100), HEADER_H);
    pad_hor(header, 12);
    flex_row(header);
    flex_align(
        header,
        LV_FLEX_ALIGN_SPACE_BETWEEN,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    label(header, f20(), pal::TEXT(), tr(S::Apps));
    l.clock = label(header, f20(), pal::MUTED(), "--:--");

    let grid = box_(l.scr);
    width(grid, pct(100));
    grow(grid, 1);
    pad(grid, 12);
    pad_gap(grid, 10);
    flex_flow(grid, LV_FLEX_FLOW_ROW_WRAP);
    unsafe { lv_obj_set_style_pad_bottom(grid, 40, 0) }; // leave the close button free
    flex_align(
        grid,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );

    let cols = if ly_.landscape { 3 } else { 2 };
    let tw = (ly_.w - 24 - 10 * (cols - 1)) / cols;
    let th = if ly_.landscape { 112 } else { 102 };

    app_entry(grid, tw, th, tracker_icon_draw_cb, tr(S::AppTracker), 0);
    app_entry(grid, tw, th, pump_icon_draw_cb, tr(S::AppFuel), 1);
    let time_tile = app_entry(
        grid,
        tw,
        th,
        crate::time::stopwatch_icon_draw_cb,
        tr(S::AppTime),
        2,
    );
    on(
        time_tile,
        crate::time::tile_draw_cb,
        LV_EVENT_DRAW_MAIN_END,
        NULL,
    );

    // room for the next apps: fill the last row
    let mut i = 3;
    while i % cols != 0 {
        let slot = app_tile(grid, tw, th);
        on(slot, slot_draw_cb, LV_EVENT_DRAW_MAIN, NULL);
        i += 1;
    }

    let back = icon_button(
        l.scr,
        56,
        28,
        f14(),
        pal::MUTED(),
        sym(LV_SYMBOL_DOWN),
        close_cb,
    );
    add_flag(back, LV_OBJ_FLAG_FLOATING);
    align(back, LV_ALIGN_BOTTOM_MID, 0, -6);

    // Unattended, the launcher goes back to the app it was opened from.
    l.timeout = timer(timeout_cb, 45000);
    unsafe { lv_timer_pause(l.timeout) };
}

pub fn open() {
    let l = la();
    if active_screen() != *CURRENT_APP.get() {
        return;
    }
    unsafe {
        lv_label_set_text(l.clock, lv_label_get_text(crate::home::hm().clock));
        lv_timer_reset(l.timeout);
        lv_timer_resume(l.timeout);
    }
    load_anim(l.scr, LV_SCR_LOAD_ANIM_MOVE_TOP, 220);
}

struct Touch {
    down: bool,
    fired: bool,
    start_y: i32,
    start_screen: Obj,
}
static TOUCH: G<Touch> = G::new(Touch {
    down: false,
    fired: false,
    start_y: 0,
    start_screen: NULLO,
});

/// Feed every touch sample here before LVGL sees it. Returns true while a launcher
/// swipe owns the finger; report "released" to LVGL then so no widget reacts to it.
pub fn on_touch(pressed: bool, _x: i32, y: i32) -> bool {
    let t = TOUCH.get();
    let l = la();
    if !pressed {
        let was = t.fired;
        t.down = false;
        t.fired = false;
        return was;
    }
    if t.fired {
        return true; // keep the rest of this swipe away from the widgets
    }
    if !t.down {
        t.down = true;
        t.start_y = y;
        t.start_screen = active_screen();
        if t.start_screen == l.scr && !l.timeout.is_null() {
            unsafe { lv_timer_reset(l.timeout) };
        }
        return false;
    }
    let app = *CURRENT_APP.get();
    if t.start_screen == app
        && active_screen() == app
        && t.start_y >= ly().h - SWIPE_ZONE
        && t.start_y - y >= SWIPE_DIST
    {
        t.fired = true;
        open();
    } else if t.start_screen == l.scr && active_screen() == l.scr && y - t.start_y >= SWIPE_DIST {
        t.fired = true;
        close();
    }
    // A swipe that began on a footer button must not end as a tap on it.
    if t.fired {
        unsafe { lv_indev_reset(core::ptr::null_mut(), core::ptr::null_mut()) };
    }
    t.fired
}
