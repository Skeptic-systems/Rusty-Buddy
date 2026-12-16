//! First screens: the buddy looks around for the app; a brand-new display explains
//! where to get it (QR code). When the app answers, the buddy cheers and home takes over.

use alloc::format;

use crate::app::*;
use crate::buddy::{self, Mood, SEARCH_BUDDY};
use crate::lv::*;
use crate::pal;
use crate::strings::S;
use crate::widgets::*;

pub const APP_URL: &str = "https://github.com/Skeptic-systems/Rusty-Buddy";
pub const APP_URL_SHORT: &str = "github.com/\nSkeptic-systems/\nRusty-Buddy";
pub const APP_URL_WIDE: &str = "github.com/Skeptic-systems/\nRusty-Buddy";

struct Setup {
    search: Obj,
    setup: Obj,
    title: Obj,
    body: Obj,
    help: Obj,
    dots: i32,
}
const N: Obj = core::ptr::null_mut();
static SETUP: G<Setup> = G::new(Setup {
    search: N,
    setup: N,
    title: N,
    body: N,
    help: N,
    dots: 0,
});

fn su() -> &'static mut Setup {
    SETUP.get()
}

pub fn search_screen() -> Obj {
    su().search
}

fn start_search_anim() {
    unsafe {
        let mut a_raw = Raw::<256>::new();
        let a = a_raw.ptr::<lv_anim_t>();
        lv_anim_init(a);
        lv_anim_set_var(a, SEARCH_BUDDY.get() as *mut _ as *mut _);
        lv_anim_set_exec_cb(a, Some(buddy::look_anim_cb));
        lv_anim_set_values(a, -100, 100);
        lv_anim_set_duration(a, 1100);
        lv_anim_set_playback_duration(a, 1100);
        lv_anim_set_playback_delay(a, 450);
        lv_anim_set_repeat_delay(a, 450);
        lv_anim_set_repeat_count(a, LV_ANIM_REPEAT_INFINITE);
        lv_anim_set_path_cb(a, Some(lv_anim_path_ease_in_out));
        lv_anim_start(a);
    }
}

pub fn show_setup() {
    if ly().found {
        return;
    }
    load_anim(su().setup, LV_SCR_LOAD_ANIM_MOVE_LEFT, 220);
}

unsafe extern "C" fn help_cb(_: *mut lv_event_t) {
    show_setup();
}

/// "Looking for the app", "Looking for the app.", ".." ...
unsafe extern "C" fn dots_cb(_: *mut lv_timer_t) {
    let s = su();
    if ly().found {
        return;
    }
    s.dots = (s.dots + 1) % 4;
    set_text(
        s.title,
        &format!("{}{}", tr(S::SearchTitle), &"..."[..s.dots as usize]),
    );
}

