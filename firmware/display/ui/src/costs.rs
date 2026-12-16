//! Costs: the "$" button: estimated API value per day for the last two weeks.

use alloc::format;

use crate::app::*;
use crate::lv::*;
use crate::pal;
use crate::state::COST_DAYS;
use crate::strings::{S, fill};
use crate::widgets::*;

struct Costs {
    scr: Obj,
    timeout: *mut lv_timer_t,
}

static CS: G<Costs> = G::new(Costs {
    scr: core::ptr::null_mut(),
    timeout: core::ptr::null_mut(),
});

pub fn is_open() -> bool {
    !CS.get().scr.is_null()
}

pub fn close() {
    let s = CS.get();
    if s.scr.is_null() {
        return;
    }
    timer_delete(&mut s.timeout);
    let old = s.scr;
    s.scr = core::ptr::null_mut();
    load_anim(crate::home::hm().home, LV_SCR_LOAD_ANIM_MOVE_BOTTOM, 180);
    delete_later(old, 250);
}

unsafe extern "C" fn close_cb(_: *mut lv_event_t) {
    close();
}

unsafe extern "C" fn timeout_cb(_: *mut lv_timer_t) {
    close();
}

/// Hand-drawn look: one stacked bar per day, each tool's part hatched in its colour with
/// a bright top edge; today stands out, the busiest day and today carry their amount,
/// and a dashed line marks the daily average.
unsafe extern "C" fn chart_draw_cb(e: *mut lv_event_t) {
    let cd = &st().cost;
    let layer = event_layer(e);
    let box_a = coords(event_target(e));

    let mut total = [0i32; COST_DAYS];
    let (mut max_v, mut sum, mut max_d) = (0, 0, COST_DAYS - 1);
    for d in 0..COST_DAYS {
        for s in &cd.series {
            total[d] += s.days[d].max(0);
        }
        sum += total[d];
        if total[d] > max_v {
            max_v = total[d];
            max_d = d;
        }
    }
    let top = box_a.y1 + 16; // room for the amount over the tallest bar
    let base = box_a.y2 - 1;
    let span = (base - top).max(1);
    let slot = aw(&box_a) / COST_DAYS as i32;
    let gap = (slot / 4).max(3);
    let x0 = box_a.x1 + (aw(&box_a) - slot * COST_DAYS as i32) / 2;
    let y_of = |v: i32| base - (v as i64 * span as i64 / max_v.max(1) as i64) as i32;

    // baseline
    unsafe {
        let mut ln = lv_draw_line_dsc_t::default();
        lv_draw_line_dsc_init(&mut ln);
        ln.color = c(pal::CARD_EDGE());
        ln.width = 1;
        ln.p1.x = box_a.x1 as _;
        ln.p1.y = (base + 1) as _;
        ln.p2.x = box_a.x2 as _;
        ln.p2.y = (base + 1) as _;
        lv_draw_line(layer, &ln);
    }

    for d in 0..COST_DAYS {
        let today = d == COST_DAYS - 1;
        let x1 = x0 + d as i32 * slot + gap / 2;
        let x2 = x1 + slot - gap - 1;
        if total[d] <= 0 {
            // empty day: a faint stub keeps the rhythm of the row
            draw_box(
                layer,
                &area(x1, base - 2, x2, base),
                1,
                pal::TRACK(),
                OPA_COVER,
                0,
                0,
            );
            continue;
        }
        let mut acc = 0;
        let mut bar_top = base;
        let mut cap_color = pal::MUTED(); // colour of the tool with the largest share
        let mut cap_v = 0;
        for s in &cd.series {
            let v = s.days[d].max(0);
            if v <= 0 {
                continue;
            }
            let y2 = y_of(acc);
            acc += v;
            let y1 = y_of(acc).min(y2 - 1);
            let a = area(x1, y1, x2, y2);
            unsafe {
                let mut r = lv_draw_rect_dsc_t::default();
                lv_draw_rect_dsc_init(&mut r);
                r.bg_color = c(s.color);
                r.bg_opa = if today { OPA_40 } else { OPA_20 };
                r.border_color = c(s.color);
                r.border_opa = if today { OPA_COVER } else { OPA_60 };
                r.border_width = 1;
                r.radius = 2;
                lv_draw_rect(layer, &r, &a);
            }
            hatch(layer, &a, s.color, if today { OPA_80 } else { OPA_50 });
            bar_top = y1;
            if v > cap_v {
                cap_v = v;
                cap_color = s.color;
            }
        }
        // bright cap, like a pencil stroke along the top
        draw_box(
            layer,
            &area(x1, bar_top, x2, bar_top + 1),
            1,
            lighten(cap_color, OPA_50),
            OPA_COVER,
            0,
            0,
        );

        if d == max_d || today {
            chart_text(
                layer,
                &box_a,
                (x1 + x2) / 2,
                bar_top - 2,
                &fmt_money(total[d]),
                if today { pal::AMBER() } else { pal::TEXT() },
                false,
            );
        }
    }

    // daily average
    if sum > 0 {
        let avg = sum / COST_DAYS as i32;
        let y = y_of(avg);
        unsafe {
            let mut ln = lv_draw_line_dsc_t::default();
            lv_draw_line_dsc_init(&mut ln);
            ln.color = c(pal::MUTED());
            ln.width = 1;
            ln.opa = OPA_70;
            ln.dash_width = 4;
            ln.dash_gap = 3;
            ln.p1.x = box_a.x1 as _;
            ln.p1.y = y as _;
            ln.p2.x = box_a.x2 as _;
            ln.p2.y = y as _;
            lv_draw_line(layer, &ln);
        }
        let line = fill(tr(S::AvgDay), &[&fmt_money(avg)]);
        chart_text(layer, &box_a, box_a.x1, y - 3, &line, pal::MUTED(), true);
    }
}

