//! Data the UI shows (pushed in by the application) and the events it hands back.

use crate::{ids, theme::ThemeId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Tr,
}

impl Lang {
    /// Pick the caption for the active language.
    pub fn t<'a>(self, en: &'a str, tr: &'a str) -> &'a str {
        if self == Lang::Tr { tr } else { en }
    }

    /// Upper-case with the Turkish dotted/dotless i rules ("ayarlar" -> "AYARLAR", "izle" -> "İZLE").
    pub fn upper(self, s: &str) -> String {
        if self == Lang::Tr {
            s.chars()
                .flat_map(|c| match c {
                    'i' => vec!['İ'],
                    'ı' => vec!['I'],
                    c => c.to_uppercase().collect(),
                })
                .collect()
        } else {
            s.to_uppercase()
        }
    }
}

/// Which window the `Ui` draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Surface {
    /// The eight-page settings window.
    #[default]
    Settings,
    /// The profile (JSON) editor window.
    Editor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Page {
    #[default]
    General,
    Clock,
    Animations,
    GifStudio,
    Display,
    Media,
    /// Screen / webcam mirror and future system monitors (v0.7.0).
    Widgets,
    About,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::General,
        Page::Clock,
        Page::Animations,
        Page::GifStudio,
        Page::Display,
        Page::Media,
        Page::Widgets,
        Page::About,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    pub fn from_nav_id(id: u32) -> Option<Page> {
        id.checked_sub(ids::NAV_BASE).and_then(|i| Self::ALL.get(i as usize).copied())
    }

    pub fn nav_id(self) -> u32 {
        ids::NAV_BASE + self.index() as u32
    }
}

/// RGBA image (straight alpha) used for the donation QR code.
#[derive(Clone, Debug, Default)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// One slider of the GIF Studio editor. The application decides the meaning; the UI only draws and moves it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioSlider {
    pub id: u32,
    pub min: i32,
    pub max: i32,
    pub value: i32,
    /// Read-out next to the slider ("1.25×", "+12 px", …).
    pub text: String,
}

/// State of the GIF Studio editor (the "GIF Studio" page).
#[derive(Clone, Debug, Default)]
pub struct StudioModel {
    /// A GIF is open; the editing cards are shown only then.
    pub loaded: bool,
    pub name: String,
    /// "128×64 · 24 frames · 2.4 s" style description of the source.
    pub info: String,
    /// In `ids::STUDIO_SLIDER_BASE` order.
    pub sliders: Vec<StudioSlider>,
    /// The frame being previewed, straight-alpha RGBA, already shrunk to preview size.
    pub source: Option<Image>,
    /// 1-bit result of the same frame, row-major, `mono_w * mono_h` entries.
    pub mono: Vec<bool>,
    pub mono_w: usize,
    pub mono_h: usize,
    /// The previews are advancing (`false` = paused by the user).
    pub playing: bool,
    /// Result of the last Save / Export / Open action; empty hides the line.
    pub status: String,
    pub status_ok: bool,
}

impl StudioModel {
    pub fn slider(&self, id: u32) -> Option<&StudioSlider> {
        self.sliders.iter().find(|s| s.id == id)
    }
}

#[derive(Clone, Debug)]
pub struct UiModel {
    pub surface: Surface,
    pub lang: Lang,
    /// The window's colour theme (v1.1.0; before, `dark: bool`).
    pub theme: ThemeId,
    pub page: Page,
    /// Action ids that are currently "on" (selected radios, enabled toggles).
    pub checked: Vec<u32>,
    /// Screen brightness 1..=10, `None` = device default.
    pub brightness: Option<u8>,
    pub profiles: Vec<String>,
    pub profile_selected: usize,
    /// Row of the profile that is currently playing on the OLED.
    pub profile_running: Option<usize>,
    /// 128×64 mirror of the OLED, row-major, `true` = lit pixel.
    pub oled: Vec<bool>,
    /// `true` while `oled` is the frame the base station is really showing; `false` when it is only a preview
    /// (no device frame available, or a GIF that was picked but is not playing yet).
    pub oled_live: bool,
    pub connected: bool,
    pub device_name: String,
    /// "v0.5.3" style label for the footer / info rows.
    pub version: String,
    pub qr: Option<Image>,
    /// 128 × 64 previews drawn by the application (clock, media and monitor galleries), by action id.
    pub thumbs: Vec<(u32, Vec<bool>)>,
    pub studio: StudioModel,
    /// The outputs the audio visualizer can listen to (Media page, v1.1.0): label and hint of each row, in the order
    /// of `ids::AUDIO_OUTPUT_BASE` (at most `ids::AUDIO_OUTPUT_MAX`).
    pub audio_outputs: Vec<(String, Option<String>)>,
    /// Profile name shown under the editor heading (editor surface only).
    pub editor_title: String,
    /// Result of the last Save / Validate action; empty hides the status line.
    pub editor_status: String,
    pub editor_status_ok: bool,
}

pub const OLED_W: usize = 128;
pub const OLED_H: usize = 64;

impl Default for UiModel {
    fn default() -> Self {
        Self {
            surface: Surface::Settings,
            lang: Lang::En,
            theme: ThemeId::Dark,
            page: Page::General,
            checked: Vec::new(),
            brightness: None,
            profiles: Vec::new(),
            profile_selected: 0,
            profile_running: None,
            oled: vec![false; OLED_W * OLED_H],
            oled_live: true,
            connected: false,
            device_name: "SteelSeries Arctis Nova Pro Wireless".to_owned(),
            version: "v0.0.0".to_owned(),
            qr: None,
            thumbs: Vec::new(),
            studio: StudioModel::default(),
            audio_outputs: Vec::new(),
            editor_title: String::new(),
            editor_status: String::new(),
            editor_status_ok: true,
        }
    }
}

impl UiModel {
    pub fn is_checked(&self, id: u32) -> bool {
        self.checked.contains(&id)
    }

    /// The preview picture of `id`, if the application supplied one.
    pub fn thumb(&self, id: u32) -> Option<&[bool]> {
        self.thumbs.iter().find(|(i, _)| *i == id).map(|(_, px)| px.as_slice())
    }

    pub fn set_oled_bitmap<I: IntoIterator<Item = bool>>(&mut self, pixels: I) {
        for (dst, src) in self.oled.iter_mut().zip(pixels) {
            *dst = src;
        }
    }
}

/// What the window host has to act on.
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    /// A button / radio / toggle was activated (see `ids`).
    Action(u32),
    /// Brightness slider moved to 1..=10.
    Brightness(u8),
    /// A GIF Studio slider moved (`ids::STUDIO_SLIDER_BASE + index`, new value).
    Slider(u32, i32),
    /// Profile list selection changed to this row.
    ProfileSelected(usize),
    /// Sidebar page changed (already applied in the model; host may want to persist it).
    PageChanged(Page),
    /// Escape was pressed: hide the window.
    Close,
    /// A key typed while the calculator runs and the Widgets page is shown (one of `ids::CALC_KEYS`, or `)`, which
    /// is typed but has no button).
    CalcKey(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Hand,
}
