//! Home: header (buddy + mood + clock), one card per tool, footer (link, today's costs).
//! Apps open with a swipe up from the bottom edge; the data refreshes on its own.

use alloc::format;
use alloc::vec::Vec;

use crate::app::*;
use crate::buddy::{self, BUDDY, Mood};
use crate::lv::*;
use crate::pal;
use crate::state::Provider;
use crate::strings::S;
use crate::widgets::*;

#[derive(Clone, Copy)]
pub struct Card {
    pub card: Obj,
    pub name_dot: Obj,
    pub name: Obj,
    pub plan: Obj,
    pub arc: Obj,
    pub pct: Obj,
    pub arc_caption: Obj,
    pub sec_label: Obj,
    pub sec_pct: Obj,
    pub sec_bar: Obj,
    pub reset: Obj,
    pub error: Obj,
}

pub struct Home {
    pub home: Obj,
    pub body: Obj,
    pub waiting: Obj,
    pub wait_title: Obj,
    pub wait_body: Obj,
    pub mood_label: Obj,
    pub clock: Obj,
    pub link_dot: Obj,
    pub link_label: Obj,
    pub updated: Obj,
    pub cost_btn: Obj,
    pub cost_amount: Obj,
    pub cards: Vec<Card>,
    pub built_layout: u32,
}

pub static HOME: G<Home> = G::new(Home {
    home: core::ptr::null_mut(),
    body: core::ptr::null_mut(),
    waiting: core::ptr::null_mut(),
    wait_title: core::ptr::null_mut(),
    wait_body: core::ptr::null_mut(),
    mood_label: core::ptr::null_mut(),
    clock: core::ptr::null_mut(),
    link_dot: core::ptr::null_mut(),
    link_label: core::ptr::null_mut(),
    updated: core::ptr::null_mut(),
    cost_btn: core::ptr::null_mut(),
    cost_amount: core::ptr::null_mut(),
    cards: Vec::new(),
    built_layout: u32::MAX,
});

pub fn hm() -> &'static mut Home {
    HOME.get()
}

unsafe extern "C" fn card_clicked_cb(e: *mut lv_event_t) {
    crate::detail::open(event_user(e) as usize);
}