pub fn build_search() {
    let l = ly();
    let s = su();
    s.search = plain_screen();
    flex_col(s.search);
    flex_align(
        s.search,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_row(s.search, 6);

    // Room above the face so it can hop when the app shows up.
    let holder = box_(s.search);
    let sz = if l.landscape { 76 } else { 92 };
    size(holder, sz + 8, sz + 14);
    let b = SEARCH_BUDDY.get();
    buddy::create(b, holder, sz);
    align(b.face, LV_ALIGN_BOTTOM_MID, 0, 0);
    buddy::set_mood(b, Mood::Neutral);

    s.title = label(s.search, f20(), pal::PEACH(), tr(S::SearchTitle));
    s.body = label(s.search, f14(), pal::MUTED(), tr(S::SearchBody));
    width(s.body, if l.landscape { 260 } else { l.w - 28 });
    long_mode(s.body, LV_LABEL_LONG_WRAP);
    text_align(s.body, LV_TEXT_ALIGN_CENTER);
    s.help = text_button(s.search, tr(S::GetApp), false, help_cb);
    unsafe { lv_obj_set_style_margin_top(s.help, 4, 0) };

    start_search_anim();
    timer(dots_cb, 500);
}

unsafe extern "C" fn ok_cb(_: *mut lv_event_t) {
    ly().setup_seen = true;
    load_anim(su().search, LV_SCR_LOAD_ANIM_MOVE_RIGHT, 220);
}

pub fn build_setup() {
    let l = ly();
    let s = su();
    s.setup = plain_screen();
    pad(s.setup, if l.landscape { 12 } else { 8 });
    flex_flow(
        s.setup,
        if l.landscape {
            LV_FLEX_FLOW_ROW
        } else {
            LV_FLEX_FLOW_COLUMN
        },
    );
    flex_align(
        s.setup,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_gap(s.setup, 12);

    // Cream quiet zone around the code so phone cameras lock on quickly.
    let qr_size = if l.landscape { 112 } else { 104 };
    let qr_frame = box_(s.setup);
    size(qr_frame, qr_size + 12, qr_size + 12);
    // Dark modules on a light ground, whichever way round the theme is.
    let (qr_dark, qr_light) = if pal::light() {
        (pal::TEXT(), 0xFFFFFF)
    } else {
        (pal::BG(), pal::TEXT())
    };
    bg(qr_frame, qr_light, OPA_COVER);
    radius(qr_frame, 10);
    unsafe {
        let qr = lv_qrcode_create(qr_frame);
        lv_qrcode_set_size(qr, qr_size);
        lv_qrcode_set_dark_color(qr, c(qr_dark));
        lv_qrcode_set_light_color(qr, c(qr_light));
        lv_qrcode_update(qr, APP_URL.as_ptr() as *const _, APP_URL.len() as u32);
        center(qr);
    }

    let col = box_(s.setup);
    size(col, if l.landscape { 162 } else { pct(100) }, SIZE_CONTENT);
    flex_col(col);
    let cross = if l.landscape {
        LV_FLEX_ALIGN_START
    } else {
        LV_FLEX_ALIGN_CENTER
    };
    flex_align(col, LV_FLEX_ALIGN_START, cross, cross);
    pad_row(col, 6);
    let title = label(col, f16(), pal::PEACH(), tr(S::SetupTitle));
    let body = label(col, f12(), pal::TEXT(), tr(S::SetupBody));
    let url = label(
        col,
        f12(),
        pal::PEACH(),
        if l.landscape {
            APP_URL_SHORT
        } else {
            APP_URL_WIDE
        },
    );
    for o in [title, body, url] {
        width(o, pct(100));
        long_mode(o, LV_LABEL_LONG_WRAP);
        text_align(
            o,
            if l.landscape {
                LV_TEXT_ALIGN_LEFT
            } else {
                LV_TEXT_ALIGN_CENTER
            },
        );
    }
    let ok = text_button(col, tr(S::SetupOk), true, ok_cb);
    unsafe { lv_obj_set_style_margin_top(ok, 4, 0) };
    if !l.landscape {
        // Portrait: title, text, code, link, button in one column.
        set_parent(qr_frame, col);
        unsafe { lv_obj_move_to_index(qr_frame, 2) };
    }
}

unsafe extern "C" fn found_done_cb(_: *mut lv_timer_t) {
    load_anim(crate::home::hm().home, LV_SCR_LOAD_ANIM_FADE_IN, 350);
}

/// The app answered: the buddy cheers, then the dashboard takes over.
pub fn play_found() {
    let l = ly();
    if l.found {
        return;
    }
    l.found = true;
    let s = su();
    if active_screen() != s.search {
        load_anim(s.search, LV_SCR_LOAD_ANIM_FADE_IN, 200);
    }
    let b = SEARCH_BUDDY.get();
    unsafe { lv_anim_delete(b as *mut _ as *mut _, Some(buddy::look_anim_cb)) };
    b.look = 0;
    buddy::set_mood(b, Mood::Excited);
    b.ping = 255;
    set_text(s.title, tr(S::FoundTitle));
    set_text(s.body, tr(S::FoundBody));
    hide(s.help, true);
    buddy::hop(b, 12, 3);
    let t = timer(found_done_cb, 1700);
    unsafe { lv_timer_set_repeat_count(t, 1) };
}

unsafe extern "C" fn first_run_cb(_: *mut lv_timer_t) {
    let l = ly();
    if !l.found && !l.setup_seen && active_screen() == su().search {
        show_setup();
    }
}

/// Brand-new display: if the app does not answer within a few seconds it is probably
/// not installed yet; explain where to get it.
pub fn arm_first_run() {
    let t = timer(first_run_cb, 6000);
    unsafe { lv_timer_set_repeat_count(t, 1) };
}
