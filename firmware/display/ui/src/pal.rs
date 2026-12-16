//! Themes: the colours of every screen, the home layout and the mascot. The app picks
//! one (`cfg` message, persisted by the firmware); it is set once before the UI is built,
//! so the colour getters below are plain reads. A theme change restarts the display.
//!
//! Getter names stay in capitals so they read like the constants they replaced.
#![allow(non_snake_case)]

use crate::lv::G;

/// How the home screen shows the usage.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// One card per tool with a round gauge and a bar.
    Cards,
    /// One card per tool, each limit drawn as a battery.
    Batteries,
    /// One tool in big numbers, the mascot in the middle (`Theme::focus`).
    Focus,
}

/// Who lives on the screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mascot {
    /// The helper robot with the antenna.
    Robot,
    /// A blocky pixel critter (Claude theme).
    Critter,
    /// A little terminal window with a face (Codex theme).
    Term,
    /// A battery that empties with your limits.
    Battery,
    /// A panda.
    Panda,
}

pub struct Theme {
    /// Name on the wire and in the app's config.
    pub id: &'static str,
    pub bg: u32,
    pub card: u32,
    pub card_edge: u32,
    pub card_press: u32,
    pub track: u32,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub amber: u32,
    pub red: u32,
    pub green: u32,
    /// The accent: titles, chips, highlights.
    pub accent: u32,
    /// Dark ink for outlines and faces.
    pub ink: u32,
    /// The robot's skin (Robot mascot only).
    pub skin: u32,
    /// Filled button and its pressed state.
    pub btn: u32,
    pub btn_press: u32,
    /// App icon tiles in the launcher: gradient top, bottom, edge, drop shadow.
    pub icon_top: u32,
    pub icon_bot: u32,
    pub icon_edge: u32,
    pub icon_shadow: u32,
    /// Map: paper, minor roads, tertiary, main, motorway, rail, water, park.
    pub map: [u32; 8],
    pub light: bool,
    /// Ruled paper behind every screen: line colour, margin colour (0 = none).
    pub ruled: (u32, u32),
    pub layout: Layout,
    pub mascot: Mascot,
    /// Focus layout: the tool shown (provider id prefix).
    pub focus: &'static str,
}

const DARK_MAP: [u32; 8] = [
    0x231D18, 0x463B32, 0x7A6C60, 0xCDB596, 0xE8956A, 0x8A7C70, 0x76A9D6, 0x6FA67C,
];

pub const RUSTY: Theme = Theme {
    id: "rusty",
    bg: 0x1B1714,
    card: 0x28211B,
    card_edge: 0x3B3028,
    card_press: 0x30271F,
    track: 0x3A3029,
    text: 0xF4EADF,
    muted: 0xAA9B8C,
    faint: 0x6B5E53,
    amber: 0xE8B04B,
    red: 0xE36D5C,
    green: 0x8CC49A,
    accent: 0xF2B98E,
    ink: 0x3A2A20,
    skin: 0xF2B98E,
    btn: 0x8A5A40,
    btn_press: 0xA06A4C,
    icon_top: 0x4A3426,
    icon_bot: 0x2A1F18,
    icon_edge: 0x5A4232,
    icon_shadow: 0x2E2219,
    map: DARK_MAP,
    light: false,
    ruled: (0, 0),
    layout: Layout::Cards,
    mascot: Mascot::Robot,
    focus: "",
};

/// Black and Claude orange, big numbers and a pixel critter.
pub const CLAUDE: Theme = Theme {
    id: "claude",
    bg: 0x0A0908,
    card: 0x16120F,
    card_edge: 0x2C211B,
    card_press: 0x221A15,
    track: 0x261D18,
    text: 0xF1E6DA,
    muted: 0xB98A70,
    faint: 0x6B4F40,
    amber: 0xEDB24A,
    red: 0xF05A47,
    green: 0x9CC48A,
    accent: 0xD97757,
    ink: 0x1A0E08,
    skin: 0xD97757,
    btn: 0xA84F33,
    btn_press: 0xC2603F,
    icon_top: 0x3A2218,
    icon_bot: 0x1A100B,
    icon_edge: 0x5A3424,
    icon_shadow: 0x050403,
    map: [
        0x15100D, 0x3A2A22, 0x6E5244, 0xD2A688, 0xD97757, 0x7A5E50, 0x6F95B8, 0x6C9468,
    ],
    light: false,
    ruled: (0, 0),
    layout: Layout::Focus,
    mascot: Mascot::Critter,
    focus: "claude",
};

