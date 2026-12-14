//! Thin helpers over the raw LVGL bindings: colours, text, the widgets every screen
//! uses and the draw primitives. LVGL runs on one thread, so the UI keeps its state in
//! plain globals (`G`).

use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::c_void;

pub use lvgl_sys::*;

pub type Obj = *mut lv_obj_t;
pub type Font = *const lv_font_t;
pub type Layer = *mut lv_layer_t;
pub type EventCb = unsafe extern "C" fn(*mut lv_event_t);

/// A global for single-threaded LVGL code.
pub struct G<T>(UnsafeCell<T>);
unsafe impl<T> Sync for G<T> {}
impl<T> G<T> {
    pub const fn new(v: T) -> Self {
        Self(UnsafeCell::new(v))
    }
    #[allow(clippy::mut_from_ref)]
    pub fn get(&self) -> &mut T {
        // SAFETY: LVGL and the UI run on a single thread and never re-enter a borrow
        // across an LVGL call that comes back into the same global.
        unsafe { &mut *self.0.get() }
    }
}

// ------------------------------------------------------------------ values --

// The coordinate macros of lv_area.h (LVGL 9), which bindgen cannot translate.
const COORD_TYPE_SPEC: i32 = 1 << 29;
const COORD_MAX: i32 = (1 << 29) - 1;
const PCT_POS_MAX: i32 = (COORD_MAX - 1) / 2;
pub const RADIUS_CIRCLE: i32 = 0x7FFF;
pub const SIZE_CONTENT: i32 = COORD_MAX | COORD_TYPE_SPEC;
pub const fn pct(x: i32) -> i32 {
    let v = if x < 0 {
        PCT_POS_MAX - if x > -PCT_POS_MAX { x } else { -PCT_POS_MAX }
    } else if x < PCT_POS_MAX {
        x
    } else {
        PCT_POS_MAX
    };
    v | COORD_TYPE_SPEC
}
pub const OPA_TRANSP: u8 = 0;
pub const OPA_10: u8 = 25;
pub const OPA_20: u8 = 51;
pub const OPA_30: u8 = 76;
pub const OPA_40: u8 = 102;
pub const OPA_50: u8 = 127;
pub const OPA_60: u8 = 153;
pub const OPA_70: u8 = 178;
pub const OPA_80: u8 = 204;
pub const OPA_90: u8 = 229;
pub const OPA_COVER: u8 = 255;

pub fn c(hex: u32) -> lv_color_t {
    lv_color_t {
        blue: (hex & 0xFF) as u8,
        green: ((hex >> 8) & 0xFF) as u8,
        red: ((hex >> 16) & 0xFF) as u8,
    }
}

/// The background colour set on an object (LVGL's getter is an inline function).
pub fn style_bg_color(o: Obj) -> u32 {
    unsafe { hex(lv_obj_get_style_prop(o, 0, LV_STYLE_BG_COLOR as _).color) }
}

pub fn hex(c: lv_color_t) -> u32 {
    ((c.red as u32) << 16) | ((c.green as u32) << 8) | c.blue as u32
}

/// `lv_color_lighten` as 0xRRGGBB.
pub fn lighten(color: u32, lvl: u8) -> u32 {
    hex(unsafe { lv_color_lighten(c(color), lvl) })
}

pub fn pt(x: i32, y: i32) -> lv_point_t {
    lv_point_t { x, y }
}

/// A point from float coordinates, rounded.
pub fn ptf(x: f32, y: f32) -> lv_point_t {
    pt(lround(x), lround(y))
}

pub fn area(x1: i32, y1: i32, x2: i32, y2: i32) -> lv_area_t {
    lv_area_t { x1, y1, x2, y2 }
}

pub fn aw(a: &lv_area_t) -> i32 {
    a.x2 - a.x1 + 1
}

pub fn ah(a: &lv_area_t) -> i32 {
    a.y2 - a.y1 + 1
}

pub fn area_center(a: &lv_area_t) -> lv_point_t {
    pt((a.x1 + a.x2) / 2, (a.y1 + a.y2) / 2)
}

pub fn tick() -> u32 {
    unsafe { lv_tick_get() }
}

pub fn trigo_sin(deg: i32) -> i32 {
    unsafe { lv_trigo_sin(deg as i16) }
}

pub fn trigo_cos(deg: i32) -> i32 {
    trigo_sin(deg + 90)
}

