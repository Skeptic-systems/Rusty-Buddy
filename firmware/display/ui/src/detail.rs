//! Detail: tap a card to see every limit window of that tool with its reset time.

use alloc::format;

use crate::app::*;
use crate::lv::*;
use crate::pal;
use crate::strings::S;
use crate::widgets::*;

struct Detail {
    scr: Obj,
    index: Option<usize>,
    timeout: *mut lv_timer_t,
}

static D: G<Detail> = G::new(Detail {
    scr: core::ptr::null_mut(),
    index: None,
    timeout: core::ptr::null_mut(),
});

pub fn is_open() -> bool {
    !D.get().scr.is_null()
}

pub fn index() -> Option<usize> {
    D.get().index
}

unsafe extern "C" fn back_clicked_cb(_: *mut lv_event_t) {
    close();
}

unsafe extern "C" fn timeout_cb(_: *mut lv_timer_t) {
    close();
}

fn build(index: usize) {
    let p = st().providers[index].clone();
    let accent = if p.color != 0 { p.color } else { pal::MUTED() };

    let scr = plain_screen();
    flex_col(scr);
    // Tapping anywhere outside the list also goes back.
    add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
    on(scr, back_clicked_cb, LV_EVENT_CLICKED, NULL);

    let header = page_header(scr, 44, back_clicked_cb);
    mark(header, 20, &p.id, accent, p.ok);
    let name = label(header, f20(), pal::TEXT(), &p.name);
    grow(name, 1);
    label(header, f12(), pal::MUTED(), &p.plan);

    let list = box_(scr);
    // Clickable so it can be dragged; taps on it do not leave the page.
    add_flag(list, LV_OBJ_FLAG_SCROLLABLE);
    add_flag(list, LV_OBJ_FLAG_CLICKABLE);
    unsafe {
        lv_obj_set_scrollbar_mode(list, LV_SCROLLBAR_MODE_ACTIVE);
        lv_obj_set_style_pad_bottom(list, 10, 0);
    }
    width(list, pct(100));
    grow(list, 1);
    pad_hor(list, 12);
    pad_row(list, 10);
    flex_col(list);

    for w in &p.windows {
        let row = box_(list);
        size(row, pct(100), SIZE_CONTENT);
        flex_flow(row, LV_FLEX_FLOW_ROW_WRAP);
        flex_align(
            row,
            LV_FLEX_ALIGN_SPACE_BETWEEN,
            LV_FLEX_ALIGN_CENTER,
            LV_FLEX_ALIGN_CENTER,
        );
        pad_row(row, 4);
        label(row, f14(), pal::TEXT(), &w.label);
        let value = if w.used >= 0 {
            format!("{}%", shown_value(w.used))
        } else {
            "--".into()
        };
        let color = if w.used >= LEVEL_WARN {
            level_color(w.used)
        } else if w.used >= 0 {
            pal::TEXT()
        } else {
            pal::MUTED()
        };
        label(row, f14(), color, &value);
        let bar = make_bar(row, 8);
        unsafe {
            lv_bar_set_value(bar, shown_value(w.used).max(0), LV_ANIM_OFF);
            lv_obj_set_style_bg_color(bar, c(level_color(w.used)), LV_PART_INDICATOR as u32);
        }
        let reset = fmt_reset(w.reset);
        if !reset.is_empty() {
            let left = w.reset - now_unix();
            let line = if left > 86400 {
                reset
            } else {
                format!("{}  ({})", reset, fmt_clock(w.reset))
            };
            label(row, f12(), pal::MUTED(), &line);
        }
    }
    if p.windows.is_empty() {
        label(list, f14(), pal::MUTED(), tr(S::NoLimits));
    }
    if !p.ok && !p.error.is_empty() {
        let err = label(list, f12(), pal::RED(), &p.error);
        width(err, pct(100));
        long_mode(err, LV_LABEL_LONG_WRAP);
    }
    if !p.account.is_empty() {
        let acc = label(
            list,
            f12(),
            pal::FAINT(),
            &format!("{}: {}", tr(S::Account), p.account),
        );
        width(acc, pct(100));
        long_mode(acc, LV_LABEL_LONG_DOT);
    }
    if p.cost30 >= 0 {
        label(
            list,
            f12(),
            pal::MUTED(),
            &format!("{}: {}", tr(S::Cost30), fmt_money(p.cost30)),
        );
    }
    let ago = fmt_ago(p.updated);
    if !ago.is_empty() {
        label(list, f12(), pal::FAINT(), &ago);
    }

    let d = D.get();
    let old = d.scr;
    d.scr = scr;
    d.index = Some(index);
    if old.is_null() {
        load_anim(scr, LV_SCR_LOAD_ANIM_MOVE_LEFT, 180);
    } else {
        load_anim(scr, LV_SCR_LOAD_ANIM_NONE, 0);
        delete_later(old, 100);
    }
}

pub fn open(index: usize) {
    if index >= st().providers.len() {
        return;
    }
    build(index);
    one_shot(&mut D.get().timeout, timeout_cb, 45000);
}

pub fn close() {
    let d = D.get();
    if d.scr.is_null() {
        return;
    }
    timer_delete(&mut d.timeout);
    let old = d.scr;
    d.scr = core::ptr::null_mut();
    d.index = None;
    load_anim(crate::home::hm().home, LV_SCR_LOAD_ANIM_MOVE_RIGHT, 180);
    // Delete after the animation finished.
    delete_later(old, 250);
}

/// Rebuilds the open page with fresh data (a new state message).
pub fn refresh() {
    if let Some(i) = index() {
        if i < st().providers.len() {
            build(i);
        } else {
            close();
        }
    }
}