/// Green phosphor on black: a terminal for Codex.
pub const CODEX: Theme = Theme {
    id: "codex",
    bg: 0x040806,
    card: 0x0B130F,
    card_edge: 0x1A2D23,
    card_press: 0x12201A,
    track: 0x13211A,
    text: 0xD9F7E6,
    muted: 0x7DB898,
    faint: 0x3B5C4B,
    amber: 0xE6C350,
    red: 0xFF6B6B,
    green: 0x4BE39B,
    accent: 0x4BE39B,
    ink: 0x02110A,
    skin: 0x4BE39B,
    btn: 0x1F7A50,
    btn_press: 0x289262,
    icon_top: 0x173326,
    icon_bot: 0x08140E,
    icon_edge: 0x245A40,
    icon_shadow: 0x020403,
    map: [
        0x07100B, 0x1D3A2B, 0x3E6E55, 0x9FE3BE, 0x4BE39B, 0x4E7363, 0x5AA7C8, 0x3F8A5E,
    ],
    light: false,
    ruled: (0, 0),
    layout: Layout::Focus,
    mascot: Mascot::Term,
    focus: "codex",
};

/// Graphite and electric teal; every limit is a battery.
pub const VOLT: Theme = Theme {
    id: "volt",
    bg: 0x0C1016,
    card: 0x151B24,
    card_edge: 0x253041,
    card_press: 0x1C2430,
    track: 0x1E2733,
    text: 0xE8EEF5,
    muted: 0x8D9AAD,
    faint: 0x4A5568,
    amber: 0xF6C343,
    red: 0xFF5D6C,
    green: 0x5BE38B,
    accent: 0x4FE3D0,
    ink: 0x071016,
    skin: 0x4FE3D0,
    btn: 0x197F74,
    btn_press: 0x22978A,
    icon_top: 0x233246,
    icon_bot: 0x101722,
    icon_edge: 0x34475F,
    icon_shadow: 0x06080C,
    map: [
        0x111821, 0x2A3646, 0x52637A, 0xB7C6D9, 0x4FE3D0, 0x5E6B7D, 0x5A9BE0, 0x4FA36E,
    ],
    light: false,
    ruled: (0, 0),
    layout: Layout::Batteries,
    mascot: Mascot::Battery,
    focus: "",
};

/// Deep violet, hot pink and a cyan robot: an eighties night drive.
pub const SYNTH: Theme = Theme {
    id: "synth",
    bg: 0x130A21,
    card: 0x1E1133,
    card_edge: 0x3B2263,
    card_press: 0x28173F,
    track: 0x2B1847,
    text: 0xF8ECFF,
    muted: 0xB89DD6,
    faint: 0x6A5488,
    amber: 0xFFC85A,
    red: 0xFF4F7A,
    green: 0x4FF0DC,
    accent: 0xFF5FD2,
    ink: 0x1A0A2C,
    skin: 0x7DE6F7,
    btn: 0xB0358F,
    btn_press: 0xC844A4,
    icon_top: 0x452470,
    icon_bot: 0x1E0F33,
    icon_edge: 0x63359C,
    icon_shadow: 0x0B0514,
    map: [
        0x1A0E2C, 0x3B2460, 0x6E4E99, 0xE0B8F0, 0xFF5FD2, 0x7A6496, 0x4FB8F0, 0x4FBFA0,
    ],
    light: false,
    ruled: (0, 0),
    layout: Layout::Cards,
    mascot: Mascot::Robot,
    focus: "",
};

