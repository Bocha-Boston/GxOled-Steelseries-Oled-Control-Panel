//! Colour tokens. Values for the dark palette were sampled from the design reference; every other palette keeps
//! the same roles so every widget works in all of them. v1.1.0 added five themes next to Dark and Light (in place
//! of the classic settings window): OLED Black, Arctic, Crimson, Violet and Sand.

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Window shell behind sidebar + header.
    pub shell: &'static str,
    /// Page background (the content area).
    pub content: &'static str,
    pub card: &'static str,
    pub card_border: &'static str,
    /// Rows, chips and inputs sitting on a card.
    pub row: &'static str,
    pub row_hover: &'static str,
    pub row_border: &'static str,
    pub divider: &'static str,
    pub text: &'static str,
    pub text_dim: &'static str,
    pub text_muted: &'static str,
    pub accent: &'static str,
    pub on_accent: &'static str,
    /// Selected row background / border (accent tinted).
    pub sel_bg: &'static str,
    pub sel_border: &'static str,
    pub accent_tile: &'static str,
    pub ring: &'static str,
    pub toggle_off: &'static str,
    pub green: &'static str,
    pub green_bg: &'static str,
    pub oled_bg: &'static str,
    pub oled_border: &'static str,
    pub shadow: &'static str,
}

pub const DARK: Palette = Palette {
    dark: true,
    shell: "#141414",
    content: "#0f0f0f",
    card: "#1a1a1a",
    card_border: "#262626",
    row: "#222222",
    row_hover: "#292929",
    row_border: "#2b2b2b",
    divider: "#2a2a2a",
    text: "#ffffff",
    text_dim: "#9ca3af",
    text_muted: "#6b7280",
    accent: "#ff6b00",
    on_accent: "#ffffff",
    sel_bg: "#2d2118",
    sel_border: "#5a3414",
    accent_tile: "#372417",
    ring: "#4b4b4b",
    toggle_off: "#3a3a3a",
    green: "#22c55e",
    green_bg: "#14301f",
    oled_bg: "#000000",
    oled_border: "#2a2a2a",
    shadow: "#000000",
};

pub const LIGHT: Palette = Palette {
    dark: false,
    shell: "#ffffff",
    content: "#f4f4f5",
    card: "#ffffff",
    card_border: "#e4e4e7",
    row: "#f4f4f5",
    row_hover: "#ececee",
    row_border: "#e4e4e7",
    divider: "#e4e4e7",
    text: "#111827",
    text_dim: "#4b5563",
    text_muted: "#6b7280",
    accent: "#ff6b00",
    on_accent: "#ffffff",
    sel_bg: "#fff1e6",
    sel_border: "#ffb780",
    accent_tile: "#ffe9d9",
    ring: "#b8bcc4",
    toggle_off: "#c9ccd2",
    green: "#16a34a",
    green_bg: "#dcf5e5",
    oled_bg: "#000000",
    oled_border: "#d4d4d8",
    shadow: "#000000",
};

/// True black surfaces: the window disappears into a dark room, like the OLED itself.
pub const BLACK: Palette = Palette {
    dark: true,
    shell: "#000000",
    content: "#000000",
    card: "#0c0c0c",
    card_border: "#1f1f1f",
    row: "#151515",
    row_hover: "#1d1d1d",
    row_border: "#242424",
    divider: "#1f1f1f",
    text: "#ffffff",
    text_dim: "#a3a3a3",
    text_muted: "#737373",
    accent: "#ff6b00",
    on_accent: "#ffffff",
    sel_bg: "#26170c",
    sel_border: "#5c3313",
    accent_tile: "#2b1a0d",
    ring: "#404040",
    toggle_off: "#2e2e2e",
    green: "#22c55e",
    green_bg: "#0d2416",
    oled_bg: "#000000",
    oled_border: "#262626",
    shadow: "#000000",
};

