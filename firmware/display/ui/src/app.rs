//! What the UI needs from its host (the firmware or the simulator), the shared state
//! and the fonts.

use crate::lv::*;
use crate::state::{AppState, FuelSort, Lang};
use crate::strings::{self, S};

/// Callbacks into the host. Set once by `ui::init`.
#[derive(Clone, Copy)]
pub struct Hooks {
    /// Milliseconds since boot.
    pub millis: fn() -> u32,
    /// The user picked which fuel the price list is sorted by (persist it).
    pub fuel_sort: fn(FuelSort),
    /// The user opened a station; ask the app for its map, w x h pixels.
    pub map_request: fn(&str, i32, i32),
    /// The big button of the Time app: start the timer for a customer, or stop it.
    pub time_action: fn(bool, &str),
}

fn nop_sort(_: FuelSort) {}
fn nop_map(_: &str, _: i32, _: i32) {}
fn nop_time(_: bool, _: &str) {}
fn zero() -> u32 {
    0
}

pub static HOOKS: G<Hooks> = G::new(Hooks {
    millis: zero,
    fuel_sort: nop_sort,
    map_request: nop_map,
    time_action: nop_time,
});

pub fn hooks() -> Hooks {
    *HOOKS.get()
}

static STATE: G<Option<AppState>> = G::new(None);

/// The state the app pushed (see `proto.rs`).
pub fn st() -> &'static mut AppState {
    STATE.get().get_or_insert_with(AppState::default)
}

pub fn millis() -> u32 {
    (hooks().millis)()
}

pub fn now_unix() -> i64 {
    st().epoch_base + (millis() / 1000) as i64
}

pub fn tr(s: S) -> &'static str {
    strings::tr(st().lang, s)
}

pub fn de() -> bool {
    st().lang == Lang::De
}

// ------------------------------------------------------------------- fonts --

struct Fonts {
    f12: Font,
    f14: Font,
    f16: Font,
    f20: Font,
    f28: Font,
}

static FONTS: G<Fonts> = G::new(Fonts {
    f12: core::ptr::null(),
    f14: core::ptr::null(),
    f16: core::ptr::null(),
    f20: core::ptr::null(),
    f28: core::ptr::null(),
});

static F12: &[u8] = include_bytes!("../../fonts/rb_font_12.bin");
static F14: &[u8] = include_bytes!("../../fonts/rb_font_14.bin");
static F16: &[u8] = include_bytes!("../../fonts/rb_font_16.bin");
static F20: &[u8] = include_bytes!("../../fonts/rb_font_20.bin");
static F28: &[u8] = include_bytes!("../../fonts/rb_font_28.bin");

fn load(bytes: &'static [u8]) -> Font {
    // LVGL only reads the buffer.
    unsafe { lv_binfont_create_from_buffer(bytes.as_ptr() as *mut _, bytes.len() as u32) }
}

/// Montserrat Medium with Latin-1 and LVGL's symbols, as the C firmware had.
pub fn load_fonts() {
    let f = FONTS.get();
    if f.f12.is_null() {
        *f = Fonts {
            f12: load(F12),
            f14: load(F14),
            f16: load(F16),
            f20: load(F20),
            f28: load(F28),
        };
    }
}

pub fn f12() -> Font {
    FONTS.get().f12
}
pub fn f14() -> Font {
    FONTS.get().f14
}
pub fn f16() -> Font {
    FONTS.get().f16
}
pub fn f20() -> Font {
    FONTS.get().f20
}
pub fn f28() -> Font {
    FONTS.get().f28
}
pub fn f40() -> Font {
    unsafe { &lv_font_montserrat_40 }
}

// ------------------------------------------------------------------ layout --

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    /// Never heard from the app since boot.
    Waiting,
    /// The app is talking to us.
    Connected,
    /// The app stopped talking (PC asleep, app closed).
    Lost,
    /// The app told us the PC is going to sleep / shutting down.
    PcSleeping,
}

pub const HEADER_H: i32 = 44;
pub const FOOTER_H: i32 = 32;
/// Empty strip under the home footer: the case bezel covers the panel's bottom edge.
pub const BOTTOM_INSET: i32 = 6;
/// A swipe up that starts this close to the bottom opens Apps.
pub const SWIPE_ZONE: i32 = 40;
pub const SWIPE_DIST: i32 = 45;

pub struct Layout {
    pub landscape: bool,
    pub w: i32,
    pub h: i32,
    pub link: LinkState,
    /// This display has talked to the app before (skips the setup screen).
    pub paired: bool,
    /// The user pressed OK on the setup screen.
    pub setup_seen: bool,
    /// "Found you!" played; home is (about to be) shown.
    pub found: bool,
}

pub static LAYOUT: G<Layout> = G::new(Layout {
    landscape: true,
    w: 320,
    h: 240,
    link: LinkState::Waiting,
    paired: false,
    setup_seen: false,
    found: false,
});

pub fn ly() -> &'static mut Layout {
    LAYOUT.get()
}

/// The app the launcher returns to (home, fuel or time screen).
pub static CURRENT_APP: G<Obj> = G::new(core::ptr::null_mut());