/// Light: a lined notebook page, bamboo green and a panda.
pub const PANDA: Theme = Theme {
    id: "panda",
    bg: 0xFBF8F0,
    card: 0xFFFFFF,
    card_edge: 0xD8D2C3,
    card_press: 0xF0ECE2,
    track: 0xE9E4D8,
    text: 0x23262C,
    muted: 0x5E6370,
    faint: 0xA6A398,
    amber: 0xC7860F,
    red: 0xD2463A,
    green: 0x3A9A5C,
    accent: 0x3A8F5A,
    ink: 0x1F2227,
    skin: 0xFFFFFF,
    btn: 0x3A8F5A,
    btn_press: 0x2F7A4B,
    icon_top: 0xFFFFFF,
    icon_bot: 0xEFEADF,
    icon_edge: 0xCFC8B8,
    icon_shadow: 0xDDD6C6,
    map: [
        0xF6F2E8, 0xDCD5C6, 0xB5AC9A, 0x7A6F5C, 0xD2763F, 0xA09684, 0x7FB2DE, 0x9CCB9A,
    ],
    light: true,
    ruled: (0xD3E0EE, 0xF0B4B4),
    layout: Layout::Cards,
    mascot: Mascot::Panda,
    focus: "",
};

/// Every theme, in the order the app lists them. The index is what the firmware stores.
pub const ALL: [&Theme; 6] = [&RUSTY, &CLAUDE, &CODEX, &VOLT, &SYNTH, &PANDA];

static CURRENT: G<&'static Theme> = G::new(&RUSTY);

pub fn t() -> &'static Theme {
    CURRENT.get()
}

/// Picks the theme by its index in `ALL` (unknown = Rusty). Call before `api::init`.
pub fn set(index: usize) {
    *CURRENT.get() = ALL.get(index).copied().unwrap_or(&RUSTY);
}

pub fn index() -> usize {
    let id = t().id;
    ALL.iter().position(|x| x.id == id).unwrap_or(0)
}

/// Index of a theme name from the app; None for names this firmware does not know.
pub fn index_of(id: &str) -> Option<usize> {
    ALL.iter().position(|x| x.id == id)
}

pub fn BG() -> u32 {
    t().bg
}
pub fn CARD() -> u32 {
    t().card
}
pub fn CARD_EDGE() -> u32 {
    t().card_edge
}
pub fn CARD_PRESS() -> u32 {
    t().card_press
}
pub fn TRACK() -> u32 {
    t().track
}
pub fn TEXT() -> u32 {
    t().text
}
pub fn MUTED() -> u32 {
    t().muted
}
pub fn FAINT() -> u32 {
    t().faint
}
pub fn AMBER() -> u32 {
    t().amber
}
pub fn RED() -> u32 {
    t().red
}
pub fn GREEN() -> u32 {
    t().green
}
/// The accent (it was peach before there were themes).
pub fn PEACH() -> u32 {
    t().accent
}
/// Dark ink for outlines (it was cocoa before there were themes).
pub fn COCOA() -> u32 {
    t().ink
}
pub fn BTN() -> u32 {
    t().btn
}
pub fn BTN_PRESS() -> u32 {
    t().btn_press
}
/// Text on a filled button.
pub fn ON_BTN() -> u32 {
    if t().light { 0xFFFFFF } else { t().text }
}
pub fn light() -> bool {
    t().light
}

/// `a` blended towards `b` by `k` of 255.
pub fn mix(a: u32, b: u32, k: u32) -> u32 {
    let ch = |s: u32| {
        let x = (a >> s) & 0xFF;
        let y = (b >> s) & 0xFF;
        ((x * (255 - k) + y * k) / 255) << s
    };
    ch(16) | ch(8) | ch(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_found() {
        for (i, th) in ALL.iter().enumerate() {
            assert_eq!(index_of(th.id), Some(i));
        }
        assert_eq!(index_of("nope"), None);
        assert_eq!(mix(0x000000, 0xFFFFFF, 255), 0xFFFFFF);
        assert_eq!(mix(0x102030, 0x102030, 77), 0x102030);
    }
}