fn build_card(parent: Obj, index: usize, count: usize) -> Card {
    let l = ly();
    let card = obj_create(parent);
    unsafe {
        lv_obj_remove_style_all(card);
        lv_obj_add_flag(card, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_remove_flag(card, LV_OBJ_FLAG_SCROLLABLE);
        lv_obj_set_style_bg_opa(card, OPA_COVER, 0);
        lv_obj_set_style_bg_color(card, c(pal::CARD), 0);
        lv_obj_set_style_bg_color(card, c(0x30271F), LV_STATE_PRESSED as u32);
    }
    border(card, 1, pal::CARD_EDGE);
    radius(card, 14);
    pad(card, 8);
    on(card, card_clicked_cb, LV_EVENT_CLICKED, index as *mut _);

    let arc_size;
    let mut text_col = card;
    if l.landscape {
        let visible = count.min(2) as i32;
        let w = (l.w - 8 * (visible + 1)) / visible.max(1);
        size(card, w, pct(100));
        flex_col(card);
        flex_align(
            card,
            LV_FLEX_ALIGN_SPACE_BETWEEN,
            LV_FLEX_ALIGN_CENTER,
            LV_FLEX_ALIGN_CENTER,
        );
        arc_size = 76;
    } else {
        let visible = if count < 2 { 1 } else { 2 };
        let h = (l.h - HEADER_H - FOOTER_H - BOTTOM_INSET - 8 * (visible + 1)) / visible;
        size(card, pct(100), h);
        flex_row(card);
        flex_align(
            card,
            LV_FLEX_ALIGN_START,
            LV_FLEX_ALIGN_CENTER,
            LV_FLEX_ALIGN_CENTER,
        );
        pad_column(card, 10);
        arc_size = 84;
    }

    // name row
    let top = box_(card);
    size(top, pct(100), SIZE_CONTENT);
    flex_row(top);
    flex_align(
        top,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_column(top, 6);
    let name_dot = make_mark(top, 18);
    let name = label(top, f16(), pal::TEXT, "");
    // Fixed base width + grow: takes the remaining space and never wraps.
    size(name, 10, 20);
    grow(name, 1);
    long_mode(name, LV_LABEL_LONG_DOT);
    let plan = label(top, f12(), pal::MUTED, "");

    // gauge
    let gauge = box_(card);
    size(gauge, arc_size, arc_size);
    let arc = make_gauge(gauge, arc_size);
    center(arc);
    let pct_l = label(gauge, f20(), pal::TEXT, "--");
    align(pct_l, LV_ALIGN_CENTER, 0, -4);
    let arc_caption = label(gauge, f12(), pal::MUTED, "");
    align(arc_caption, LV_ALIGN_CENTER, 0, 16);

    if !l.landscape {
        // Portrait: gauge on the left, name and details stacked on the right.
        text_col = box_(card);
        grow(text_col, 1);
        height(text_col, pct(100));
        flex_col(text_col);
        flex_align(
            text_col,
            LV_FLEX_ALIGN_SPACE_EVENLY,
            LV_FLEX_ALIGN_START,
            LV_FLEX_ALIGN_START,
        );
        set_parent(top, text_col);
        // Narrow column: the plan gets its own line under the name.
        set_parent(plan, text_col);
        unsafe { lv_obj_move_to_index(gauge, 0) };
    }

    let sec = box_(text_col);
    size(sec, pct(100), SIZE_CONTENT);
    flex_row(sec);
    flex_align(
        sec,
        LV_FLEX_ALIGN_SPACE_BETWEEN,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    let sec_label = label(sec, f12(), pal::MUTED, "");
    let sec_pct = label(sec, f12(), pal::TEXT, "");
    let sec_bar = make_bar(text_col, 6);

    let reset = label(text_col, f12(), pal::MUTED, "");
    let error = label(text_col, f12(), pal::RED, "");
    width(error, pct(100));
    long_mode(error, LV_LABEL_LONG_DOT);
    hide(error, true);
    Card {
        card,
        name_dot,
        name,
        plan,
        arc,
        pct: pct_l,
        arc_caption,
        sec_label,
        sec_pct,
        sec_bar,
        reset,
        error,
    }
}

pub fn update_card(c: &Card, p: &Provider) {
    let accent = if p.color != 0 { p.color } else { pal::MUTED };
    mark_set(c.name_dot, &p.id, accent, p.ok);
    set_text(c.name, &p.name);
    set_text(c.plan, &p.plan);

    let prim = p.windows.first();
    let sec = p.windows.get(1);

    match prim {
        Some(w) if w.used >= 0 => {
            gauge_set(c.arc, w.used);
            set_text(c.pct, &format!("{}%", shown_value(w.used)));
            set_text(c.arc_caption, &w.label);
        }
        _ => {
            gauge_set(c.arc, -1);
            set_text(c.pct, "--");
            set_text(c.arc_caption, prim.map_or("", |w| w.label.as_str()));
        }
    }

    match sec {
        Some(w) if w.used >= 0 => {
            set_text(c.sec_label, &w.label);
            set_text(c.sec_pct, &format!("{}%", shown_value(w.used)));
            unsafe {
                lv_bar_set_value(c.sec_bar, shown_value(w.used), LV_ANIM_ON);
                lv_obj_set_style_bg_color(
                    c.sec_bar,
                    self::c(level_color(w.used)),
                    LV_PART_INDICATOR as u32,
                );
            }
            hide(parent(c.sec_label), false);
            hide(c.sec_bar, false);
        }
        _ => {
            hide(parent(c.sec_label), true);
            hide(c.sec_bar, true);
        }
    }

    if !p.ok && !p.error.is_empty() {
        set_text(c.error, &p.error);
        hide(c.error, false);
        hide(c.reset, true);
    } else {
        hide(c.error, true);
        hide(c.reset, false);
    }
}

pub fn tick_card(c: &Card, p: &Provider) {
    match p.windows.first() {
        Some(w) => set_text(c.reset, &fmt_reset(w.reset)),
        None => set_text(c.reset, tr(S::NoLimits)),
    }
}

pub fn rebuild_cards() {
    let h = hm();
    clean(h.body);
    let n = st().providers.len();
    h.cards = (0..n).map(|i| build_card(h.body, i, n)).collect();
    h.built_layout = st().layout_rev;
}

/// Highest use of the 5-hour and weekly windows across all tools, 0..100.
pub fn worst_used() -> i32 {
    st().providers
        .iter()
        .flat_map(|p| p.windows.iter().take(2))
        .map(|w| w.used)
        .fold(0, i32::max)
}

pub fn current_mood() -> Mood {
    if ly().link != LinkState::Connected || !st().have_data {
        return Mood::Sleepy;
    }
    let worst = worst_used();
    if worst >= 85 {
        Mood::Worried
    } else if worst >= 60 {
        Mood::Neutral
    } else {
        Mood::Happy
    }
}

fn mood_text(m: Mood) -> &'static str {
    let link = ly().link;
    if link != LinkState::Connected {
        return tr(if link == LinkState::Waiting {
            S::MoodWait
        } else {
            S::MoodSleep
        });
    }
    let worst = st()
        .providers
        .iter()
        .filter_map(|p| p.windows.first())
        .map(|w| w.used)
        .fold(0, i32::max);
    match m {
        Mood::Happy => tr(S::MoodChill),
        Mood::Neutral => tr(S::MoodGood),
        Mood::Worried => tr(if worst >= 100 {
            S::MoodMaxed
        } else {
            S::MoodSlow
        }),
        _ => tr(S::MoodSleep),
    }
}

pub fn refresh_mood() {
    let m = current_mood();
    let b = BUDDY.get();
    if m != b.mood {
        buddy::set_mood(b, m);
    }
    set_text(hm().mood_label, mood_text(m));
}

/// Four little rounded squares drawn with a pen: the button that opens the app
/// overview. `lit` (user data) is the square of the open app.
unsafe extern "C" fn apps_glyph_draw_cb(e: *mut lv_event_t) {
    let a = coords(event_target(e));
    let layer = event_layer(e);
    let ctr = area_center(&a);
    let lit_i = event_user(e) as i32;
    for i in 0..4 {
        let x = ctr.x + if i % 2 != 0 { 1 } else { -8 };
        let y = ctr.y + if i / 2 != 0 { 1 } else { -8 };
        let lit = i == lit_i;
        draw_box(
            layer,
            &area(x, y, x + 6, y + 6),
            2,
            pal::PEACH,
            if lit { OPA_COVER } else { OPA_TRANSP },
            if lit { 0 } else { 2 },
            pal::PEACH,
        );
    }
}

unsafe extern "C" fn open_launcher_cb(_: *mut lv_event_t) {
    crate::launcher::open();
}

/// The footer button that opens the app overview (the swipe up from the edge still works).
pub fn apps_button(footer: Obj) -> Obj {
    let b = icon_button(footer, 38, 28, f14(), pal::PEACH, "", open_launcher_cb);
    on(
        b,
        apps_glyph_draw_cb,
        LV_EVENT_DRAW_MAIN_END,
        core::ptr::null_mut(),
    );
    b
}

unsafe extern "C" fn buddy_clicked_cb(_: *mut lv_event_t) {
    buddy::poke(BUDDY.get());
}

unsafe extern "C" fn costs_clicked_cb(_: *mut lv_event_t) {
    crate::costs::open();
}

pub fn build() {
    let l = ly();
    let h = hm();
    h.home = screen();
    unsafe {
        lv_obj_remove_style_all(h.home);
        lv_obj_remove_flag(h.home, LV_OBJ_FLAG_SCROLLABLE);
        lv_obj_set_style_pad_bottom(h.home, BOTTOM_INSET, 0);
    }
    bg(h.home, pal::BG, OPA_COVER);
    flex_col(h.home);

    // header
    let header = box_(h.home);
    size(header, pct(100), 44);
    pad_hor(header, 10);
    flex_row(header);
    flex_align(
        header,
        LV_FLEX_ALIGN_START,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_column(header, 8);
    let b = BUDDY.get();
    buddy::create(b, header, 32);
    add_flag(b.face, LV_OBJ_FLAG_CLICKABLE);
    ext_click(b.face, 6);
    on(b.face, buddy_clicked_cb, LV_EVENT_CLICKED, NULL);
    let titles = box_(header);
    grow(titles, 1);
    height(titles, SIZE_CONTENT);
    flex_col(titles);
    label(titles, f14(), pal::TEXT, tr(S::Title));
    h.mood_label = label(titles, f12(), pal::MUTED, "");
    h.clock = label(header, f20(), pal::TEXT, "--:--");

    // body
    h.body = box_(h.home);
    width(h.body, pct(100));
    grow(h.body, 1);
    pad(h.body, 8);
    pad_gap(h.body, 8);
    // Clickable so drags in the gaps between cards scroll too.
    add_flag(h.body, LV_OBJ_FLAG_SCROLLABLE);
    add_flag(h.body, LV_OBJ_FLAG_CLICKABLE);
    unsafe {
        lv_obj_set_scrollbar_mode(h.body, LV_SCROLLBAR_MODE_OFF);
        if l.landscape {
            flex_row(h.body);
            lv_obj_set_scroll_dir(h.body, LV_DIR_HOR);
            lv_obj_set_scroll_snap_x(h.body, LV_SCROLL_SNAP_START);
        } else {
            flex_col(h.body);
            lv_obj_set_scroll_dir(h.body, LV_DIR_VER);
            lv_obj_set_scroll_snap_y(h.body, LV_SCROLL_SNAP_START);
        }
    }

    // waiting panel (overlays the body until the first state arrives)
    h.waiting = box_(h.home);
    add_flag(h.waiting, LV_OBJ_FLAG_FLOATING);
    size(h.waiting, pct(100), l.h - HEADER_H - FOOTER_H - BOTTOM_INSET);
    pos(h.waiting, 0, 44);
    flex_col(h.waiting);
    flex_align(
        h.waiting,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_row(h.waiting, 6);
    h.wait_title = label(h.waiting, f28(), pal::PEACH, tr(S::WaitTitle));
    h.wait_body = label(h.waiting, f14(), pal::MUTED, tr(S::WaitBody));
    text_align(h.wait_body, LV_TEXT_ALIGN_CENTER);

    // footer
    let footer = box_(h.home);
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
    h.link_dot = dot(footer, 7, pal::FAINT);
    h.link_label = label(footer, f12(), pal::MUTED, tr(S::LinkWait));
    h.updated = label(footer, f12(), pal::FAINT, "");
    grow(h.updated, 1);
    text_align(h.updated, LV_TEXT_ALIGN_RIGHT);
    long_mode(h.updated, LV_LABEL_LONG_DOT);
    // keep the footer text clear of the cost chip floating over its right end
    unsafe { lv_obj_set_style_pad_right(footer, 10 + COST_CHIP_W + 6, 0) };
    // portrait: no room next to the chip; the cards show the age of their data
    if !l.landscape {
        hide(h.updated, true);
    }

    build_cost_chip(h);
}

const COST_CHIP_W: i32 = 108;
const COST_CHIP_H: i32 = 30;
/// Invisible touch margin around the chip. It reaches up past the footer into the
/// cards' bottom edge, so a finger stopped by the case bezel still hits it.
const COST_CHIP_TOUCH: i32 = 18;

/// Today's costs at the right of the footer; a tap opens the cost page. It hangs on
/// the screen, not the footer: LVGL only looks for touch targets inside a parent's
/// box, so in the 32 px footer the extra touch margin would be cut off.
fn build_cost_chip(h: &mut Home) {
    let chip = icon_button(h.home, COST_CHIP_W, COST_CHIP_H, f14(), pal::PEACH, "", costs_clicked_cb);
    add_flag(chip, LV_OBJ_FLAG_FLOATING);
    unsafe {
        lv_obj_clean(chip); // drop icon_button's empty label
        lv_obj_align(
            chip,
            LV_ALIGN_BOTTOM_RIGHT,
            -10,
            -(FOOTER_H - COST_CHIP_H) / 2,
        );
    }
    ext_click(chip, COST_CHIP_TOUCH);
    flex_row(chip);
    flex_align(
        chip,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    pad_column(chip, 5);
    h.cost_amount = label(chip, f14(), pal::PEACH, "");
    label(chip, f12(), pal::MUTED, &tr(S::Today).to_lowercase());
    hide(chip, true);
    h.cost_btn = chip;
}