fn build() {
    let cd = st().cost.clone();
    let scr = plain_screen();
    flex_col(scr);
    add_flag(scr, LV_OBJ_FLAG_CLICKABLE);
    on(scr, close_cb, LV_EVENT_CLICKED, NULL);

    let header = page_header(scr, 40, close_cb);
    let title = label(header, f20(), pal::TEXT(), tr(S::Costs));
    grow(title, 1);
    label(header, f12(), pal::MUTED(), tr(S::ApiValue));

    // headline numbers
    let tiles = box_(scr);
    size(tiles, pct(100), SIZE_CONTENT);
    pad_hor(tiles, 8);
    pad_column(tiles, 6);
    flex_row(tiles);
    for (caption, cents) in [(S::Today, cd.today), (S::D7, cd.week), (S::D30, cd.month)] {
        let tile = box_(tiles);
        grow(tile, 1);
        height(tile, SIZE_CONTENT);
        bg(tile, pal::CARD(), OPA_COVER);
        radius(tile, 10);
        pad(tile, 6);
        flex_col(tile);
        label(tile, f12(), pal::MUTED(), tr(caption));
        label(
            tile,
            if ly().landscape { f16() } else { f14() },
            pal::TEXT(),
            &fmt_money(cents),
        );
    }

    // daily bars, one colour per tool
    let ar = box_(scr);
    width(ar, pct(100));
    grow(ar, 1);
    pad_hor(ar, 10);
    unsafe { lv_obj_set_style_pad_top(ar, 8, 0) };
    flex_col(ar);

    let ch = box_(ar);
    width(ch, pct(100));
    grow(ch, 1);
    on(ch, chart_draw_cb, LV_EVENT_DRAW_MAIN, NULL);

    let xrow = box_(ar);
    size(xrow, pct(100), SIZE_CONTENT);
    flex_row(xrow);
    flex_align(
        xrow,
        LV_FLEX_ALIGN_SPACE_BETWEEN,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    for l in &cd.x_labels {
        label(xrow, f12(), pal::MUTED(), l);
    }

    // legend: identity never by colour alone
    let legend = box_(scr);
    size(legend, pct(100), 26);
    pad_hor(legend, 10);
    pad_column(legend, 6);
    flex_row(legend);
    flex_align(
        legend,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
        LV_FLEX_ALIGN_CENTER,
    );
    let n = cd.series.len();
    for (i, s) in cd.series.iter().enumerate() {
        mark(legend, 12, &s.name, s.color, true);
        let line = format!(
            "{} {}{}",
            s.name,
            fmt_money(s.month),
            if i + 1 < n { "   " } else { "" }
        );
        label(legend, f12(), pal::TEXT(), &line);
    }

    let s = CS.get();
    let old = s.scr;
    s.scr = scr;
    if old.is_null() {
        load_anim(scr, LV_SCR_LOAD_ANIM_MOVE_TOP, 180);
    } else {
        load_anim(scr, LV_SCR_LOAD_ANIM_NONE, 0);
        delete_later(old, 100);
    }
}

pub fn open() {
    if !st().cost.valid {
        return;
    }
    build();
    one_shot(&mut CS.get().timeout, timeout_cb, 45000);
}

/// Rebuilds the open page with fresh data.
pub fn refresh() {
    if is_open() {
        build();
    }
}