/// Deep navy with an ice-blue accent (dark text on the accent).
pub const ARCTIC: Palette = Palette {
    dark: true,
    shell: "#0d1420",
    content: "#0a1019",
    card: "#111a27",
    card_border: "#1d2a3b",
    row: "#172233",
    row_hover: "#1c2a3e",
    row_border: "#22324a",
    divider: "#1e2b3d",
    text: "#f1f5f9",
    text_dim: "#94a3b8",
    text_muted: "#64748b",
    accent: "#38bdf8",
    on_accent: "#04121f",
    sel_bg: "#11283a",
    sel_border: "#1f5b80",
    accent_tile: "#12304a",
    ring: "#3a4a60",
    toggle_off: "#2a3a50",
    green: "#34d399",
    green_bg: "#0f2a26",
    oled_bg: "#000000",
    oled_border: "#1d2a3b",
    shadow: "#000000",
};

/// Warm near-black with a red accent.
pub const CRIMSON: Palette = Palette {
    dark: true,
    shell: "#141012",
    content: "#0f0b0c",
    card: "#1a1416",
    card_border: "#2a1f22",
    row: "#221a1c",
    row_hover: "#2a2023",
    row_border: "#302427",
    divider: "#2a1f22",
    text: "#ffffff",
    text_dim: "#b3a3a7",
    text_muted: "#7d6d71",
    accent: "#f43f5e",
    on_accent: "#ffffff",
    sel_bg: "#2e1519",
    sel_border: "#6d2230",
    accent_tile: "#381a20",
    ring: "#4a3a3e",
    toggle_off: "#3a2e31",
    green: "#22c55e",
    green_bg: "#14301f",
    oled_bg: "#000000",
    oled_border: "#2a1f22",
    shadow: "#000000",
};

/// Dark plum with a lavender accent (dark text on the accent).
pub const VIOLET: Palette = Palette {
    dark: true,
    shell: "#110e19",
    content: "#0c0a13",
    card: "#16121f",
    card_border: "#251f36",
    row: "#1e1830",
    row_hover: "#251e3a",
    row_border: "#2a2340",
    divider: "#251f36",
    text: "#ffffff",
    text_dim: "#a8a1c2",
    text_muted: "#736c8f",
    accent: "#a78bfa",
    on_accent: "#160b2e",
    sel_bg: "#231a3a",
    sel_border: "#4f3c88",
    accent_tile: "#2a1f48",
    ring: "#4a4266",
    toggle_off: "#352d4d",
    green: "#22c55e",
    green_bg: "#14301f",
    oled_bg: "#000000",
    oled_border: "#251f36",
    shadow: "#000000",
};

/// Warm paper tones with a burnt-orange accent.
pub const SAND: Palette = Palette {
    dark: false,
    shell: "#fbf8f2",
    content: "#f4efe6",
    card: "#fffdf9",
    card_border: "#e8e0d2",
    row: "#f6f0e6",
    row_hover: "#f0e8db",
    row_border: "#e6ddcd",
    divider: "#ebe3d6",
    text: "#24201a",
    text_dim: "#5f5548",
    text_muted: "#8a7f70",
    accent: "#c2410c",
    on_accent: "#ffffff",
    sel_bg: "#fbeadf",
    sel_border: "#efb48f",
    accent_tile: "#f8e4d4",
    ring: "#c8bdae",
    toggle_off: "#d8cebf",
    green: "#15803d",
    green_bg: "#dcf2e3",
    oled_bg: "#000000",
    oled_border: "#ddd3c3",
    shadow: "#3b2f20",
};

/// The themes of the settings window (General page, v1.1.0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    #[default]
    Dark,
    Light,
    Black,
    Arctic,
    Crimson,
    Violet,
    Sand,
}

impl ThemeId {
    /// Every theme, in the order of the theme gallery.
    pub const ALL: [ThemeId; 7] = [Self::Dark, Self::Light, Self::Black, Self::Arctic, Self::Crimson, Self::Violet, Self::Sand];

