//! Themes: one choice colours the display (sent as `cfg.theme`, see device.rs) and the
//! settings window, and picks who lives on both. The ids match the display firmware's
//! `pal::ALL`; a display that does not know an id keeps its current theme.

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Warm dark brown with the helper robot. Before themes the window had a
    /// dark/light/system switch; those values read as Rusty (dark) and Panda (light).
    #[default]
    #[serde(alias = "system", alias = "dark")]
    Rusty,
    /// Black and Claude orange, big numbers, a pixel critter. Shows Claude only.
    Claude,
    /// Green phosphor terminal. Shows Codex only.
    Codex,
    /// Graphite and teal; every limit is a battery.
    Volt,
    /// Deep violet, hot pink, a cyan robot.
    Synth,
    /// Light: a lined notebook page and a panda.
    #[serde(alias = "light")]
    Panda,
}

/// Who lives on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mascot {
    Robot,
    Critter,
    Term,
    Battery,
    Panda,
}

/// How the display's home screen shows the usage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Cards,
    Batteries,
    Focus,
}

/// The colours of the settings window for one theme.
#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    pub header: Color32,
    pub card: Color32,
    pub edge: Color32,
    pub track: Color32,
    pub widget: Color32,
    pub widget_hover: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub green: Color32,
    /// Dark ink for faces and outlines.
    pub ink: Color32,
    /// The robot's skin.
    pub skin: Color32,
    /// Ruled paper behind the page (lines, margin); None for plain themes.
    pub ruled: Option<(Color32, Color32)>,
    pub light: bool,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const RUSTY: Pal = Pal {
    bg: rgb(0x000000),
    header: rgb(0x000000),
    card: rgb(0x0F0F0F),
    edge: rgb(0x242424),
    track: rgb(0x1A1A1A),
    widget: rgb(0x181818),
    widget_hover: rgb(0x262626),
    text: rgb(0xF2F2F2),
    muted: rgb(0x9C9C9C),
    faint: rgb(0x606060),
    accent: rgb(0xF2B98E),
    on_accent: rgb(0x1A1009),
    amber: rgb(0xE8B04B),
    red: rgb(0xE36D5C),
    green: rgb(0x8CC49A),
    ink: rgb(0x3A2A20),
    skin: rgb(0xF2B98E),
    ruled: None,
    light: false,
};

const CLAUDE: Pal = Pal {
    bg: rgb(0x0A0908),
    header: rgb(0x050403),
    card: rgb(0x15110F),
    edge: rgb(0x2C211B),
    track: rgb(0x1E1714),
    widget: rgb(0x1A1512),
    widget_hover: rgb(0x271E19),
    text: rgb(0xF1E6DA),
    muted: rgb(0xB59482),
    faint: rgb(0x6B4F40),
    accent: rgb(0xD97757),
    on_accent: rgb(0x1A0E08),
    amber: rgb(0xEDB24A),
    red: rgb(0xF05A47),
    green: rgb(0x9CC48A),
    ink: rgb(0x1A0E08),
    skin: rgb(0xD97757),
    ruled: None,
    light: false,
};

const CODEX: Pal = Pal {
    bg: rgb(0x040806),
    header: rgb(0x020403),
    card: rgb(0x0A120E),
    edge: rgb(0x1A2D23),
    track: rgb(0x0F1A15),
    widget: rgb(0x0F1A15),
    widget_hover: rgb(0x16261E),
    text: rgb(0xD9F7E6),
    muted: rgb(0x7DB898),
    faint: rgb(0x3B5C4B),
    accent: rgb(0x4BE39B),
    on_accent: rgb(0x02110A),
    amber: rgb(0xE6C350),
    red: rgb(0xFF6B6B),
    green: rgb(0x4BE39B),
    ink: rgb(0x02110A),
    skin: rgb(0x4BE39B),
    ruled: None,
    light: false,
};

const VOLT: Pal = Pal {
    bg: rgb(0x0C1016),
    header: rgb(0x080B10),
    card: rgb(0x141A23),
    edge: rgb(0x253041),
    track: rgb(0x1A222D),
    widget: rgb(0x18202A),
    widget_hover: rgb(0x222C39),
    text: rgb(0xE8EEF5),
    muted: rgb(0x8D9AAD),
    faint: rgb(0x4A5568),
    accent: rgb(0x4FE3D0),
    on_accent: rgb(0x071016),
    amber: rgb(0xF6C343),
    red: rgb(0xFF5D6C),
    green: rgb(0x5BE38B),
    ink: rgb(0x071016),
    skin: rgb(0x4FE3D0),
    ruled: None,
    light: false,
};