/// Point at `deg` (clockwise from the right, as LVGL counts) on a circle of radius `r`.
pub fn polar(c: lv_point_t, r: i32, deg: i32) -> lv_point_t {
    let deg = deg % 360;
    pt(
        c.x + ((r * trigo_cos(deg)) >> LV_TRIGO_SHIFT),
        c.y + ((r * trigo_sin(deg)) >> LV_TRIGO_SHIFT),
    )
}

// -------------------------------------------------------------------- text --

/// A NUL-terminated copy for LVGL, which copies label texts itself.
pub fn cstr(s: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(s.len() + 1);
    v.extend_from_slice(s.as_bytes());
    v.push(0);
    v
}

pub fn set_text(l: Obj, s: &str) {
    let t = cstr(s);
    unsafe { lv_label_set_text(l, t.as_ptr().cast()) }
}

// ----------------------------------------------------------------- objects --

pub fn obj_create(parent: Obj) -> Obj {
    unsafe { lv_obj_create(parent) }
}

/// A plain container: no styles, not clickable, not scrollable.
pub fn box_(parent: Obj) -> Obj {
    unsafe {
        let o = lv_obj_create(parent);
        lv_obj_remove_style_all(o);
        lv_obj_remove_flag(o, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_remove_flag(o, LV_OBJ_FLAG_SCROLLABLE);
        o
    }
}

pub fn label(parent: Obj, font: Font, color: u32, text: &str) -> Obj {
    unsafe {
        let l = lv_label_create(parent);
        lv_obj_set_style_text_font(l, font, 0);
        lv_obj_set_style_text_color(l, c(color), 0);
        set_text(l, text);
        l
    }
}

pub fn size(o: Obj, w: i32, h: i32) {
    unsafe { lv_obj_set_size(o, w, h) }
}

pub fn pos(o: Obj, x: i32, y: i32) {
    unsafe { lv_obj_set_pos(o, x, y) }
}

pub fn align(o: Obj, a: lv_align_t, x: i32, y: i32) {
    unsafe { lv_obj_align(o, a, x, y) }
}

pub fn align_to(o: Obj, base: Obj, a: lv_align_t, x: i32, y: i32) {
    unsafe { lv_obj_align_to(o, base, a, x, y) }
}

pub fn center(o: Obj) {
    align(o, LV_ALIGN_CENTER as lv_align_t, 0, 0)
}

pub fn hide(o: Obj, hidden: bool) {
    unsafe {
        if hidden {
            lv_obj_add_flag(o, LV_OBJ_FLAG_HIDDEN);
        } else {
            lv_obj_remove_flag(o, LV_OBJ_FLAG_HIDDEN);
        }
    }
}

pub fn is_hidden(o: Obj) -> bool {
    unsafe { lv_obj_has_flag(o, LV_OBJ_FLAG_HIDDEN) }
}

pub fn invalidate(o: Obj) {
    if !o.is_null() {
        unsafe { lv_obj_invalidate(o) }
    }
}

pub fn on(o: Obj, cb: EventCb, code: lv_event_code_t, user: *mut c_void) {
    unsafe {
        lv_obj_add_event_cb(o, Some(cb), code, user);
    }
}

pub fn coords(o: Obj) -> lv_area_t {
    let mut a = lv_area_t::default();
    unsafe { lv_obj_get_coords(o, &mut a) };
    a
}

pub fn user_data(o: Obj) -> isize {
    unsafe { lv_obj_get_user_data(o) as isize }
}

pub fn set_user_data(o: Obj, v: isize) {
    unsafe { lv_obj_set_user_data(o, v as *mut c_void) }
}

pub fn event_target(e: *mut lv_event_t) -> Obj {
    unsafe { lv_event_get_target(e) as Obj }
}

pub fn event_layer(e: *mut lv_event_t) -> Layer {
    unsafe { lv_event_get_layer(e) }
}

pub fn event_user(e: *mut lv_event_t) -> *mut c_void {
    unsafe { lv_event_get_user_data(e) }
}

pub fn bg(o: Obj, color: u32, opa: u8) {
    unsafe {
        lv_obj_set_style_bg_opa(o, opa, 0);
        lv_obj_set_style_bg_color(o, c(color), 0);
    }
}

pub fn radius(o: Obj, r: i32) {
    unsafe { lv_obj_set_style_radius(o, r, 0) }
}

pub fn border(o: Obj, w: i32, color: u32) {
    unsafe {
        lv_obj_set_style_border_width(o, w, 0);
        lv_obj_set_style_border_color(o, c(color), 0);
    }
}

pub fn pad(o: Obj, p: i32) {
    unsafe {
        lv_obj_set_style_pad_left(o, p, 0);
        lv_obj_set_style_pad_right(o, p, 0);
        lv_obj_set_style_pad_top(o, p, 0);
        lv_obj_set_style_pad_bottom(o, p, 0);
    }
}

pub fn text_color(o: Obj, color: u32) {
    unsafe { lv_obj_set_style_text_color(o, c(color), 0) }
}

pub fn clickable(o: Obj, yes: bool) {
    unsafe {
        if yes {
            lv_obj_add_flag(o, LV_OBJ_FLAG_CLICKABLE);
        } else {
            lv_obj_remove_flag(o, LV_OBJ_FLAG_CLICKABLE);
        }
    }
}

// ------------------------------------------------------------------- draw --

pub fn draw_arc(
    layer: Layer,
    c: lv_point_t,
    r: i32,
    w: i32,
    from: i32,
    to: i32,
    color: u32,
    opa: u8,
    rounded: bool,
) {
    if to - from < 1 {
        return;
    }
    draw_arc_exact(layer, c, r, w, from % 360, to % 360, color, opa, rounded);
}

/// An arc with the angles as given (0..360 is a full ring).
pub fn draw_arc_exact(
    layer: Layer,
    c: lv_point_t,
    r: i32,
    w: i32,
    from: i32,
    to: i32,
    color: u32,
    opa: u8,
    rounded: bool,
) {
    unsafe {
        let mut a = lv_draw_arc_dsc_t::default();
        lv_draw_arc_dsc_init(&mut a);
        a.center = c;
        a.radius = r as u16 as _;
        a.width = w as _;
        a.start_angle = from as _;
        a.end_angle = to as _;
        a.color = self::c(color);
        a.opa = opa;
        rb_arc_rounded(&mut a, rounded);
        lv_draw_arc(layer, &a);
    }
}

pub fn draw_line(layer: Layer, p1: lv_point_t, p2: lv_point_t, w: i32, color: u32, opa: u8) {
    unsafe {
        let mut l = lv_draw_line_dsc_t::default();
        lv_draw_line_dsc_init(&mut l);
        l.p1.x = p1.x as _;
        l.p1.y = p1.y as _;
        l.p2.x = p2.x as _;
        l.p2.y = p2.y as _;
        l.width = w;
        l.color = c(color);
        l.opa = opa;
        rb_line_round(&mut l, true);
        lv_draw_line(layer, &l);
    }
}

pub fn draw_disc(layer: Layer, ctr: lv_point_t, r: i32, color: u32, opa: u8) {
    unsafe {
        let mut d = lv_draw_rect_dsc_t::default();
        lv_draw_rect_dsc_init(&mut d);
        d.bg_color = c(color);
        d.bg_opa = opa;
        d.radius = RADIUS_CIRCLE;
        let a = area(ctr.x - r, ctr.y - r, ctr.x + r, ctr.y + r);
        lv_draw_rect(layer, &d, &a);
    }
}

pub fn draw_box(
    layer: Layer,
    a: &lv_area_t,
    radius: i32,
    bg: u32,
    bg_opa: u8,
    border: i32,
    border_color: u32,
) {
    unsafe {
        let mut d = lv_draw_rect_dsc_t::default();
        lv_draw_rect_dsc_init(&mut d);
        d.radius = radius;
        d.bg_color = c(bg);
        d.bg_opa = bg_opa;
        if border > 0 {
            d.border_width = border;
            d.border_color = c(border_color);
            d.border_opa = OPA_COVER;
        }
        lv_draw_rect(layer, &d, a);
    }
}

pub fn draw_text(
    layer: Layer,
    a: &lv_area_t,
    font: Font,
    color: u32,
    opa: u8,
    text: &str,
    align: lv_text_align_t,
) {
    let t = cstr(text);
    unsafe {
        let mut l = lv_draw_label_dsc_t::default();
        lv_draw_label_dsc_init(&mut l);
        l.font = font;
        l.color = c(color);
        l.opa = opa;
        l.align = align;
        l.text = t.as_ptr().cast();
        // The text is copied for deferred drawing only with text_local set.
        rb_label_text_local(&mut l, true);
        lv_draw_label(layer, &l, a);
    }
}

pub fn font_height(f: Font) -> i32 {
    unsafe { lv_font_get_line_height(f) }
}

/// Rounds like C's lroundf.
pub fn lround(v: f32) -> i32 {
    libm::roundf(v) as i32
}

// ------------------------------------------------------------------ layout --

pub fn width(o: Obj, w: i32) {
    unsafe { lv_obj_set_width(o, w) }
}

pub fn height(o: Obj, h: i32) {
    unsafe { lv_obj_set_height(o, h) }
}

pub fn pad_hor(o: Obj, p: i32) {
    unsafe {
        lv_obj_set_style_pad_left(o, p, 0);
        lv_obj_set_style_pad_right(o, p, 0);
    }
}

pub fn pad_ver(o: Obj, p: i32) {
    unsafe {
        lv_obj_set_style_pad_top(o, p, 0);
        lv_obj_set_style_pad_bottom(o, p, 0);
    }
}

pub fn pad_row(o: Obj, p: i32) {
    unsafe { lv_obj_set_style_pad_row(o, p, 0) }
}

pub fn pad_column(o: Obj, p: i32) {
    unsafe { lv_obj_set_style_pad_column(o, p, 0) }
}

pub fn pad_gap(o: Obj, p: i32) {
    pad_row(o, p);
    pad_column(o, p);
}

pub fn flex_col(o: Obj) {
    unsafe { lv_obj_set_flex_flow(o, LV_FLEX_FLOW_COLUMN as _) }
}

pub fn flex_row(o: Obj) {
    unsafe { lv_obj_set_flex_flow(o, LV_FLEX_FLOW_ROW as _) }
}

pub fn flex_flow(o: Obj, f: lv_flex_flow_t) {
    unsafe { lv_obj_set_flex_flow(o, f) }
}

pub fn flex_align(o: Obj, main: lv_flex_align_t, cross: lv_flex_align_t, track: lv_flex_align_t) {
    unsafe { lv_obj_set_flex_align(o, main, cross, track) }
}

pub fn grow(o: Obj, g: u8) {
    unsafe { lv_obj_set_flex_grow(o, g) }
}

pub fn long_mode(l: Obj, m: lv_label_long_mode_t) {
    unsafe { lv_label_set_long_mode(l, m) }
}

pub fn text_align(o: Obj, a: lv_text_align_t) {
    unsafe { lv_obj_set_style_text_align(o, a, 0) }
}

pub fn add_flag(o: Obj, f: lv_obj_flag_t) {
    unsafe { lv_obj_add_flag(o, f) }
}

pub fn remove_flag(o: Obj, f: lv_obj_flag_t) {
    unsafe { lv_obj_remove_flag(o, f) }
}

pub fn ext_click(o: Obj, px: i32) {
    unsafe { lv_obj_set_ext_click_area(o, px) }
}

pub fn parent(o: Obj) -> Obj {
    unsafe { lv_obj_get_parent(o) }
}

pub fn set_parent(o: Obj, p: Obj) {
    unsafe { lv_obj_set_parent(o, p) }
}

pub fn clean(o: Obj) {
    unsafe { lv_obj_clean(o) }
}

pub fn delete(o: Obj) {
    if !o.is_null() {
        unsafe { lv_obj_delete(o) }
    }
}

pub fn screen() -> Obj {
    unsafe { lv_obj_create(core::ptr::null_mut()) }
}

pub fn active_screen() -> Obj {
    unsafe { lv_screen_active() }
}

pub fn load_screen(s: Obj) {
    unsafe { lv_screen_load(s) }
}

/// LVGL symbol constants (`LV_SYMBOL_*`) come as NUL-terminated byte strings.
pub fn sym(s: &'static [u8]) -> &'static str {
    let s = s.strip_suffix(&[0]).unwrap_or(s);
    core::str::from_utf8(s).unwrap_or("")
}

pub fn timer(cb: unsafe extern "C" fn(*mut lv_timer_t), period: u32) -> *mut lv_timer_t {
    unsafe { lv_timer_create(Some(cb), period, core::ptr::null_mut()) }
}

pub fn timer_delete(t: &mut *mut lv_timer_t) {
    if !t.is_null() {
        unsafe { lv_timer_delete(*t) };
        *t = core::ptr::null_mut();
    }
}

pub const NULL: *mut c_void = core::ptr::null_mut();

/// Room for an LVGL struct that bindgen cannot describe on every host (structs with
/// bitfields come out opaque on MSVC). Big enough and aligned; LVGL initialises it.
#[repr(C, align(8))]
pub struct Raw<const N: usize>([u8; N]);

impl<const N: usize> Raw<N> {
    pub const fn new() -> Self {
        Raw([0; N])
    }
    pub fn ptr<T>(&mut self) -> *mut T {
        self.0.as_mut_ptr() as *mut T
    }
}