    pub fn palette(self) -> &'static Palette {
        match self {
            Self::Dark => &DARK,
            Self::Light => &LIGHT,
            Self::Black => &BLACK,
            Self::Arctic => &ARCTIC,
            Self::Crimson => &CRIMSON,
            Self::Violet => &VIOLET,
            Self::Sand => &SAND,
        }
    }

    /// English and Turkish name.
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Dark => ("Dark", "Koyu"),
            Self::Light => ("Light", "Açık"),
            Self::Black => ("OLED Black", "OLED Siyah"),
            Self::Arctic => ("Arctic", "Arktik"),
            Self::Crimson => ("Crimson", "Kızıl"),
            Self::Violet => ("Violet", "Mor"),
            Self::Sand => ("Sand", "Kum"),
        }
    }

    /// The control id of the theme's tile (`ids::THEMES` has the same order as `ALL`).
    pub fn id(self) -> u32 {
        crate::ids::THEMES[Self::ALL.iter().position(|t| *t == self).unwrap_or(0)]
    }

    pub fn from_id(id: u32) -> Option<ThemeId> {
        crate::ids::THEMES.iter().position(|t| *t == id).map(|i| Self::ALL[i])
    }
}

/// Tinted icon tiles used in card headers (icon colour, tile background) per theme.
#[derive(Clone, Copy, Debug)]
pub enum Tone {
    Orange,
    Indigo,
    Violet,
    Green,
    Red,
    Blue,
    Gray,
}

impl Tone {
    pub fn colors(self, dark: bool) -> (&'static str, &'static str) {
        match (self, dark) {
            (Tone::Orange, true) => ("#ff6b00", "#372417"),
            (Tone::Orange, false) => ("#ea580c", "#ffe9d9"),
            (Tone::Indigo, true) => ("#6366f1", "#1d1f3d"),
            (Tone::Indigo, false) => ("#4f46e5", "#e5e7ff"),
            (Tone::Violet, true) => ("#8b5cf6", "#2a1f45"),
            (Tone::Violet, false) => ("#7c3aed", "#ede5ff"),
            (Tone::Green, true) => ("#22c55e", "#17301f"),
            (Tone::Green, false) => ("#16a34a", "#dcf5e5"),
            (Tone::Red, true) => ("#ef4444", "#3a1d1f"),
            (Tone::Red, false) => ("#dc2626", "#fde4e4"),
            (Tone::Blue, true) => ("#3b82f6", "#1b2640"),
            (Tone::Blue, false) => ("#2563eb", "#dfeaff"),
            (Tone::Gray, true) => ("#9ca3af", "#262626"),
            (Tone::Gray, false) => ("#6b7280", "#e4e4e7"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(hex: &str) -> f64 {
        assert!(hex.len() == 7 && hex.starts_with('#'), "{hex} is not #rrggbb");
        let channel = |i: usize| {
            let c = u8::from_str_radix(&hex[i..i + 2], 16).expect("hex digit") as f64 / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn theme_ids_round_trip_and_are_unique() {
        for theme in ThemeId::ALL {
            assert_eq!(ThemeId::from_id(theme.id()), Some(theme));
        }
        let mut ids: Vec<u32> = ThemeId::ALL.iter().map(|t| t.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ThemeId::ALL.len());
        assert_eq!(ThemeId::from_id(0), None);
        assert_eq!(ThemeId::default(), ThemeId::Dark);
    }

    /// No theme may be harder to read than the two original ones (Dark and Light).
    #[test]
    fn every_theme_is_readable() {
        for theme in ThemeId::ALL {
            let p = theme.palette();
            let name = theme.names().0;
            assert!(contrast(p.text, p.card) >= 7.0, "{name}: text on cards");
            assert!(contrast(p.text, p.content) >= 7.0, "{name}: text on the page");
            assert!(contrast(p.text, p.sel_bg) >= 7.0, "{name}: text on a selected row");
            assert!(contrast(p.text_dim, p.card) >= 4.5, "{name}: secondary text");
            assert!(contrast(p.text_muted, p.card) >= 3.0, "{name}: hints");
            assert!(contrast(p.on_accent, p.accent) >= 2.8, "{name}: text on the accent");
            // `dark` decides the icon tints and the Windows title bar: it has to match the surfaces.
            assert_eq!(p.dark, luminance(p.content) < 0.2, "{name}: dark flag");
            for c in [p.shell, p.card_border, p.row, p.row_hover, p.row_border, p.divider, p.accent_tile, p.ring, p.toggle_off, p.green, p.green_bg, p.oled_bg, p.oled_border, p.shadow, p.sel_border] {
                luminance(c);
            }
        }
    }
}