const SYNTH: Pal = Pal {
    bg: rgb(0x130A21),
    header: rgb(0x0D0618),
    card: rgb(0x1C1030),
    edge: rgb(0x3B2263),
    track: rgb(0x24143B),
    widget: rgb(0x221338),
    widget_hover: rgb(0x2E1A4A),
    text: rgb(0xF8ECFF),
    muted: rgb(0xB89DD6),
    faint: rgb(0x6A5488),
    accent: rgb(0xFF5FD2),
    on_accent: rgb(0x1A0A2C),
    amber: rgb(0xFFC85A),
    red: rgb(0xFF4F7A),
    green: rgb(0x4FF0DC),
    ink: rgb(0x1A0A2C),
    skin: rgb(0x7DE6F7),
    ruled: None,
    light: false,
};

const PANDA: Pal = Pal {
    bg: rgb(0xFBF8F0),
    header: rgb(0xFFFFFF),
    card: rgb(0xFFFFFF),
    edge: rgb(0xDDD6C6),
    track: rgb(0xEEE9DE),
    widget: rgb(0xF4F0E6),
    widget_hover: rgb(0xE9E3D6),
    text: rgb(0x23262C),
    muted: rgb(0x5E6370),
    faint: rgb(0xA6A398),
    accent: rgb(0x3A8F5A),
    on_accent: rgb(0xFFFFFF),
    amber: rgb(0xB07510),
    red: rgb(0xC4422E),
    green: rgb(0x2E8B57),
    ink: rgb(0x1F2227),
    skin: rgb(0xFFFFFF),
    ruled: Some((rgb(0xD3E0EE), rgb(0xF0B4B4))),
    light: true,
};

impl Theme {
    pub const ALL: [Theme; 6] = [Theme::Rusty, Theme::Claude, Theme::Codex, Theme::Volt, Theme::Synth, Theme::Panda];

    /// Name on the wire.
    pub fn id(self) -> &'static str {
        match self {
            Theme::Rusty => "rusty",
            Theme::Claude => "claude",
            Theme::Codex => "codex",
            Theme::Volt => "volt",
            Theme::Synth => "synth",
            Theme::Panda => "panda",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Rusty => "Rusty",
            Theme::Claude => "Claude",
            Theme::Codex => "Terminal",
            Theme::Volt => "Volt",
            Theme::Synth => "Synthwave",
            Theme::Panda => "Panda",
        }
    }

    /// One line about the theme (English; translated in i18n.rs).
    pub fn blurb(self) -> &'static str {
        match self {
            Theme::Rusty => "Warm and cozy, with the little robot.",
            Theme::Claude => "Big numbers in Claude orange and a pixel critter.",
            Theme::Codex => "Green on black, like a terminal.",
            Theme::Volt => "Every limit is a battery.",
            Theme::Synth => "Neon pink and violet for late nights.",
            Theme::Panda => "A lined notebook page and a panda.",
        }
    }

    /// The tool a theme is made for: it shows that one only.
    pub fn only(self) -> Option<&'static str> {
        match self {
            Theme::Claude => Some("claude"),
            Theme::Codex => Some("codex"),
            _ => None,
        }
    }

    pub fn layout(self) -> Layout {
        match self {
            Theme::Claude | Theme::Codex => Layout::Focus,
            Theme::Volt => Layout::Batteries,
            _ => Layout::Cards,
        }
    }

    pub fn mascot(self) -> Mascot {
        match self {
            Theme::Rusty | Theme::Synth => Mascot::Robot,
            Theme::Claude => Mascot::Critter,
            Theme::Codex => Mascot::Term,
            Theme::Volt => Mascot::Battery,
            Theme::Panda => Mascot::Panda,
        }
    }

    pub fn pal(self) -> &'static Pal {
        match self {
            Theme::Rusty => &RUSTY,
            Theme::Claude => &CLAUDE,
            Theme::Codex => &CODEX,
            Theme::Volt => &VOLT,
            Theme::Synth => &SYNTH,
            Theme::Panda => &PANDA,
        }
    }

    pub fn light(self) -> bool {
        self.pal().light
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_appearance_values_still_load() {
        #[derive(Deserialize)]
        struct C {
            theme: Theme,
        }
        let read = |v: &str| toml::from_str::<C>(&format!("theme = \"{v}\"")).unwrap().theme;
        assert_eq!(read("system"), Theme::Rusty);
        assert_eq!(read("dark"), Theme::Rusty);
        assert_eq!(read("light"), Theme::Panda);
        assert_eq!(read("claude"), Theme::Claude);
        for t in Theme::ALL {
            assert_eq!(read(t.id()), t);
        }
    }
}
