//! What the firmware calls: init, new data, the clock tick, the link state, touch.

use crate::app::*;
use crate::buddy::{self, BUDDY, Mood, SEARCH_BUDDY};
use crate::lv::*;
use crate::pal;
use crate::strings::S;
use crate::widgets::*;
use crate::{costs, detail, fuel, home, launcher, setup, time};

pub use crate::launcher::on_touch;
pub use crate::map::{MapAnswer, on_map};

static RNG: G<u32> = G::new(0x2545_F491);

fn random() -> u32 {
    let r = RNG.get();
    *r ^= *r << 13;
    *r ^= *r >> 17;
    *r ^= *r << 5;
    *r
}

unsafe extern "C" fn blink_cb(t: *mut lv_timer_t) {
    let b = BUDDY.get();
    if b.mood != Mood::Sleepy {
        buddy::eyes(b, true);
    }
    let s = SEARCH_BUDDY.get();
    if !s.face.is_null() {
        buddy::eyes(s, true);
    }
    timer(buddy::blink_end_cb, 140);
    unsafe { lv_timer_set_period(t, 2500 + random() % 4000) };
}

/// One timer, re-armed with a random period each time it fires.
fn schedule_blink() {
    timer(blink_cb, 3000);
}

/// `paired`: this display has talked to the app before (skips the setup screen).
pub fn init(landscape: bool, paired: bool) {
    load_fonts();
    let l = ly();
    l.landscape = landscape;
    l.paired = paired;
    unsafe {
        let d = lv_display_get_default();
        l.w = lv_display_get_horizontal_resolution(d);
        l.h = lv_display_get_vertical_resolution(d);
    }
    *RNG.get() ^= tick().wrapping_mul(2654435761) | 1;
    home::build();
    fuel::build();
    time::build();
    *CURRENT_APP.get() = home::hm().home;
    launcher::build();
    setup::build_search();
    setup::build_setup();
    load_screen(setup::search_screen());
    schedule_blink();
    if !paired {
        setup::arm_first_run();
    }
    set_link(LinkState::Waiting);
    on_fuel();
    on_time();
    on_tick();
}

pub fn on_fuel() {
    fuel::on_fuel();
}

pub fn on_time() {
    time::on_time();
}

static LAST_WORST: G<i32> = G::new(-1);

/// Call after the state changed (new state message).
pub fn on_state() {
    let h = home::hm();
    let s = st();
    if let Some(f) = h.focus {
        if h.built_layout != s.layout_rev {
            detail::close();
            h.built_layout = s.layout_rev;
        }
        if home::update_focus(&f) {
            hide(h.waiting, true);
        } else if s.have_data {
            let (title, body) = home::focus_missing_text();
            set_text(h.wait_title, &title);
            set_text(h.wait_body, &body);
            hide(h.waiting, false);
        }
    } else {
        if s.have_data && !s.providers.is_empty() {
            hide(h.waiting, true);
        } else if s.have_data {
            set_text(h.wait_title, tr(S::NoneTitle));
            set_text(h.wait_body, tr(S::NoneBody));
            hide(h.waiting, false);
        }
        if h.built_layout != s.layout_rev {
            detail::close();
            home::rebuild_cards();
        }
        for (c, p) in h.cards.iter().zip(s.providers.iter()) {
            home::update_card(c, p);
        }
    }
    detail::refresh();
    if s.cost.valid {
        set_text(h.cost_amount, &fmt_money(s.cost.today));
        hide(h.cost_btn, false);
        costs::refresh();
    } else {
        hide(h.cost_btn, true);
        costs::close();
    }
    home::refresh_mood();
    let b = BUDDY.get();
    b.ping = 255; // the antenna light flashes when fresh data arrives
    // A limit was reset (use dropped a lot): the buddy cheers.
    let last = LAST_WORST.get();
    let worst = if s.have_data { home::worst_used() } else { -1 };
    if *last >= 60 && worst >= 0 && worst <= *last - 40 {
        buddy::poke(b);
        buddy::hop(b, 5, 2);
    }
    *last = worst;
    on_tick();
}

/// Call about once per second: clock, countdowns, "updated x min ago".
pub fn on_tick() {
    let h = home::hm();
    let s = st();
    if s.clock_valid {
        set_text(h.clock, &fmt_clock(now_unix()));
    }
    for (c, p) in h.cards.iter().zip(s.providers.iter()) {
        home::tick_card(c, p);
    }
    if let Some(f) = &h.focus {
        home::tick_focus(f);
    }
    let newest = s.providers.iter().map(|p| p.updated).max().unwrap_or(0);
    set_text(h.updated, &fmt_age_short(newest));
    let lc = launcher::clock();
    if !lc.is_null() {
        unsafe { lv_label_set_text(lc, lv_label_get_text(h.clock)) };
    }
    fuel::tick();
    time::tick_screen();
}

pub fn set_link(link: LinkState) {
    let l = ly();
    // Back from sleep or a lost link: wake up with a little hop.
    if link == LinkState::Connected
        && l.found
        && matches!(l.link, LinkState::Lost | LinkState::PcSleeping)
    {
        buddy::poke(BUDDY.get());
    }
    l.link = link;
    let (color, text) = match link {
        LinkState::Waiting => (pal::FAINT(), S::LinkWait),
        LinkState::Connected => (pal::GREEN(), S::LinkOk),
        LinkState::Lost => (pal::AMBER(), S::LinkLost),
        LinkState::PcSleeping => (pal::FAINT(), S::LinkSleep),
    };
    let h = home::hm();
    for d in [h.link_dot, fuel::fu().link_dot, time::tm().link_dot] {
        if !d.is_null() {
            unsafe { lv_obj_set_style_bg_color(d, c(color), 0) };
        }
    }
    set_text(h.link_label, tr(text));
    home::refresh_mood();
    if link == LinkState::Connected {
        setup::play_found();
    }
}
