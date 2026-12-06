#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battery;
mod os;
#[cfg(target_os = "windows")]
mod shell;
#[cfg(target_os = "windows")]
mod profile_files;
// The settings window and profile editor (v0.5.3; the only ones since v1.1.0 removed the classic window), GIF Studio
// editor (v0.6.0).
#[cfg(target_os = "windows")]
mod modern_window;
#[cfg(target_os = "windows")]
mod modern_ui;
#[cfg(target_os = "windows")]
mod settings_ui;
#[cfg(target_os = "windows")]
mod go_bridge;
mod startup;
// Widgets page (v0.7.0): screen and webcam mirror.
mod widgets;
#[cfg(target_os = "windows")]
mod webcam;
#[cfg(target_os = "windows")]
mod sources;
// v0.8.0: System Monitor (sensor readings) and Calculator widgets, drawn by GxOled.
mod hwmon;
// v0.8.0: animation profile rules, names and built-in texts.
mod profiles;
#[cfg(target_os = "windows")]
mod native;
#[cfg(target_os = "windows")]
mod calc_input;
#[cfg(target_os = "windows")]
mod audio;
#[cfg(target_os = "windows")]
mod session;

use chrono::{DateTime, Local, TimeDelta, Timelike};
use gxoled_draw::{ClockStyle as DrawClockStyle, DrawDevice, DrawEvent, DrawLayer, LayerId, ShiftMode, TextRenderer, bitmap_from_memory};
use gxoled_lib::{Bitmap, Device};
use os::{Media, OSFeatures, OSImpl};
use rfd::{MessageDialog, MessageLevel};
use sdl3_sys::everything as sdl;
use serde::{Deserialize, Serialize};
use std::{
    ffi::CStr,
    io::Write,
    os::raw::c_void,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const NOTIF_DUR: Duration = Duration::from_secs(5);
/// How long the title and artist of a new track stay up before the audio visualizer shows (both enabled).
#[cfg(target_os = "windows")]
const MEDIA_BANNER: Duration = Duration::from_secs(5);

/// Times (ms) the base station's own volume screen can stay up after the knob stops moving,
/// before GxOled takes the OLED back. The first entry that equals the default is the factory value.
const VOLUME_OSD_HOLD_CHOICES_MS: [u32; 7] = [1000, 1500, 2000, 2500, 3000, 4000, 5000];
const DEFAULT_VOLUME_OSD_HOLD_MS: u32 = 2500;

/// Snap a stored value to the nearest selectable one (a hand-edited config must not produce a
/// time the UI cannot show); the lower choice wins a tie.
fn normalize_volume_osd_hold_ms(ms: u32) -> u32 {
    VOLUME_OSD_HOLD_CHOICES_MS
        .iter()
        .copied()
        .min_by_key(|choice| (choice.abs_diff(ms), *choice))
        .unwrap_or(DEFAULT_VOLUME_OSD_HOLD_MS)
}

/// Menu/window caption of one choice, e.g. `2.5 s (default)` / `2,5 sn (varsayılan)`.
#[cfg(target_os = "windows")]
fn volume_osd_hold_label(ms: u32, turkish: bool) -> String {
    let seconds = if ms % 1000 == 0 { format!("{}", ms / 1000) } else { format!("{}.{}", ms / 1000, (ms % 1000) / 100) };
    let seconds = if turkish { seconds.replace('.', ",") } else { seconds };
    let unit = if turkish { "sn" } else { "s" };
    let default = if ms == DEFAULT_VOLUME_OSD_HOLD_MS { if turkish { " (varsayılan)" } else { " (default)" } } else { "" };
    format!("{seconds} {unit}{default}")
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq)]
enum ConfigTimeMode {
    Off,
    #[default]
    H24,
    H12,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
enum ConfigClockStyle {
    #[default]
    DigitalOriginal,
    DigitalBold,
    AnalogRound,
    AnalogSquare,
    CasioF91W,
    // The designs of gxoled_draw::designs. Minimal Pill (v0.8.0) was removed in v0.9.0.
    #[serde(alias = "MinimalPill")]
    CleanDigital,
    BigBold,
    SplitTech,
    RightCalendar,
    ModernAnalog,
    ModernSquare,
    Segment,
}
impl ConfigClockStyle {
    /// Every style, in the order of the clock gallery (left to right) and the tray menu (`ids::CLOCK_STYLES` has
    /// the same order).
    const ALL: [ConfigClockStyle; 12] = [
        Self::DigitalOriginal,
        Self::DigitalBold,
        Self::BigBold,
        Self::Segment,
        Self::CasioF91W,
        Self::AnalogRound,
        Self::AnalogSquare,
        Self::ModernAnalog,
        Self::ModernSquare,
        Self::CleanDigital,
        Self::SplitTech,
        Self::RightCalendar,
    ];
    fn design(self) -> Option<gxoled_draw::designs::Design> {
        use gxoled_draw::designs::Design;
        Some(match self {
            Self::CleanDigital => Design::CleanDigital,
            Self::BigBold => Design::BigBold,
            Self::SplitTech => Design::SplitTech,
            Self::RightCalendar => Design::RightCalendar,
            Self::ModernAnalog => Design::ModernAnalog,
            Self::ModernSquare => Design::ModernSquare,
            Self::Segment => Design::Segment,
            _ => return None,
        })
    }
    fn to_draw(self) -> DrawClockStyle {
        match self {
            Self::DigitalOriginal => DrawClockStyle::DigitalOriginal,
            Self::DigitalBold => DrawClockStyle::DigitalBold,
            Self::AnalogRound => DrawClockStyle::AnalogRound,
            Self::AnalogSquare => DrawClockStyle::AnalogSquare,
            Self::CasioF91W => DrawClockStyle::CasioF91W,
            other => DrawClockStyle::Design(other.design().expect("every other style is a design")),
        }
    }
    fn is_analog(self) -> bool {
        matches!(self, Self::AnalogRound | Self::AnalogSquare)
    }
    /// Styles that cover the whole screen and therefore never move for burn-in protection (the pixel shift still
    /// applies) and leave no room for the headset status icon.
    fn is_full_screen(self) -> bool {
        self == Self::CasioF91W
    }
    /// (English, Turkish) name, as in the gallery.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::DigitalOriginal => ("Digital Standard", "Dijital Standart"),
            Self::DigitalBold => ("Digital Big", "Dijital Büyük"),
            Self::AnalogRound => ("Round", "Yuvarlak"),
            Self::AnalogSquare => ("Square", "Kare"),
            Self::CasioF91W => ("Casio Digital Dial", "Casio Dijital Kadran"),
            Self::CleanDigital => ("Clean Digital", "Sade Dijital"),
            Self::BigBold => ("Monochrome Bold", "Monokrom Kalın"),
            Self::SplitTech => ("Left Calendar", "Takvimli Sol"),
            Self::RightCalendar => ("Right Calendar", "Takvimli Sağ"),
            Self::ModernAnalog => ("Modern Round", "Modern Yuvarlak"),
            Self::ModernSquare => ("Modern Square", "Modern Kare"),
            Self::Segment => ("Segment", "Segment"),
        }
    }
    /// The tray entry's initial (English) title; `translate_tray` sets the language.
    fn tray_title(self) -> &'static CStr {
        match self {
            Self::DigitalOriginal => c"Digital Standard",
            Self::DigitalBold => c"Digital Big",
            Self::AnalogRound => c"Round",
            Self::AnalogSquare => c"Square",
            Self::CasioF91W => c"Casio Digital Dial",
            Self::CleanDigital => c"Clean Digital",
            Self::BigBold => c"Monochrome Bold",
            Self::SplitTech => c"Left Calendar",
            Self::RightCalendar => c"Right Calendar",
            Self::ModernAnalog => c"Modern Round",
            Self::ModernSquare => c"Modern Square",
            Self::Segment => c"Segment",
        }
    }
}

/// How the playing media looks (Media page). `Classic` is the title / artist text of earlier versions; Compact Bar
/// and Ultra Minimal (v0.8.0) were removed in v0.9.0. Centered Studio is the default since v1.0.0.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
enum ConfigMediaStyle {
    Classic,
    #[serde(alias = "CompactBar", alias = "UltraMinimal")]
    ModernCard,
    #[default]
    CenteredStudio,
}
impl ConfigMediaStyle {
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    const ALL: [ConfigMediaStyle; 3] = [Self::Classic, Self::ModernCard, Self::CenteredStudio];
    fn to_draw(self) -> Option<gxoled_draw::media::MediaStyle> {
        use gxoled_draw::media::MediaStyle;
        Some(match self {
            Self::Classic => return None,
            Self::ModernCard => MediaStyle::ModernCard,
            Self::CenteredStudio => MediaStyle::CenteredStudio,
        })
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
enum ConfigLanguage { #[default] English, Turkish }

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
enum ConfigTheme { Light, #[default] Dark, Black, Arctic, Crimson, Violet, Sand }

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
enum MediaMode { ClockAndMedia, #[default] MediaOnly }

/// Where the audio visualizer listens (Media page, v1.1.0).
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
enum ConfigAudioSource {
    /// The output that plays: the helper starts on the default output and follows the sound to another one (pull
    /// request #2 by fraustiz).
    #[default]
    Automatic,
    /// The output the user chose (`audio_output_id`; none: the default output of Windows), never another one.
    Manual,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
enum ConfigUiMode {
    #[default]
    Tray,
    Window,
    Hybrid,
}

/// Version shown in labels and window captions.
fn display_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The animations of the embedded Go helper: SteelClock's effects, GxOled's own (`gxeffects`), and `Custom` for any
/// profile the user made or imported. Names of animations that were removed are read as "none" (see
/// `lenient_animation`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum GoAnimation {
    Matrix,
    Hyperspace,
    StarWars,
    GameOfLife,
    HackerCode,
    Fire,
    Snowfall,
    Pong,
    Bounce,
    Fireworks,
    Snake,
    Breakout,
    Blocks,
    Plasma,
    Wireframe,
    Rain,
    LavaLamp,
    Maze,
    Aquarium,
    /// A profile file of the user's (any first widget the helper allows).
    Custom,
}
impl GoAnimation {
    /// Every built-in, in the order of the Animations list.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    const BUILTIN: [GoAnimation; 19] = [
        Self::Matrix,
        Self::Hyperspace,
        Self::StarWars,
        Self::GameOfLife,
        Self::HackerCode,
        Self::Fire,
        Self::Snowfall,
        Self::Pong,
        Self::Bounce,
        Self::Fireworks,
        Self::Snake,
        Self::Breakout,
        Self::Blocks,
        Self::Plasma,
        Self::Wireframe,
        Self::Rain,
        Self::LavaLamp,
        Self::Maze,
        Self::Aquarium,
    ];
    /// The helper's name for it (`--animation`).
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    fn arg(self) -> &'static str {
        match self {
            Self::Matrix => "matrix",
            Self::Hyperspace => "hyperspace",
            Self::StarWars => "starwars",
            Self::GameOfLife => "life",
            Self::HackerCode => "hacker",
            Self::Fire => "fire",
            Self::Snowfall => "snow",
            Self::Pong => "pong",
            Self::Bounce => "bounce",
            Self::Fireworks => "fireworks",
            Self::Snake => "snake",
            Self::Breakout => "breakout",
            Self::Blocks => "blocks",
            Self::Plasma => "plasma",
            Self::Wireframe => "wireframe",
            Self::Rain => "rain",
            Self::LavaLamp => "lava",
            Self::Maze => "maze",
            Self::Aquarium => "aquarium",
            Self::Custom => "custom",
        }
    }
    /// (English, Turkish) name.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Matrix => ("Matrix Rain", "Matrix Yağmuru"),
            Self::Hyperspace => ("Hyperspace", "Hiperuzay"),
            Self::StarWars => ("Star Wars Intro", "Star Wars Girişi"),
            Self::GameOfLife => ("Game of Life", "Hayat Oyunu"),
            Self::HackerCode => ("Hacker Code", "Hacker Kodu"),
            Self::Fire => ("Fire", "Ateş"),
            Self::Snowfall => ("Snowfall", "Kar Yağışı"),
            Self::Pong => ("Pong", "Pong"),
            Self::Bounce => ("Bounce", "Seken Logo"),
            Self::Fireworks => ("Fireworks", "Havai Fişek"),
            Self::Snake => ("Snake", "Yılan"),
            Self::Breakout => ("Breakout", "Tuğla Kırma"),
            Self::Blocks => ("Falling Blocks", "Düşen Bloklar"),
            Self::Plasma => ("Plasma", "Plazma"),
            Self::Wireframe => ("3D Wireframe", "3B Tel Kafes"),
            Self::Rain => ("Rain", "Yağmur"),
            Self::LavaLamp => ("Lava Lamp", "Lav Lambası"),
            Self::Maze => ("Maze", "Labirent"),
            Self::Aquarium => ("Aquarium", "Akvaryum"),
            Self::Custom => ("Custom profile", "Özel profil"),
        }
    }
}

/// Reads `go_animation` so that the name of an animation a later version removed (the v0.8.0 presets such as "Cpu"
/// or "SegmentClock") means "no animation" instead of making the whole settings file unreadable.
fn lenient_animation<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<GoAnimation>, D::Error> {
    use serde::de::{IntoDeserializer, value::Error};
    let name = Option::<String>::deserialize(d)?;
    Ok(name.and_then(|n| GoAnimation::deserialize(IntoDeserializer::<Error>::into_deserializer(n.as_str())).ok()))
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq)]
enum ConfigShiftMode {
    Off,
    Low,
    #[default]
    High,
}
impl ConfigShiftMode {
    fn to_api(self) -> ShiftMode {
        match self {
            ConfigShiftMode::Off => ShiftMode::Off,
            ConfigShiftMode::Low => ShiftMode::Low,
            ConfigShiftMode::High => ShiftMode::High,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClockBurnInMode {
    Off,
    Wide,
    NoOverlap,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq)]
enum ConfigQuitMode {
    #[default]
    Screensaver,
    StockUi,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
enum StatusNotifyMode {
    Off,
    #[default]
    Notify,
    Always,
    WhenConnected,
    WhenDisconnected,
}

#[derive(Serialize, Deserialize, Default)]
struct ConfigFont {
    path: PathBuf,
    size: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Config {
    font: Option<ConfigFont>,
    time_mode: ConfigTimeMode,
    clock_style: ConfigClockStyle,
    ui_mode: ConfigUiMode,
    // (`ui_style`, Modern / Classic settings window, was removed in v1.1.0 with the classic window; an old key is
    // ignored.)
    language: ConfigLanguage,
    theme: ConfigTheme,
    #[serde(deserialize_with = "lenient_animation")]
    go_animation: Option<GoAnimation>,
    // Filename only: a user-created 128x64 profile in profiles/custom.
    go_profile_filename: Option<String>,
    show_media: bool,
    media_mode: MediaMode,
    // v0.8.0: how the media looks.
    media_style: ConfigMediaStyle,
    idle_timeout: bool,
    oled_shift: ConfigShiftMode,
    status_notify: StatusNotifyMode,
    // The battery indicator over every screen (`battery.rs`), and how long a change shows it in `OnChange` (seconds;
    // one of `battery::SHOW_FOR_CHOICES`).
    battery_overlay: battery::BatteryOverlayMode,
    battery_overlay_secs: u8,
    quit_mode: ConfigQuitMode,
    // `clock_shift` is kept for compatibility with existing config files.
    // When true without `clock_shift_no_overlap`, it selects the wider movement mode.
    clock_shift: bool,
    clock_shift_no_overlap: bool,
    // Last brightness level selected from the UI. `None` means the app has not changed it.
    screen_brightness: Option<u8>,
    #[cfg(target_os = "windows")]
    startup: bool,
    // Remember the last selected animation and whether it was playing.
    animation_path: Option<PathBuf>,
    animation_playing: bool,
    // How the GIF is placed, toned and dithered (GIF Studio).
    animation_settings: gxoled_studio::Settings,
    // How long the base station's own volume screen stays up after the knob stops (ms; one of
    // `VOLUME_OSD_HOLD_CHOICES_MS`).
    volume_osd_hold_ms: u32,
    // v0.7.0: spectrum of the sound that plays, shown while media plays (Media page).
    audio_visualizer: bool,
    // v1.1.0: where the visualizer listens; for `Manual` the chosen output's endpoint ID (`None`: the default output
    // of Windows) and the name it had when it was chosen (shown while it is not connected).
    audio_source: ConfigAudioSource,
    audio_output_id: Option<String>,
    audio_output_name: Option<String>,
    // v0.7.0: the widget that owns the OLED (Widgets page); `None` = none runs.
    widget: Option<widgets::WidgetKind>,
    screen_mirror: widgets::ScreenMirrorSettings,
    webcam_mirror: widgets::WebcamSettings,
    // v0.8.0: System Monitor and Calculator widgets.
    monitor: widgets::MonitorSettings,
    calculator: widgets::CalculatorSettings,
    // v0.7.0: when GxOled last ran (Unix seconds, refreshed hourly). After a long break the GIF plays again.
    last_seen: Option<i64>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            font: None,
            time_mode: ConfigTimeMode::default(),
            clock_style: ConfigClockStyle::default(),
            ui_mode: ConfigUiMode::default(),
            language: ConfigLanguage::default(),
            theme: ConfigTheme::default(),
            go_animation: None,
            go_profile_filename: None,
            show_media: true,
            media_mode: MediaMode::default(),
            media_style: ConfigMediaStyle::default(),
            idle_timeout: true,
            oled_shift: ConfigShiftMode::default(),
            status_notify: StatusNotifyMode::default(),
            battery_overlay: battery::BatteryOverlayMode::default(),
            battery_overlay_secs: battery::DEFAULT_SHOW_FOR_SECS,
            quit_mode: ConfigQuitMode::default(),
            clock_shift: false,
            clock_shift_no_overlap: false,
            screen_brightness: None,
            #[cfg(target_os = "windows")]
            startup: false,
            animation_path: None,
            animation_playing: false,
            animation_settings: gxoled_studio::Settings::default(),
            volume_osd_hold_ms: DEFAULT_VOLUME_OSD_HOLD_MS,
            audio_visualizer: true,
            audio_source: ConfigAudioSource::default(),
            audio_output_id: None,
            audio_output_name: None,
            widget: None,
            screen_mirror: widgets::ScreenMirrorSettings::default(),
            webcam_mirror: widgets::WebcamSettings::default(),
            monitor: widgets::MonitorSettings::default(),
            calculator: widgets::CalculatorSettings::default(),
            last_seen: None,
        }
    }
}
impl Config {
    fn clock_burn_in_mode(&self) -> ClockBurnInMode {
        if self.clock_shift_no_overlap {
            ClockBurnInMode::NoOverlap
        } else if self.clock_shift {
            ClockBurnInMode::Wide
        } else {
            ClockBurnInMode::Off
        }
    }

    fn path() -> anyhow::Result<PathBuf> {
        let dirs = directories::BaseDirs::new()
            .ok_or_else(|| anyhow::anyhow!("Could not determine the user configuration directory"))?;
        Ok(dirs.config_dir().join("GxOled").join("config.toml"))
    }

    // One-time migration path for settings created by the upstream-branded desktop app.
    // Keep reading this legacy file so renaming the application doesn't reset user settings.
    fn legacy_path() -> anyhow::Result<PathBuf> {
        let dirs = directories::BaseDirs::new()
            .ok_or_else(|| anyhow::anyhow!("Could not determine the user configuration directory"))?;
        Ok(dirs.config_dir().join("ggoled_app.toml"))
    }

    fn parse_config(text: &str) -> Option<Config> {
        let mut conf = toml::from_str::<Config>(text).ok()?;
        // Ignore invalid manual edits rather than issuing unsupported hardware commands.
        if conf.screen_brightness.is_some_and(|value| !(1..=10).contains(&value)) {
            conf.screen_brightness = None;
        }
        conf.volume_osd_hold_ms = normalize_volume_osd_hold_ms(conf.volume_osd_hold_ms);
        conf.battery_overlay_secs = battery::normalize_show_for(conf.battery_overlay_secs);
        // An endpoint ID or a name that cannot be one (a hand-edited file) is dropped: the ID goes to the helper.
        let plausible = |text: &String, max: usize| !text.is_empty() && text.len() <= max && !text.chars().any(char::is_control);
        conf.audio_output_id = conf.audio_output_id.filter(|id| plausible(id, 512));
        conf.audio_output_name = conf.audio_output_name.filter(|name| plausible(name, 256) && conf.audio_output_id.is_some());
        conf.animation_settings = conf.animation_settings.clamped();
        conf.screen_mirror = conf.screen_mirror.clamped();
        conf.webcam_mirror = conf.webcam_mirror.clamped();
        // One owner of the OLED: a widget wins over a Go animation and a GIF left in a hand-edited file.
        if conf.widget.is_some() {
            conf.go_animation = None;
            conf.go_profile_filename = None;
            conf.animation_playing = false;
        }
        // Old versions stored ClockAndMedia. Migrate that broken layout to the
        // exclusive media screen while keeping the legacy enum variant readable.
        conf.media_mode = MediaMode::MediaOnly;
        Some(conf)
    }

    /// Save through a temporary file so an interrupted write does not truncate the user's
    /// existing settings file.
    pub fn save(&self) -> anyhow::Result<()> {
        self.save_to(&Self::path()?)
    }

    fn save_to(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string(self)?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or("config.toml");
        let temp_path = path.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nonce));

        let result = (|| -> anyhow::Result<()> {
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp_path)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&temp_path, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temp_path);
        }
        result
    }

    /// No settings file yet (neither GxOled's nor the upstream-branded app's): GxOled has never run here.
    fn is_first_launch() -> bool {
        let exists = |p: anyhow::Result<PathBuf>| p.map(|p| p.exists()).unwrap_or(true);
        !exists(Self::path()) && !exists(Self::legacy_path())
    }

    pub fn load() -> Config {
        match Self::path() {
            Ok(path) => Self::load_from(&path, Self::legacy_path().ok().as_deref()),
            Err(_) => Config::default(),
        }
    }

    /// Read the settings file at `path`. `legacy` is the file of the upstream-branded app, migrated on the very
    /// first launch only (when there is no settings file yet). A file that exists but cannot be read as settings
    /// (a typo in a hand edit, a half-written file) is never replaced by the legacy one, and is kept as
    /// `config.toml.bad` before the next save writes fresh settings over it.
    fn load_from(path: &Path, legacy: Option<&Path>) -> Config {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                if let Some(config) = Self::parse_config(&text) {
                    return config;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // First launch of GxOled: migrate the previous configuration file into the new product-specific
                // directory. The old file is left untouched as a backup; future saves go only to the new location.
                if let Some(legacy) = legacy {
                    if let Ok(text) = std::fs::read_to_string(legacy) {
                        if let Some(config) = Self::parse_config(&text) {
                            if let Err(error) = config.save_to(path) {
                                eprintln!("Could not migrate legacy GxOled settings: {error}");
                            }
                            return config;
                        }
                    }
                }
                return Config::default();
            }
            Err(_) => {}
        }
        let backup = path.with_extension("toml.bad");
        if let Err(error) = std::fs::copy(path, &backup) {
            eprintln!("Could not keep a copy of the unreadable settings file: {error}");
        }
        Config::default()
    }
}

/// Switch "Start with Windows" and show what Windows reports afterwards (tray check and settings windows).
#[cfg(target_os = "windows")]
fn change_startup(config: &mut Config, wanted: bool, check: *mut sdl::SDL_TrayEntry) {
    match startup::set(wanted) {
        Ok(now) => config.startup = now,
        Err(error) => {
            config.startup = startup::enabled().unwrap_or(config.startup);
            MessageDialog::new()
                .set_level(MessageLevel::Error)
                .set_title("GxOled")
                .set_description(&format!(
                    "{}\n\n{error}",
                    say(config, "Could not change the Windows startup setting.", "Windows başlangıç ayarı değiştirilemedi.")
                ))
                .show();
        }
    }
    unsafe { sdl::SDL_SetTrayEntryChecked(check, config.startup) };
    // The switch of the settings window shows the real state in every case (also when the change failed).
    settings_ui::sync(config);
}

/// Read the startup state again (it can change outside GxOled, in Task Manager). `true` if it changed.
#[cfg(target_os = "windows")]
fn refresh_startup(config: &mut Config, check: *mut sdl::SDL_TrayEntry) -> bool {
    match startup::enabled() {
        Ok(now) if now != config.startup => {
            config.startup = now;
            unsafe { sdl::SDL_SetTrayEntryChecked(check, now) };
            true
        }
        _ => false,
    }
}

/// The sample GIF that comes with GxOled (GIF Studio's "space cat").
const SAMPLE_GIF: &[u8] = include_bytes!("../assets/sample-space-cat.gif");
const SAMPLE_GIF_NAME: &str = "GxOled sample - space cat.gif";
/// After this long without GxOled running, the GIF plays again on its own (as on the very first start).
const LONG_BREAK_SECS: i64 = 7 * 24 * 60 * 60;

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Copy the sample GIF next to the settings (once) and return its path.
fn install_sample_gif() -> Option<PathBuf> {
    let dir = directories::BaseDirs::new()?.config_dir().join("GxOled").join("samples");
    install_sample_gif_in(&dir)
}

fn install_sample_gif_in(dir: &Path) -> Option<PathBuf> {
    let path = dir.join(SAMPLE_GIF_NAME);
    if std::fs::metadata(&path).map(|m| m.len() as usize != SAMPLE_GIF.len()).unwrap_or(true) {
        std::fs::create_dir_all(dir).ok()?;
        std::fs::write(&path, SAMPLE_GIF).ok()?;
    }
    Some(path)
}

/// GIF Studio's sample and the welcome playback (v0.7.0).
/// * Without a GIF of the user's, the sample GIF is put in GIF Studio, with the picture set to "Cover".
/// * On the very first start, and after `LONG_BREAK_SECS` without GxOled, the GIF plays on the OLED by itself -
///   unless an animation or a widget was chosen, which is never overruled.
/// * `last_seen` remembers when GxOled last ran (refreshed hourly while it runs).
fn welcome_gif(config: &mut Config, first_launch: bool, now: i64) {
    welcome_gif_with(config, first_launch, now, install_sample_gif);
    save_config(config);
}

/// How the sample GIF is shown: "Cover" (it fills the screen), everything else default.
fn sample_settings() -> gxoled_studio::Settings {
    gxoled_studio::Settings { fit: gxoled_studio::Fit::Cover, ..gxoled_studio::Settings::default() }
}

fn welcome_gif_with(config: &mut Config, first_launch: bool, now: i64, install: impl FnOnce() -> Option<PathBuf>) {
    let long_break = config.last_seen.is_some_and(|seen| now - seen >= LONG_BREAK_SECS);
    if config.animation_path.is_none() {
        if let Some(path) = install() {
            config.animation_path = Some(path);
            config.animation_settings = sample_settings();
        }
    }
    if (first_launch || long_break) && config.go_animation.is_none() && config.widget.is_none() && config.animation_path.is_some() {
        config.animation_playing = true;
    }
    config.last_seen = Some(now);
}

fn save_config(config: &Config) {
    if let Err(error) = config.save() {
        MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title("GxOled settings")
            .set_description(&format!("Could not save settings: {error}"))
            .show();
    }
}

struct Icon {
    _pixels: Vec<u8>,
    surf: *mut sdl::SDL_Surface,
}
impl Icon {
    fn load(buf: &[u8]) -> Self {
        let picture = image::load_from_memory(buf).unwrap();
        // The tray pictures are drawn on exactly 32 x 32 whole pixels; resampling would only blur them.
        let picture = if picture.width() == 32 && picture.height() == 32 {
            picture
        } else {
            picture.resize(32, 32, image::imageops::FilterType::Lanczos3)
        };
        let pixels = picture.to_rgba8().into_vec();
        let surf = unsafe {
            sdl::SDL_CreateSurfaceFrom(
                32,
                32,
                sdl::SDL_PixelFormat::RGBA32,
                pixels.as_ptr() as *mut c_void,
                32 * 4,
            )
        };
        assert!(!surf.is_null());
        Self { _pixels: pixels, surf }
    }
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe { sdl::SDL_DestroySurface(self.surf) };
    }
}

fn menu_check(menu: *mut sdl::SDL_TrayMenu, title: &'static CStr, checked: bool) -> *mut sdl::SDL_TrayEntry {
    let checked = if checked {
        sdl::SDL_TRAYENTRY_CHECKED
    } else {
        sdl::SDL_TrayEntryFlags(0)
    };
    unsafe { sdl::SDL_InsertTrayEntryAt(menu, -1, title.as_ptr(), sdl::SDL_TRAYENTRY_CHECKBOX | checked) }
}

extern "C" fn c_menu_callback(userdata: *mut c_void, _entry: *mut sdl::SDL_TrayEntry) {
    #[allow(clippy::borrowed_box)] // needs to be boxed
    let f: &Box<dyn Fn()> = unsafe { &*(userdata as *mut Box<dyn Fn()>) };
    f();
}

fn menu_callback(entry: *mut sdl::SDL_TrayEntry, f: impl Fn()) {
    let f: Box<Box<dyn Fn()>> = Box::new(Box::new(f));
    let f = Box::leak(f) as *mut Box<dyn Fn()> as *mut c_void;
    unsafe { sdl::SDL_SetTrayEntryCallback(entry, Some(c_menu_callback), f) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ClockRect {
    x: isize,
    y: isize,
    w: usize,
    h: usize,
}

impl ClockRect {
    fn overlaps(self, other: ClockRect) -> bool {
        self.x < other.x + other.w as isize
            && other.x < self.x + self.w as isize
            && self.y < other.y + other.h as isize
            && other.y < self.y + self.h as isize
    }

    fn separated_from(self, other: ClockRect, margin: isize) -> bool {
        self.clearance(other) >= margin
    }

    /// The free space between the two rectangles along the axis where they are furthest apart (negative when
    /// they overlap on both axes: how deep they reach into each other). `separated_from(m)` is `clearance >= m`.
    fn clearance(self, other: ClockRect) -> isize {
        let across_x = (self.x - (other.x + other.w as isize)).max(other.x - (self.x + self.w as isize));
        let across_y = (self.y - (other.y + other.h as isize)).max(other.y - (self.y + self.h as isize));
        across_x.max(across_y)
    }
}

/// From `grid`, the positions whose clock is clearest of the `previous` one (all of them when several tie).
fn clearest_of_previous(grid: Vec<ClockPosition>, previous: ClockRect) -> Vec<ClockPosition> {
    let best = grid.iter().map(|p| p.rect.clearance(previous)).max();
    match best {
        Some(best) => grid.into_iter().filter(|p| p.rect.clearance(previous) == best).collect(),
        None => grid,
    }
}

#[derive(Clone, Copy)]
struct ClockPosition {
    x: isize,
    y: isize,
    rect: ClockRect,
}

/// The OLED's size; the studio renders for this until a device reports another one.
const SCREEN_DIMS: (usize, usize) = (128, 64);

/// The animation helper is given up after this many quick stops (or failed starts) in a row.
#[cfg(target_os = "windows")]
const GO_MAX_FAILURES: u32 = 3;
/// A helper that ran at least this long before it stopped did not fail "right away".
#[cfg(target_os = "windows")]
const GO_STABLE_AFTER: Duration = Duration::from_secs(10);
/// A running source that has not sent a frame for this long is treated as stopped (every source sends at least one
/// frame a second: the slowest profile refresh is 1000 ms, the camera 15 pictures a second).
#[cfg(target_os = "windows")]
const SOURCE_SILENCE: Duration = Duration::from_secs(10);

/// Tooltip of the tray icon. While no base station is connected the icon is red; this says why.
fn set_tray_tooltip(tray: *mut sdl::SDL_Tray, language: ConfigLanguage, connected: bool) {
    let text = match (connected, language == ConfigLanguage::Turkish) {
        (true, _) => "GxOled Advanced",
        (false, false) => "GxOled - no base station (DAC) connected",
        (false, true) => "GxOled - DAC / baz istasyonu bağlı değil",
    };
    if let Ok(text) = std::ffi::CString::new(text) {
        // SDL copies the text.
        unsafe { sdl::SDL_SetTrayTooltip(tray, text.as_ptr()) };
    }
}

/// `Instant::now()` minus `back`, or just now when the clock has not been running that long. (`now - back`
/// panics when it would reach before the start of the clock, e.g. shortly after the PC was switched on.)
fn ago(back: Duration) -> Instant {
    let now = Instant::now();
    now.checked_sub(back).unwrap_or(now)
}

/// How long the main loop rests between two passes. It runs fast (10 ms) while something needs it: a settings
/// window that has to answer the mouse, a GIF re-render that is due. Otherwise it wakes every 50 ms, or at the next
/// full second at the latest (the OLED clock changes then), so a tray application that nobody looks at does not
/// wake 100 times a second. Animations and widgets do not need it since v1.0.0: the render thread takes their
/// frames itself (`DrawLayer::Live`), the loop only watches that they keep coming.
fn loop_pause(busy: bool, subsec_millis: u32) -> Duration {
    const BUSY_MS: u64 = 10;
    const IDLE_MS: u64 = 50;
    if busy {
        return Duration::from_millis(BUSY_MS);
    }
    // +1 ms so the second has really changed when the loop wakes up.
    let to_next_second = (1001u64).saturating_sub(u64::from(subsec_millis.min(999))).max(1);
    Duration::from_millis(IDLE_MS.min(to_next_second))
}

/// Ask Windows to take the pages this process does not need right now out of its working set. They are not freed
/// or lost: whatever is touched again is faulted back in, so it costs nothing but a moment. It makes the
/// application's "Memory" figure in the Task Manager show what it really needs while it sits in the tray.
#[cfg(target_os = "windows")]
fn trim_working_set() {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    // (SIZE_T)-1 for both limits is the documented way to empty the working set.
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

/// Every frame of the animation that plays, ready for the draw thread.
fn studio_frames(studio: &mut gxoled_studio::Studio) -> Vec<gxoled_draw::Frame> {
    studio
        .render_all()
        .into_iter()
        .map(|(bitmap, ms)| gxoled_draw::Frame { bitmap, delay: Some(Duration::from_millis(ms as u64)) })
        .collect()
}

/// The GIF being edited / played. It is decoded on demand and dropped again soon after it was last used, so a GIF
/// that is neither being edited nor being (re)rendered does not keep its decoded frames (easily tens of megabytes)
/// in memory. The frames that play on the OLED are only 1 kB each and live in the render thread.
struct StudioSlot {
    studio: Option<gxoled_studio::Studio>,
    /// A file that failed to load; not retried until the configured path changes.
    failed: Option<PathBuf>,
    last_used: Instant,
}

impl StudioSlot {
    const IDLE_RELEASE: Duration = Duration::from_secs(10);

    fn new() -> Self {
        Self { studio: None, failed: None, last_used: Instant::now() }
    }

    /// The studio for the configured GIF, loading it if needed. `None` when no GIF is configured or it cannot be read.
    fn get(&mut self, config: &Config, dims: (usize, usize)) -> Option<&mut gxoled_studio::Studio> {
        self.last_used = Instant::now();
        let Some(want) = config.animation_path.as_deref() else {
            self.studio = None;
            return None;
        };
        if self.studio.as_ref().is_some_and(|s| s.path() == want) {
            let studio = self.studio.as_mut()?;
            studio.set_target(dims);
            return Some(studio);
        }
        self.studio = None;
        if self.failed.as_deref() == Some(want) {
            return None;
        }
        match gxoled_studio::Studio::open(want.to_owned(), config.animation_settings, dims) {
            Ok(studio) => {
                self.studio = Some(studio);
                self.studio.as_mut()
            }
            Err(error) => {
                eprintln!("GxOled GIF Studio could not open {}: {error}", want.display());
                self.failed = Some(want.to_owned());
                None
            }
        }
    }

    fn set(&mut self, studio: gxoled_studio::Studio) {
        self.failed = None;
        self.last_used = Instant::now();
        self.studio = Some(studio);
    }

    /// Keep the decoded GIF for another while without using it (the editor page is open but nothing changes).
    #[cfg(target_os = "windows")]
    fn touch(&mut self) {
        self.last_used = Instant::now();
    }

    /// Forget that the configured file failed to load, so the next `get` tries it again (an explicit Start).
    fn retry(&mut self) {
        self.failed = None;
    }

    /// Drop the decoded GIF now. `true` if there was one.
    fn release(&mut self) -> bool {
        self.studio.take().is_some()
    }

    /// Drop the decoded GIF when it has not been used for a while. `true` if that freed it.
    fn release_if_idle(&mut self) -> bool {
        self.studio.is_some() && self.last_used.elapsed() >= Self::IDLE_RELEASE && self.release()
    }
}

/// English or Turkish text, following the configured language.
fn say<'a>(config: &Config, en: &'a str, tr: &'a str) -> &'a str {
    if config.language == ConfigLanguage::Turkish { tr } else { en }
}

/// State of the GIF Studio page in the modern settings window (what has to be pushed into it).
#[cfg(target_os = "windows")]
struct StudioUi {
    dirty: bool,
    status: Option<(String, bool)>,
    was_visible: bool,
    /// Position of the previews; paused by the button and while the page is out of sight.
    clock: gxoled_studio::PreviewClock,
    last_pushed: Option<(usize, u64)>,
    /// Bumped on every settings change so the preview is redrawn even if the frame index stays the same.
    generation: u64,
    /// The playback plan of `generation` (it only changes with the settings) and the length of one pass.
    plan: Vec<gxoled_studio::plan::Step>,
    plan_total_ms: u64,
    plan_generation: Option<u64>,
}

#[cfg(target_os = "windows")]
impl StudioUi {
    fn new() -> Self {
        Self {
            dirty: true,
            status: None,
            was_visible: false,
            clock: gxoled_studio::PreviewClock::started(Instant::now()),
            last_pushed: None,
            generation: 0,
            plan: Vec::new(),
            plan_total_ms: 0,
            plan_generation: None,
        }
    }

    /// A different GIF was opened: its previews start playing again.
    fn new_gif(&mut self) {
        self.clock.restart(Instant::now());
        self.changed();
    }

    /// The sample was put back by "Remove": it waits at its first frame instead of playing.
    fn sample_back(&mut self) {
        self.clock.restart_paused();
        self.changed();
    }

    /// The play / pause button.
    fn toggle_preview(&mut self) {
        self.clock.toggle(Instant::now());
        self.dirty = true; // the button's caption follows
    }

    fn changed(&mut self) {
        self.dirty = true;
        self.generation += 1;
        self.status = None;
    }

    fn say(&mut self, text: String, ok: bool) {
        self.status = Some((text, ok));
        self.dirty = true;
    }
}

/// Keeps the GIF Studio page current: pushes its controls when they changed and animates the two previews.
#[cfg(target_os = "windows")]
fn studio_ui_tick(st: &mut StudioUi, slot: &mut StudioSlot, config: &Config, dims: (usize, usize)) {
    let now = Instant::now();
    if !settings_ui::studio_page_visible() {
        if st.was_visible {
            // Window closed or another page selected: the clock stops, nothing is rendered for the previews.
            st.was_visible = false;
            st.clock.suspend(now);
        }
        return;
    }
    if !st.was_visible {
        st.was_visible = true;
        st.dirty = true;
        st.clock.resume(now);
        st.last_pushed = None;
    }
    // A paused preview that has not changed has nothing to do; the decoded GIF is only kept for the sliders.
    if !st.clock.playing() && !st.dirty && st.last_pushed.is_some() {
        slot.touch();
        return;
    }
    let lang = if config.language == ConfigLanguage::Turkish { gxoled_ui::model::Lang::Tr } else { gxoled_ui::model::Lang::En };
    let status = st.status.clone();
    let status = status.as_ref().map(|(t, ok)| (t.as_str(), *ok));
    let Some(studio) = slot.get(config, dims) else {
        if st.dirty {
            let model = gxoled_ui::model::StudioModel {
                status: status.map(|(t, _)| t.to_owned()).unwrap_or_default(),
                status_ok: status.is_none_or(|(_, ok)| ok),
                ..Default::default()
            };
            settings_ui::set_studio_state(model);
            st.dirty = false;
        }
        return;
    };
    if st.dirty {
        let mut model = gxoled_ui::studio_bind::model(studio, lang, status);
        model.playing = st.clock.playing();
        settings_ui::set_studio_state(model);
        st.dirty = false;
        st.last_pushed = None;
    }
    if st.plan_generation != Some(st.generation) {
        st.plan = studio.plan();
        st.plan_total_ms = st.plan.iter().map(|s| s.delay_ms as u64).sum();
        st.plan_generation = Some(st.generation);
    }
    let mut elapsed = st.clock.elapsed_ms(now);
    if !studio.settings().looping && elapsed >= st.plan_total_ms + 1000 {
        st.clock.rewind(now); // a play-once GIF replays in the preview after a short hold
        elapsed = 0;
    }
    let Some(step) = gxoled_studio::Studio::step_at(&st.plan, elapsed, studio.settings().looping) else { return };
    let index = st.plan[step].index;
    if st.last_pushed == Some((index, st.generation)) {
        return;
    }
    st.last_pushed = Some((index, st.generation));
    if let Some(mono) = studio.frame(index) {
        let thumb = studio
            .source()
            .thumbnail(index, 256, 128)
            .map(|(w, h, rgba)| gxoled_ui::model::Image { w, h, rgba });
        settings_ui::set_studio_preview(thumb, &mono);
    }
}

#[cfg(target_os = "windows")]
enum ProjectDialog {
    Open,
    Save,
    Export,
}

/// Open / save dialogs run on their own thread (like the GIF picker) and report back with a `MenuEvent`.
#[cfg(target_os = "windows")]
fn start_project_dialog(tx: &mpsc::Sender<MenuEvent>, kind: ProjectDialog, default_name: String, title: String) {
    let tx = tx.clone();
    let _ = std::thread::Builder::new().name("gxoled-studio-dialog".to_owned()).spawn(move || {
        let dialog = rfd::FileDialog::new().set_title(&title);
        let event = match kind {
            ProjectDialog::Open => dialog
                .add_filter("GxOled GIF project", &["json"])
                .pick_file()
                .map(MenuEvent::StudioProjectChosen),
            ProjectDialog::Save => dialog
                .add_filter("GxOled GIF project", &["json"])
                .set_file_name(&default_name)
                .save_file()
                .map(|p| MenuEvent::StudioSaveTo(with_suffix(p, "json", ".gxgif.json"))),
            ProjectDialog::Export => dialog
                .add_filter("GIF animation", &["gif"])
                .set_file_name(&default_name)
                .save_file()
                .map(|p| MenuEvent::StudioExportTo(with_suffix(p, "gif", ".gif"))),
        };
        if let Some(event) = event {
            let _ = tx.send(event);
        }
    });
}

/// `path` with `suffix` appended when it does not already carry the extension `ext`.
#[cfg(target_os = "windows")]
fn with_suffix(path: PathBuf, ext: &str, suffix: &str) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Preview of the configured GIF while no device frame exists: it plays from the studio's frames, centred on a
/// blank screen.
#[cfg(target_os = "windows")]
fn gif_preview_screen(
    slot: &mut Option<(PathBuf, Option<gxoled_draw::GifPreview>)>,
    studio: &mut StudioSlot,
    config: &Config,
    width: usize,
    height: usize,
) -> Bitmap {
    let Some(path) = config.animation_path.as_deref() else { return Bitmap::new(width, height, false) };
    if slot.as_ref().is_none_or(|(loaded, _)| loaded != path) {
        let frames = studio.get(config, (width, height)).map(studio_frames);
        *slot = Some((path.to_owned(), frames.and_then(gxoled_draw::GifPreview::new)));
    }
    match slot.as_mut().and_then(|(_, gif)| gif.as_mut()) {
        Some(gif) => gif.screen(Instant::now(), width, height),
        None => Bitmap::new(width, height, false),
    }
}

fn clock_layout(
    dev: &DrawDevice,
    text: &str,
    media_visible: bool,
    style: ConfigClockStyle,
) -> (isize, isize, usize, usize, usize, usize) {
    let (screen_w, screen_h) = dev.dimensions();
    match style {
        ConfigClockStyle::AnalogRound | ConfigClockStyle::AnalogSquare => {
            let size = if media_visible { 32 } else { 54 };
            let base_x = (screen_w as isize - size as isize) / 2;
            let base_y = if media_visible { 4 } else { (screen_h as isize - size as isize) / 2 };
            (base_x, base_y, size, size, screen_w, screen_h)
        }
        ConfigClockStyle::CasioF91W => (0, 0, 128, 64, screen_w, screen_h),
        ConfigClockStyle::CleanDigital
        | ConfigClockStyle::BigBold
        | ConfigClockStyle::SplitTech
        | ConfigClockStyle::RightCalendar
        | ConfigClockStyle::ModernAnalog
        | ConfigClockStyle::ModernSquare
        | ConfigClockStyle::Segment => {
            let h = style.design().map(gxoled_draw::designs::height).unwrap_or(screen_h);
            (0, (screen_h as isize - h as isize) / 2, screen_w, h, screen_w, screen_h)
        }
        ConfigClockStyle::DigitalOriginal | ConfigClockStyle::DigitalBold => {
            let size = if style == ConfigClockStyle::DigitalBold {
                dev.text_size() * if media_visible {0.94} else {1.48}
            } else {dev.text_size() * if media_visible {0.80} else {1.0}};
            let bitmap = dev.render_lines_at_size(text, size).into_iter().next().unwrap();
            let bitmap_w = bitmap.w + if style == ConfigClockStyle::DigitalBold { 1 } else { 0 };
            let line_height = dev.font_line_height_at_size(size);
            let base_x = (screen_w as isize - bitmap_w.min(screen_w) as isize) / 2;
            let base_y = if media_visible { 4 } else { (screen_h as isize - line_height as isize) / 2 };
            (base_x, base_y, bitmap_w, bitmap.h, screen_w, screen_h)
        }
    }
}

fn make_clock_position(
    x: isize,
    y: isize,
    bitmap_w: usize,
    bitmap_h: usize,
    screen_w: usize,
) -> ClockPosition {
    let (visible_x, visible_w) = if bitmap_w >= screen_w {
        (0, screen_w)
    } else {
        (x, bitmap_w)
    };
    ClockPosition {
        x,
        y,
        rect: ClockRect {
            x: visible_x,
            y,
            w: visible_w,
            h: bitmap_h,
        },
    }
}

fn grid_values(maximum: isize, step: usize) -> Vec<isize> {
    if maximum <= 0 {
        return vec![0];
    }
    let mut values: Vec<isize> = (0..=maximum as usize)
        .step_by(step.max(1))
        .map(|v| v as isize)
        .collect();
    if values.last().copied() != Some(maximum) {
        values.push(maximum);
    }
    values
}

fn minute_random_index(minute_key: i64, length: usize) -> usize {
    if length <= 1 {
        return 0;
    }
    // SplitMix64: no extra RNG dependency, but the result varies irregularly by minute.
    let mut value = (minute_key as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    (value as usize) % length
}

/// The headset status icon mode that really applies. The icon is a small picture in the top-left corner: the
/// full-screen Casio clock has no room for it, and a GIF or a Go animation owns the whole screen. The battery
/// indicator draws the headset's battery in that corner: while it does (`battery_corner`), the icon waits. Every place
/// that shows or removes the icon asks this, so the tray menu, the settings window and the per-second pass agree.
fn effective_status_notify(mode: StatusNotifyMode, style: ConfigClockStyle, animation_active: bool, battery_corner: bool) -> StatusNotifyMode {
    // The v0.8.0 designs use the full width (calendar cards, dials, rules): no room for the icon either.
    if style == ConfigClockStyle::CasioF91W || style.design().is_some() || animation_active || battery_corner {
        StatusNotifyMode::Off
    } else {
        mode
    }
}

/// The battery indicator covers the status icon's corner (it shows the headset, top left).
fn battery_corner(shown: Option<gxoled_draw::battery::Batteries>) -> bool {
    shown.is_some_and(|b| b.headset.is_some())
}

fn clock_obstacles(
    dev: &DrawDevice,
    media: Option<&Media>,
    notification_visible: bool,
    _style: ConfigClockStyle,
) -> Vec<ClockRect> {
    let (screen_w, _) = dev.dimensions();
    let mut obstacles = Vec::new();
    if media.is_some() {
        // Metadata is confined to the bottom of the screen. Treat the ENTIRE
        // lower band as reserved when selecting random clock positions.
        obstacles.push(ClockRect{x:0,y:37,w:screen_w,h:27});
    }
    if notification_visible {
        obstacles.push(ClockRect{x:4,y:4,w:32,h:32});
    }
    obstacles
}

fn choose_clock_offset(
    dev: &DrawDevice,
    text: &str,
    media_visible: bool,
    mode: ClockBurnInMode,
    previous_rect: Option<ClockRect>,
    obstacles: &[ClockRect],
    minute_key: i64,
    style: ConfigClockStyle,
) -> (isize, isize) {
    let layout = clock_layout(dev, text, media_visible, style);
    clock_offset_in(layout, media_visible, mode, previous_rect, obstacles, minute_key, style)
}

/// The search of [`choose_clock_offset`] for a clock of the given `layout` (see [`clock_layout`]); it needs no
/// device, so the placement rules can be tested on their own.
fn clock_offset_in(
    layout: (isize, isize, usize, usize, usize, usize),
    media_visible: bool,
    mode: ClockBurnInMode,
    previous_rect: Option<ClockRect>,
    obstacles: &[ClockRect],
    minute_key: i64,
    style: ConfigClockStyle,
) -> (isize, isize) {
    let (base_x, base_y, bitmap_w, bitmap_h, screen_w, screen_h) = layout;
    // OLED screen shifting can displace the whole image by up to 4 px per axis.
    // Keep 4 px clear of the physical screen edges so the clock isn't clipped.
    const EDGE_GUARD: isize = 4;
    let horizontal_span = screen_w as isize - bitmap_w.min(screen_w) as isize;
    let vertical_span = screen_h as isize - bitmap_h.min(screen_h) as isize;
    let min_x = if bitmap_w >= screen_w || horizontal_span < EDGE_GUARD * 2 {
        0
    } else {
        EDGE_GUARD
    };
    let max_x = if bitmap_w >= screen_w {
        0
    } else {
        (horizontal_span - EDGE_GUARD).max(min_x)
    };
    let min_y = if bitmap_h >= screen_h || vertical_span < EDGE_GUARD * 2 {
        0
    } else {
        EDGE_GUARD
    };
    let max_y = if bitmap_h >= screen_h {
        0
    } else {
        (vertical_span - EDGE_GUARD).max(min_y)
    };
    let mut candidates = Vec::<ClockPosition>::new();

    match mode {
        ClockBurnInMode::Off => return (0, 0),
        ClockBurnInMode::Wide => {
            // Medium burn-in protection: noticeably wider than the original ±2x1 px,
            // but a little less aggressive than the previous ±24x12 px revision.
            // The strict NoOverlap mode remains responsible for disjoint clock rectangles.
            const X_DELTAS: &[isize] = &[-20, -14, -8, 0, 8, 14, 20];
            const Y_DELTAS: &[isize] = &[-10, -6, 0, 6, 10];
            for dx in X_DELTAS {
                for dy in Y_DELTAS {
                    let x = if bitmap_w >= screen_w { 0 } else { base_x + *dx };
                    let y = base_y + *dy;
                    if x < min_x || x > max_x || y < min_y || y > max_y {
                        continue;
                    }
                    let candidate = make_clock_position(x, y, bitmap_w, bitmap_h, screen_w);
                    if obstacles.iter().any(|obstacle| candidate.rect.overlaps(*obstacle)) {
                        continue;
                    }
                    if let Some(previous) = previous_rect {
                        let dx = candidate.rect.x - previous.x;
                        let dy = candidate.rect.y - previous.y;
                        // Require a clear but slightly more restrained 12 px move on one axis.
                        // This is deliberately less strict than NoOverlap, which separates the
                        // complete old and new clock rectangles rather than merely moving them.
                        if dx.abs().max(dy.abs()) < 12 {
                            continue;
                        }
                    }
                    if !candidates.iter().any(|p| p.x == candidate.x && p.y == candidate.y) {
                        candidates.push(candidate);
                    }
                }
            }
        }
        ClockBurnInMode::NoOverlap => {
            // Search the available OLED area on a grid. Candidates must not intersect the
            // previous clock's entire bitmap rectangle, not merely its currently lit dots.
            // A 12 px safety gap covers the OLED shifter's full +/-4 px travel and small
            // width changes between time strings, preventing old clock pixels from being reused.
            let xs: Vec<isize> = grid_values(max_x, 4)
                .into_iter()
                .filter(|x| *x >= min_x)
                .collect();
            let y_step = if style.is_analog() && media_visible { 1 } else { 3 };
            let ys: Vec<isize> = grid_values(max_y, y_step)
                .into_iter()
                .filter(|y| *y >= min_y)
                .collect();
            for x in xs {
                for &y in &ys {
                    let candidate = make_clock_position(x, y, bitmap_w, bitmap_h, screen_w);
                    if obstacles.iter().any(|obstacle| candidate.rect.overlaps(*obstacle)) {
                        continue;
                    }
                    // High OLED shifting can change by up to 8 px between positions; the
                    // 12 px gap also leaves a little room for glyph-width changes between seconds.
                    if previous_rect.is_some_and(|previous| {
                        !candidate.rect.separated_from(previous, 12)
                    }) {
                        continue;
                    }
                    candidates.push(candidate);
                }
            }

            // For unusual custom fonts, relax overlay avoidance as a fallback, but keep the
            // previous-area separation guarantee whenever the OLED geometry permits it.
            if candidates.is_empty() {
                let xs = grid_values(max_x, 4);
                let ys = grid_values(max_y, 3);
                for x in xs {
                    for &y in &ys {
                        let candidate = make_clock_position(x, y, bitmap_w, bitmap_h, screen_w);
                        if previous_rect.map_or(true, |previous| {
                            candidate.rect.separated_from(previous, 12)
                        }) {
                            candidates.push(candidate);
                        }
                    }
                }
            }

            // A big clock leaves no position with the full 12 px gap: the 54 px analog clock has room for two
            // places on a 128 px screen, and none at all while it still stands in the middle. Giving up here
            // kept it in the middle for good, and the mode meant to spread the pixels did not move it at all.
            // Take the position that gets furthest from the previous clock instead.
            if candidates.is_empty()
                && let Some(previous) = previous_rect
            {
                let mut grid = Vec::new();
                for x in grid_values(max_x, 4).into_iter().filter(|x| *x >= min_x) {
                    for y in grid_values(max_y, 3).into_iter().filter(|y| *y >= min_y) {
                        grid.push(make_clock_position(x, y, bitmap_w, bitmap_h, screen_w));
                    }
                }
                let free: Vec<ClockPosition> = grid
                    .iter()
                    .copied()
                    .filter(|c| !obstacles.iter().any(|o| c.rect.overlaps(*o)))
                    .collect();
                candidates = clearest_of_previous(if free.is_empty() { grid } else { free }, previous);
            }
        }
    }

    if candidates.is_empty() && mode == ClockBurnInMode::Wide {
        // If media/status overlays make the local wide-offset set too restrictive, search the
        // full safe screen area instead. This is still a wide shift and never deliberately moves
        // into an active media/connection overlay.
        let xs = grid_values(max_x, 8);
        let ys = grid_values(max_y, 6);
        for x in xs {
            if x < min_x {
                continue;
            }
            for &y in &ys {
                if y < min_y {
                    continue;
                }
                let candidate = make_clock_position(x, y, bitmap_w, bitmap_h, screen_w);
                if obstacles.iter().any(|obstacle| candidate.rect.overlaps(*obstacle)) {
                    continue;
                }
                if let Some(previous) = previous_rect {
                    let dx = (candidate.rect.x - previous.x).abs();
                    let dy = (candidate.rect.y - previous.y).abs();
                    if dx.max(dy) < 12 {
                        continue;
                    }
                }
                candidates.push(candidate);
            }
        }
    }

    if candidates.is_empty() {
        // A custom font can theoretically be so large that a disjoint legal position does not
        // exist. The caller still gets a centered position rather than panicking or clipping.
        return (0, 0);
    }

    // Candidate order is spatial; minute_random_index gives a repeatable but irregular position
    // per minute without adding a dependency or allowing the same random position every minute.
    let preferred = minute_random_index(minute_key, candidates.len());
    let chosen = candidates[preferred];
    (chosen.x - base_x, chosen.y - base_y)
}

#[derive(Clone)]
enum MenuEvent {
    ToggleCheck,
    SetTimeMode(ConfigTimeMode),
    SetClockStyle(ConfigClockStyle),
    // Sent by the tray's animation menu and the settings window, which Linux does not have.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    SetGoAnimation(Option<GoAnimation>),
    #[cfg(target_os = "windows")]
    SetGoProfile(GoAnimation, Option<String>),
    #[cfg(target_os = "windows")]
    OpenSettings,
    #[cfg(target_os = "windows")]
    SetUiMode(ConfigUiMode),
    #[cfg(target_os = "windows")]
    SetLanguage(ConfigLanguage),
    #[cfg(target_os = "windows")]
    SetTheme(ConfigTheme),
    #[cfg(target_os = "windows")]
    ToggleIdleFromWindow,
    #[cfg(target_os = "windows")]
    ToggleMediaFromWindow,
    #[cfg(target_os = "windows")]
    OpenGifPickerFromWindow,
    #[cfg(target_os = "windows")]
    ToggleGifFromWindow,
    /// GIF Studio slider moved (`ids::STUDIO_SLIDER_BASE + index`, value).
    #[cfg(target_os = "windows")]
    StudioSlider(u32, i32),
    /// GIF Studio chip, toggle or button (`gxoled_ui::ids::is_studio_action`).
    #[cfg(target_os = "windows")]
    StudioAction(u32),
    /// File chosen in the "Open project" dialog / the two save dialogs.
    #[cfg(target_os = "windows")]
    StudioProjectChosen(PathBuf),
    #[cfg(target_os = "windows")]
    StudioSaveTo(PathBuf),
    #[cfg(target_os = "windows")]
    StudioExportTo(PathBuf),
    SetShiftMode(ConfigShiftMode),
    SetStatusNotifyMode(StatusNotifyMode),
    SetBatteryOverlay(battery::BatteryOverlayMode),
    /// `OnChange`, shown for that many seconds.
    SetBatteryOverlaySecs(u8),
    SetQuitMode(ConfigQuitMode),
    SetClockBurnInMode(ClockBurnInMode),
    #[cfg(target_os = "windows")]
    ToggleStartupFromWindow,
    SetBrightness(u8),
    SetVolumeOsdHold(u32),
    #[cfg(target_os = "windows")]
    ToggleStartup,
    /// A GIF to load: from the file picker (`None`, keeps the current settings), from a project (its settings) or the
    /// sample put back by GIF Studio's Remove (its settings, preview paused: `true`). The event carries all of it, so
    /// two quick selections cannot swap their settings.
    GifSelected(PathBuf, Option<gxoled_studio::Settings>, bool),
    ToggleAnimation,
    /// Media page / tray: the audio visualizer on or off.
    #[cfg(target_os = "windows")]
    ToggleVisualizer,
    #[cfg(target_os = "windows")]
    SetAudioSource(ConfigAudioSource),
    /// The visualizer listens to this output only: endpoint ID and name (`None`: the default output of Windows).
    #[cfg(target_os = "windows")]
    SetAudioOutput(Option<(String, String)>),
    /// Tray: run a widget (`None` = stop it, back to the clock).
    #[cfg(target_os = "windows")]
    SetWidget(Option<widgets::WidgetKind>),
    /// Widgets page: start the widget, or stop it when it runs.
    #[cfg(target_os = "windows")]
    ToggleWidget(widgets::WidgetKind),
    /// Widgets page: a chip or toggle of the widget settings (`gxoled_ui::ids::is_widget_setting`).
    #[cfg(target_os = "windows")]
    WidgetSetting(u32),
    /// Media page (v0.8.0): how the media looks.
    #[cfg(target_os = "windows")]
    SetMediaStyle(ConfigMediaStyle),
    /// Calculator keypad or a key typed into the settings window (`gxoled_ui::ids::CALC_KEYS`, plus `)`).
    #[cfg(target_os = "windows")]
    CalcKey(char),
    Quit,
}

fn update_clock_style_checked(entries: &[(*mut sdl::SDL_TrayEntry, ConfigClockStyle)], value: ConfigClockStyle) {
    for (entry, style) in entries {
        unsafe { sdl::SDL_SetTrayEntryChecked(*entry, *style == value) };
    }
}

fn bind_menu_event(entry: *mut sdl::SDL_TrayEntry, tx: &mpsc::Sender<MenuEvent>, event: MenuEvent) {
    let tx = tx.clone();
    menu_callback(entry, move || {
        let _ = tx.send(event.clone());
    });
}

struct RadioMenu<T> {
    entries: Vec<(*mut sdl::SDL_TrayEntry, T)>,
    // Translated on Windows only (`translate_tray`).
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    title: *mut sdl::SDL_TrayEntry,
}
impl<T: Copy + PartialEq> RadioMenu<T> {
    fn new(
        menu: *mut sdl::SDL_TrayMenu,
        title: &'static CStr,
        options: &[(&'static CStr, T)],
        initial: T,
        tx: &mpsc::Sender<MenuEvent>,
        into_event: fn(T) -> MenuEvent,
    ) -> Self {
        let submenu_entry = unsafe { sdl::SDL_InsertTrayEntryAt(menu, -1, title.as_ptr(), sdl::SDL_TRAYENTRY_SUBMENU) };
        let submenu = unsafe { sdl::SDL_CreateTraySubmenu(submenu_entry) };
        let entries: Vec<_> = options
            .iter()
            .map(|(label, value)| {
                let entry = menu_check(submenu, label, *value == initial);
                bind_menu_event(entry, tx, into_event(*value));
                (entry, *value)
            })
            .collect();
        Self { entries, title: submenu_entry }
    }
    fn update_checked(&self, value: T) {
        for (entry, v) in &self.entries {
            unsafe { sdl::SDL_SetTrayEntryChecked(*entry, *v == value) };
        }
    }
}

#[cfg(target_os = "windows")]
fn tray_label(entry: *mut sdl::SDL_TrayEntry,en:&str,tr:&str,language:ConfigLanguage) {
    let value=if language==ConfigLanguage::Turkish {tr}else{en};
    if let Ok(value)=std::ffi::CString::new(value) {
        unsafe{sdl::SDL_SetTrayEntryLabel(entry,value.as_ptr());}
    }
}

fn start_gif_file_picker(tx: &mpsc::Sender<MenuEvent>) {
    let tx = tx.clone();
    let result = std::thread::Builder::new()
        .name("gxoled-gif-dialog".to_owned())
        .spawn(move || {
            let path = rfd::FileDialog::new()
                .set_title("Add GIF")
                .add_filter("GIF animation", &["gif"])
                .pick_file();

            if let Some(path) = path {
                let _ = tx.send(MenuEvent::GifSelected(path, None, false));
            }
        });

    if let Err(err) = result {
        MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title("GxOled")
            .set_description(&format!("Could not start the GIF file dialog: {err}"))
            .show();
    }
}

/// What the render thread needs of the playing media for a media style or Minimal Pill's bar.
fn media_snapshot(m: &Media, since: Instant) -> gxoled_draw::media::MediaSnapshot {
    use gxoled_draw::media::{MediaKind, MediaSnapshot};
    MediaSnapshot {
        title: m.title.clone(),
        artist: m.artist.clone(),
        kind: if m.video { MediaKind::Video } else { MediaKind::Music },
        position_ms: m.timeline.map(|t| t.position_ms),
        duration_ms: m.timeline.map(|t| t.duration_ms),
        rate: m.timeline.map_or(1.0, |t| t.rate),
        // `get_media` reports playing media only.
        playing: true,
        sampled: m.timeline.map_or_else(Instant::now, |t| t.sampled),
        since,
    }
}

// The Windows media session can disappear, or a user can disable metadata,
// while old OLED layers are still present. Reconcile both content and layer state.
fn media_layers_need_refresh(
    current: &Option<Media>,
    previous: &Option<Media>,
    layers_present: bool,
    layers_expected: bool,
) -> bool {
    current != previous || layers_present != layers_expected
}

/// Windows: report whether another GxOled is already running. Two copies would both write
/// OLED frames and both react to the dial, which looks like lag or flicker and makes timing
/// measurements meaningless. The mutex handle is deliberately never closed; it lives as long
/// as the process.
#[cfg(target_os = "windows")]
fn another_instance_is_running() -> bool {
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
    };
    let name: Vec<u16> = "Local\\GxOled.Advanced.SingleInstance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        // The guard itself failed: never block startup because of it.
        return false;
    }
    // Must be read immediately after CreateMutexW.
    unsafe { GetLastError() == ERROR_ALREADY_EXISTS }
}

fn main() {
    #[cfg(target_os = "windows")]
    {
        if another_instance_is_running() {
            MessageDialog::new()
                .set_level(MessageLevel::Info)
                .set_title("GxOled")
                .set_description(
                    "GxOled is already running. Look for its icon in the system tray, and use \
                     'Quit' there before starting another copy.",
                )
                .show();
            return;
        }
        // The end of the session (shut-down, restart, log-off) quits as the tray's Quit does.
        session::watch();
    }

    // Initial loading
    let first_launch = Config::is_first_launch();
    let mut config = Config::load();
    welcome_gif(&mut config, first_launch, unix_now());
    // The webcam is never switched on by itself (at sign-in with "Start with Windows", for example): Webcam Mirror
    // is not restored from the last session. The screen mirror is.
    if config.widget == Some(widgets::WidgetKind::WebcamMirror) {
        config.widget = None;
        save_config(&config);
    }
    #[cfg(target_os = "windows")]
    {
        // The Registry (Run value + Task Manager's StartupApproved mark) is the source of truth for the switch.
        // It is never switched on here; an old entry is only migrated or repointed (see `startup::prepare`).
        config.startup = startup::prepare().unwrap_or_else(|_| startup::enabled().unwrap_or(config.startup));
    }
    // Retain the GIF path but load frames only when playback is active. A stopped
    // animation must not hold thousands of decoded frames in RAM.
    if config.go_animation.is_some() || config.widget.is_some() { config.animation_playing = false; }
    let mut studio_slot = StudioSlot::new();
    let mut animation_frames: Option<Vec<gxoled_draw::Frame>> = if config.animation_playing {
        studio_slot.get(&config, SCREEN_DIMS).map(studio_frames)
    } else { None };
    if animation_frames.is_none() && config.animation_playing {
        config.animation_playing = false;
        save_config(&config);
    }

    let mut os = OSImpl::new();

    // Create tray icon with menu
    unsafe { sdl::SDL_SetHint(sdl::SDL_HINT_VIDEO_ALLOW_SCREENSAVER, c"1".as_ptr()) };
    assert!(unsafe { sdl::SDL_Init(sdl::SDL_INIT_VIDEO) });
    let icon = Icon::load(include_bytes!("../assets/tray.png"));
    let icon_error = Icon::load(include_bytes!("../assets/tray_error.png"));
    let tray = unsafe { sdl::SDL_CreateTray(icon_error.surf, c"GxOled".as_ptr()) };
    assert!(!tray.is_null());
    set_tray_tooltip(tray, config.language, false);
    let menu = unsafe { sdl::SDL_CreateTrayMenu(tray) };
    assert!(!menu.is_null());
    let (menu_tx, menu_rx) = mpsc::channel::<MenuEvent>();

    let version_label = format!("GxOled Advanced v{}\0", display_version());
    unsafe {
        let tm_version = sdl::SDL_InsertTrayEntryAt(menu, -1, version_label.as_ptr().cast(), sdl::SDL_TRAYENTRY_BUTTON);
        sdl::SDL_SetTrayEntryEnabled(tm_version, false);
        sdl::SDL_InsertTrayEntryAt(menu, -1, std::ptr::null(), sdl::SDL_TRAYENTRY_BUTTON); // separator
    }

    // Clock style is separated into Digital and Analog groups (each in the gallery's order). All twelve leaves act
    // as one radio group, so there is always exactly one selected presentation.
    let tm_clock_style_root = unsafe { sdl::SDL_InsertTrayEntryAt(menu, -1, c"Clock style".as_ptr(), sdl::SDL_TRAYENTRY_SUBMENU) };
    let tm_clock_style_menu = unsafe { sdl::SDL_CreateTraySubmenu(tm_clock_style_root) };
    let tm_digital_root = unsafe { sdl::SDL_InsertTrayEntryAt(tm_clock_style_menu, -1, c"Digital".as_ptr(), sdl::SDL_TRAYENTRY_SUBMENU) };
    let tm_digital_menu = unsafe { sdl::SDL_CreateTraySubmenu(tm_digital_root) };
    let tm_analog_root = unsafe { sdl::SDL_InsertTrayEntryAt(tm_clock_style_menu, -1, c"Analog".as_ptr(), sdl::SDL_TRAYENTRY_SUBMENU) };
    let tm_analog_menu = unsafe { sdl::SDL_CreateTraySubmenu(tm_analog_root) };
    let tm_clock_style_entries: Vec<_> = ConfigClockStyle::ALL
        .iter()
        .map(|style| {
            let analog = matches!(style, ConfigClockStyle::AnalogRound | ConfigClockStyle::AnalogSquare | ConfigClockStyle::ModernAnalog | ConfigClockStyle::ModernSquare);
            let group = if analog { tm_analog_menu } else { tm_digital_menu };
            (menu_check(group, style.tray_title(), config.clock_style == *style), *style)
        })
        .collect();
    for (entry, style) in &tm_clock_style_entries {
        bind_menu_event(*entry, &menu_tx, MenuEvent::SetClockStyle(*style));
    }

    let tm_time_radio = RadioMenu::new(
        menu,
        c"Time",
        &[
            (c"Off", ConfigTimeMode::Off),
            (c"24-hour", ConfigTimeMode::H24),
            (c"12-hour (AM/PM)", ConfigTimeMode::H12),
        ],
        config.time_mode,
        &menu_tx,
        MenuEvent::SetTimeMode,
    );

    let tm_media_check = menu_check(menu, c"Show media (replaces the clock)", config.show_media);
    if os.supports_media() {
        bind_menu_event(tm_media_check, &menu_tx, MenuEvent::ToggleCheck);
    } else {
        // No media information on this system: the entry is greyed out, but the setting itself is kept (it used to
        // be switched off and saved).
        unsafe {
            sdl::SDL_SetTrayEntryChecked(tm_media_check, false);
            sdl::SDL_SetTrayEntryEnabled(tm_media_check, false);
        }
    }
    // The setting is kept when the media information is unavailable; the visualizer then simply never shows.
    #[cfg(target_os = "windows")]
    let tm_visualizer_check = {
        let entry = menu_check(menu, c"Audio visualizer while media plays", config.audio_visualizer);
        if os.supports_media() {
            bind_menu_event(entry, &menu_tx, MenuEvent::ToggleVisualizer);
        } else {
            unsafe { sdl::SDL_SetTrayEntryEnabled(entry, false) };
        }
        entry
    };

    let tm_status_notify = RadioMenu::new(
        menu,
        c"Connection status icon",
        &[
            (c"Off", StatusNotifyMode::Off),
            (c"Notify", StatusNotifyMode::Notify),
            (c"Always (burn-in risk)", StatusNotifyMode::Always),
            (c"When connected (burn-in risk)", StatusNotifyMode::WhenConnected),
            (c"When disconnected (burn-in risk)", StatusNotifyMode::WhenDisconnected),
        ],
        config.status_notify,
        &menu_tx,
        MenuEvent::SetStatusNotifyMode,
    );

    // One list for the mode and the time of `OnChange` (the captions are `MenuChoice::labels`).
    let battery_choices = battery::MenuChoice::all();
    let tm_battery_overlay = RadioMenu::new(
        menu,
        c"Battery indicator",
        &[
            (c"Off (default)", battery_choices[0]),
            (c"On change (2 s)", battery_choices[1]),
            (c"On change (3 s)", battery_choices[2]),
            (c"On change (4 s)", battery_choices[3]),
            (c"On change (5 s)", battery_choices[4]),
            (c"When the headset is low (2 of 8 or less)", battery_choices[5]),
            (c"Always (high burn-in risk)", battery_choices[6]),
        ],
        battery::MenuChoice::of(config.battery_overlay, config.battery_overlay_secs),
        &menu_tx,
        |choice| match choice.mode {
            battery::BatteryOverlayMode::OnChange => MenuEvent::SetBatteryOverlaySecs(choice.secs),
            mode => MenuEvent::SetBatteryOverlay(mode),
        },
    );

    let tm_idle_check = menu_check(menu, c"Screensaver when idle", config.idle_timeout);
    if os.supports_idle() {
        bind_menu_event(tm_idle_check, &menu_tx, MenuEvent::ToggleCheck);
    } else {
        unsafe {
            config.idle_timeout = false;
            sdl::SDL_SetTrayEntryChecked(tm_idle_check, false);
            sdl::SDL_SetTrayEntryEnabled(tm_idle_check, false);
        }
    }

    let tm_shift_radio = RadioMenu::new(
        menu,
        c"OLED screen shift",
        &[
            (c"Off", ConfigShiftMode::Off),
            (c"Low", ConfigShiftMode::Low),
            (c"High", ConfigShiftMode::High),
        ],
        config.oled_shift,
        &menu_tx,
        MenuEvent::SetShiftMode,
    );

    // The firmware command accepts discrete values 1..=10. Level 0 is unsupported,
    // so the UI intentionally starts at the minimum 10% step rather than offering 0%.
    let tm_brightness_radio = RadioMenu::new(
        menu,
        c"Screen brightness",
        &[
            (c"10% (Level 1/10)", 1u8),
            (c"20% (Level 2/10)", 2u8),
            (c"30% (Level 3/10)", 3u8),
            (c"40% (Level 4/10)", 4u8),
            (c"50% (Level 5/10)", 5u8),
            (c"60% (Level 6/10)", 6u8),
            (c"70% (Level 7/10)", 7u8),
            (c"80% (Level 8/10)", 8u8),
            (c"90% (Level 9/10)", 9u8),
            (c"100% (Level 10/10)", 10u8),
        ],
        config.screen_brightness.unwrap_or(0),
        &menu_tx,
        MenuEvent::SetBrightness,
    );

    let tm_volume_osd_radio = RadioMenu::new(
        menu,
        c"Volume screen time",
        &[
            (c"1 s", 1000u32),
            (c"1.5 s", 1500u32),
            (c"2 s", 2000u32),
            (c"2.5 s (default)", 2500u32),
            (c"3 s", 3000u32),
            (c"4 s", 4000u32),
            (c"5 s", 5000u32),
        ],
        config.volume_osd_hold_ms,
        &menu_tx,
        MenuEvent::SetVolumeOsdHold,
    );

    let tm_clock_burn_in_radio = RadioMenu::new(
        menu,
        c"Clock burn-in protection",
        &[
            (c"Off", ClockBurnInMode::Off),
            (c"Random Movements", ClockBurnInMode::Wide),
            (c"No overlapping Pixels", ClockBurnInMode::NoOverlap),
        ],
        config.clock_burn_in_mode(),
        &menu_tx,
        MenuEvent::SetClockBurnInMode,
    );

    #[cfg(target_os = "windows")]
    let tm_startup_check = {
        let entry = menu_check(menu, c"Start GxOled with Windows", config.startup);
        bind_menu_event(entry, &menu_tx, MenuEvent::ToggleStartup);
        entry
    };

    let tm_animation_menu = unsafe { sdl::SDL_InsertTrayEntryAt(menu, -1, c"Animation".as_ptr(), sdl::SDL_TRAYENTRY_SUBMENU) };
    let tm_animation_submenu = unsafe { sdl::SDL_CreateTraySubmenu(tm_animation_menu) };
    let tm_add_gif = unsafe { sdl::SDL_InsertTrayEntryAt(tm_animation_submenu, -1, c"Add GIF".as_ptr(), sdl::SDL_TRAYENTRY_BUTTON) };
    let gif_menu_tx = menu_tx.clone();
    menu_callback(tm_add_gif, move || start_gif_file_picker(&gif_menu_tx));
    let tm_animation_check = menu_check(
        tm_animation_submenu,
        c"Start / Stop animation",
        config.animation_playing && config.animation_path.is_some(),
    );
    unsafe { sdl::SDL_SetTrayEntryEnabled(tm_animation_check, config.animation_path.is_some()) };
    bind_menu_event(tm_animation_check, &menu_tx, MenuEvent::ToggleAnimation);

    // Original Go algorithms, embedded in the application and run only on demand.
    #[cfg(target_os = "windows")]
    let tm_go_anim_radio = RadioMenu::new(
        tm_animation_submenu,
        c"128x64 animations",
        &[
            (c"Off / Clock", None),
            (c"Matrix Rain", Some(GoAnimation::Matrix)),
            (c"Hyperspace", Some(GoAnimation::Hyperspace)),
            (c"Star Wars Intro", Some(GoAnimation::StarWars)),
            (c"Game of Life", Some(GoAnimation::GameOfLife)),
            (c"Hacker Code", Some(GoAnimation::HackerCode)),
            (c"Fire", Some(GoAnimation::Fire)),
            (c"Snowfall", Some(GoAnimation::Snowfall)),
            (c"Pong", Some(GoAnimation::Pong)),
            (c"Bounce", Some(GoAnimation::Bounce)),
            (c"Fireworks", Some(GoAnimation::Fireworks)),
            (c"Snake", Some(GoAnimation::Snake)),
            (c"Breakout", Some(GoAnimation::Breakout)),
            (c"Falling Blocks", Some(GoAnimation::Blocks)),
            (c"Plasma", Some(GoAnimation::Plasma)),
            (c"3D Wireframe", Some(GoAnimation::Wireframe)),
            (c"Rain", Some(GoAnimation::Rain)),
            (c"Lava Lamp", Some(GoAnimation::LavaLamp)),
            (c"Maze", Some(GoAnimation::Maze)),
            (c"Aquarium", Some(GoAnimation::Aquarium)),
        ],
        config.go_animation,
        &menu_tx,
        MenuEvent::SetGoAnimation,
    );
    #[cfg(target_os = "windows")]
    let tm_widget_radio = RadioMenu::new(
        menu,
        c"Widgets",
        &[
            (c"Off / Clock", None),
            (c"Screen Mirror", Some(widgets::WidgetKind::ScreenMirror)),
            (c"Webcam Mirror", Some(widgets::WidgetKind::WebcamMirror)),
            (c"System Monitor", Some(widgets::WidgetKind::SystemMonitor)),
            (c"Calculator", Some(widgets::WidgetKind::Calculator)),
            (c"Volume", Some(widgets::WidgetKind::Volume)),
        ],
        config.widget,
        &menu_tx,
        MenuEvent::SetWidget,
    );
    #[cfg(target_os = "windows")]
    let tm_open_settings = {
        let entry = unsafe { sdl::SDL_InsertTrayEntryAt(menu, 2, c"Open Settings...".as_ptr(), sdl::SDL_TRAYENTRY_BUTTON) };
        bind_menu_event(entry, &menu_tx, MenuEvent::OpenSettings);
        entry
    };
    #[cfg(target_os = "windows")]
    let tm_ui_radio = RadioMenu::new(
        menu, c"Settings UI mode",
        &[(c"Tray menu",ConfigUiMode::Tray),(c"Window",ConfigUiMode::Window),
          (c"Hybrid",ConfigUiMode::Hybrid)],
        config.ui_mode, &menu_tx, MenuEvent::SetUiMode,
    );
    #[cfg(target_os = "windows")]
    settings_ui::create(menu_tx.clone(), &config);
    #[cfg(target_os = "windows")]
    {
        settings_ui::sync(&config);
        settings_ui::localize(config.language);
        settings_ui::set_theme(config.theme);
        settings_ui::install_tray_hook(config.ui_mode);
        // Opening mode affects clicking the tray icon, not application startup.
    }

    let tm_quit_mode_radio = RadioMenu::new(
        menu,
        c"On app quit",
        &[
            (c"Screensaver", ConfigQuitMode::Screensaver),
            (c"Stock UI", ConfigQuitMode::StockUi),
        ],
        config.quit_mode,
        &menu_tx,
        MenuEvent::SetQuitMode,
    );

    unsafe { sdl::SDL_InsertTrayEntryAt(menu, -1, std::ptr::null(), sdl::SDL_TRAYENTRY_BUTTON) }; // separator
    let tm_quit = unsafe { sdl::SDL_InsertTrayEntryAt(menu, -1, c"Quit".as_ptr(), sdl::SDL_TRAYENTRY_BUTTON) };
    bind_menu_event(tm_quit, &menu_tx, MenuEvent::Quit);

    #[cfg(target_os = "windows")]
    let translate_tray = |language:ConfigLanguage| {
        let set=|entry,en,tr|tray_label(entry,en,tr,language);
        set(tm_clock_style_root,"Clock style","Saat tarzı");
        set(tm_digital_root,"Digital","Dijital");
        set(tm_analog_root,"Analog","Analog");
        for (e,style) in &tm_clock_style_entries {
            let (en, tr) = style.names();
            set(*e, en, tr);
        }
        set(tm_time_radio.title,"Time","Saat formatı");
        for (e,value) in &tm_time_radio.entries {match value {
            ConfigTimeMode::Off=>set(*e,"Off","Kapalı"),
            ConfigTimeMode::H24=>set(*e,"24-hour","24 saat"),
            ConfigTimeMode::H12=>set(*e,"12-hour (AM/PM)","12 saat (ÖÖ/ÖS)"),
        }}
        set(tm_media_check,"Show media (replaces the clock)","Medyayı göster (saatin yerine geçer)");
        set(tm_visualizer_check,"Audio visualizer while media plays","Medya çalarken ses görselleştirici");
        set(tm_widget_radio.title,"Widgets","Eklentiler");
        for (e,value) in &tm_widget_radio.entries {match value {
            None=>set(*e,"Off / Clock","Kapalı / Saat"),
            Some(widgets::WidgetKind::ScreenMirror)=>set(*e,"Screen Mirror","Ekran yansıtma"),
            Some(widgets::WidgetKind::WebcamMirror)=>set(*e,"Webcam Mirror","Webcam yansıtma"),
            Some(widgets::WidgetKind::SystemMonitor)=>set(*e,"System Monitor","Sistem monitörü"),
            Some(widgets::WidgetKind::Calculator)=>set(*e,"Calculator","Hesap makinesi"),
            Some(widgets::WidgetKind::Volume)=>set(*e,"Volume","Ses seviyesi"),
        }}
        set(tm_status_notify.title,"Connection status icon","Bağlantı durumu simgesi");
        for (e,value) in &tm_status_notify.entries {match value {
            StatusNotifyMode::Off=>set(*e,"Off","Kapalı"),
            StatusNotifyMode::Notify=>set(*e,"Notify","Bildir"),
            StatusNotifyMode::Always=>set(*e,"Always (burn-in risk)","Her zaman (yanık izi riski)"),
            StatusNotifyMode::WhenConnected=>set(*e,"When connected (burn-in risk)","Bağlıyken (yanık izi riski)"),
            StatusNotifyMode::WhenDisconnected=>set(*e,"When disconnected (burn-in risk)","Bağlı değilken (yanık izi riski)"),
        }}
        set(tm_battery_overlay.title,"Battery indicator","Pil göstergesi");
        for (e,choice) in &tm_battery_overlay.entries {
            let (en,tr)=choice.labels();
            tray_label(*e,&en,&tr,language);
        }
        set(tm_idle_check,"Screensaver when idle","Boştayken ekran koruyucu");
        set(tm_shift_radio.title,"OLED screen shift","OLED ekran kaydırma");
        for (e,value) in &tm_shift_radio.entries {match value {
            ConfigShiftMode::Off=>set(*e,"Off","Kapalı"),
            ConfigShiftMode::Low=>set(*e,"Low","Düşük"),
            ConfigShiftMode::High=>set(*e,"High","Yüksek"),
        }}
        set(tm_brightness_radio.title,"Screen brightness","Ekran parlaklığı");
        for (e,level) in &tm_brightness_radio.entries {
            // Built captions again (not `set`).
            tray_label(*e,&format!("{}% (Level {level}/10)",*level as u32*10),&format!("%{} (Seviye {level}/10)",*level as u32*10),language);
        }
        set(tm_volume_osd_radio.title,"Volume screen time","Ses ekranı süresi");
        for (e,ms) in &tm_volume_osd_radio.entries {
            // Not `set`: that closure was inferred for 'static literals, these captions are built.
            tray_label(*e,&volume_osd_hold_label(*ms,false),&volume_osd_hold_label(*ms,true),language);
        }
        set(tm_clock_burn_in_radio.title,"Clock burn-in protection","Saat yanık izi koruması");
        for (e,value) in &tm_clock_burn_in_radio.entries {match value {
            ClockBurnInMode::Off=>set(*e,"Off","Kapalı"),
            ClockBurnInMode::Wide=>set(*e,"Random Movements","Rastgele hareket"),
            ClockBurnInMode::NoOverlap=>set(*e,"No overlapping Pixels","Çakışmayan pikseller"),
        }}
        set(tm_startup_check,"Start GxOled with Windows","Windows ile GxOled'i başlat");
        set(tm_animation_menu,"Animation","Animasyon");
        set(tm_add_gif,"Add GIF","GIF ekle");
        set(tm_animation_check,"Start / Stop animation","Animasyonu başlat / durdur");
        set(tm_go_anim_radio.title,"SteelClock 128x64","SteelClock 128x64");
        for (e,value) in &tm_go_anim_radio.entries {
            match value {
                None => set(*e,"Off / Clock","Kapalı / Saat"),
                Some(a) => { let (en, tr) = a.names(); set(*e, en, tr); }
            }
        }
        set(tm_open_settings,"Open Settings...","Ayarları aç...");
        set(tm_ui_radio.title,"App opening mode","Uygulama açılış biçimi");
        for (e,value) in &tm_ui_radio.entries {match value {
            ConfigUiMode::Tray=>set(*e,"Tray menu","Tepsi menüsü"),
            ConfigUiMode::Window=>set(*e,"Window","Pencere"),
            ConfigUiMode::Hybrid=>set(*e,"Hybrid","Karma"),
        }}
        set(tm_quit_mode_radio.title,"On app quit","Uygulama kapanırken");
        for (e,value) in &tm_quit_mode_radio.entries {match value {
            ConfigQuitMode::Screensaver=>set(*e,"Screensaver","Ekran koruyucu"),
            ConfigQuitMode::StockUi=>set(*e,"Stock UI","SteelSeries varsayılanı"),
        }}
        set(tm_quit,"Quit","Çıkış");
    };
    #[cfg(target_os = "windows")]
    translate_tray(config.language);


    // Load icons
    let icon_hs_connect =
        Arc::new(bitmap_from_memory(include_bytes!("../assets/headset_connected.png"), 0x80).unwrap());
    let icon_hs_disconnect =
        Arc::new(bitmap_from_memory(include_bytes!("../assets/headset_disconnected.png"), 0x80).unwrap());

    // `connected`: `None` until the base station has said whether the headset is on (no icon then, in any mode).
    let notif_update = |dev: &mut DrawDevice,
                        layer: &mut Option<LayerId>,
                        mode: StatusNotifyMode,
                        connected: Option<bool>,
                        expiry: DateTime<Local>| {
        if let Some(id) = layer.take() {
            dev.remove_layer(id);
        }
        let Some(connected) = connected else { return };
        let show = match mode {
            StatusNotifyMode::Off => false,
            StatusNotifyMode::Notify => Local::now() < expiry,
            StatusNotifyMode::Always => true,
            StatusNotifyMode::WhenConnected => connected,
            StatusNotifyMode::WhenDisconnected => !connected,
        };
        if show {
            *layer = Some(
                dev.add_layer(gxoled_draw::DrawLayer::Image {
                    bitmap: (if connected {
                        &icon_hs_connect
                    } else {
                        &icon_hs_disconnect
                    })
                    .clone(),
                    x: 4,
                    y: 4,
                }),
            );
        }
    };

    // State
    let mut last_time = Local::now() - TimeDelta::seconds(1);
    let mut last_media: Option<Media> = None;
    let mut time_layers: Vec<LayerId> = vec![];
    let mut media_layers: Vec<LayerId> = vec![];
    // The media layers are one styled `DrawLayer::Media` (v0.8.0 media styles), not the classic text lines.
    let mut media_layers_styled = false;
    // When the playing track appeared (title scrolling starts over for a new one).
    let mut media_track_since: Option<(String, String, Instant)> = None;
    // The calculator's Ctrl+Insert hot key and the setting it was last started for.
    #[cfg(target_os = "windows")]
    let mut _calc_hotkey: Option<calc_input::Hotkey> = None;
    #[cfg(target_os = "windows")]
    let mut calc_hotkey_setting = false;
    let mut notif_layer: Option<LayerId> = None;
    let mut notif_expiry = Local::now();
    // Whether the headset is on, as the base station last said; `None` before its first report (after the start or a
    // reconnect). The first report is the state, not a change: it shows no "Notify" icon.
    let mut is_connected: Option<bool> = None;
    // The batteries the base station reports, and what the indicator shows now (`None`: hidden).
    let mut battery_watch = battery::BatteryWatch::default();
    let mut battery_shown: Option<gxoled_draw::battery::Batteries> = None;
    #[cfg(target_os = "windows")]
    let mut oled_available = true;
    let mut animation_layer: Option<LayerId> = None;
    // A GIF was playing when the screen went idle (blank); it is started again when the user returns.
    let mut gif_resume_after_idle = false;
    // The running frame source (Go helper or webcam) and what it was started for (see `sources`).
    #[cfg(target_os = "windows")]
    let mut go_runner: Option<(sources::Source, sources::Feed)> = None;
    // Audio visualizer (Media page): media is playing and the visualizer should show it; refreshed once a second.
    #[cfg(target_os = "windows")]
    let mut visualizer_wanted = false;
    // Title and artist of a new track are shown for a few seconds before the visualizer takes over.
    #[cfg(target_os = "windows")]
    let mut media_banner_until: Option<Instant> = None;
    // The visualizer kept failing: left off until GxOled restarts (title / artist are shown instead).
    #[cfg(target_os = "windows")]
    let mut visualizer_failed = false;
    #[cfg(target_os = "windows")]
    let mut last_track: Option<(String, String)> = None;
    #[cfg(target_os = "windows")]
    let mut go_layer: Option<LayerId> = None;
    #[cfg(target_os = "windows")]
    let mut go_frame: Option<Arc<Bitmap>> = None;
    #[cfg(target_os = "windows")]
    let mut go_last_attempt = ago(Duration::from_secs(3));
    // How often in a row the helper stopped (or could not be started) within seconds, and when it was started.
    #[cfg(target_os = "windows")]
    let mut go_failures: u32 = 0;
    #[cfg(target_os = "windows")]
    let mut go_started = Instant::now();
    // When the running source last delivered a frame (watchdog, see SOURCE_SILENCE).
    #[cfg(target_os = "windows")]
    let mut go_last_frame = Instant::now();
    // Live OLED mirror of the settings window (see the preview block at the end of the loop).
    #[cfg(target_os = "windows")]
    let mut last_preview_tick = ago(Duration::from_secs(1));
    #[cfg(target_os = "windows")]
    let mut last_preview: Option<(Bitmap, bool)> = None;
    #[cfg(target_os = "windows")]
    let mut preview_gif: Option<(PathBuf, Option<gxoled_draw::GifPreview>)> = None;
    // GIF Studio editor (modern settings window): page state, throttled re-render of a playing GIF, and the
    // settings of a project that is being opened (applied by the `GifSelected` it triggers).
    #[cfg(target_os = "windows")]
    let mut studio_ui = StudioUi::new();
    #[cfg(target_os = "windows")]
    let mut studio_apply_due: Option<Instant> = None;
    let mut last_clock_shift_minute: Option<i64> = None;
    let mut clock_offset: (isize, isize) = (0, 0);
    let mut last_clock_rect: Option<ClockRect> = None;

    // Idle memory: the working set is trimmed once start-up is over, and again whenever the settings window went
    // away or a decoded GIF was dropped (see `trim_working_set`).
    #[cfg(target_os = "windows")]
    let mut trim_due: Option<Instant> = Some(Instant::now() + Duration::from_secs(5));
    #[cfg(target_os = "windows")]
    let mut ui_was_active = false;
    // The outputs the visualizer can listen to, listed while the Media page is on screen (`audio::scan_outputs`).
    #[cfg(target_os = "windows")]
    let mut outputs_scan: Option<mpsc::Receiver<Vec<audio::OutputInfo>>> = None;
    #[cfg(target_os = "windows")]
    let mut outputs_scanned = ago(Duration::from_secs(60));

    // Wait for connect
    let mut last_connect = ago(Duration::from_secs(1));
    // Tray clicks that need the connected device (brightness, GIF start/stop, status icons ...) cannot be carried
    // out yet. They used to be thrown away, although the tray had already flipped the menu entry; they are handed to
    // the main loop as soon as the device is there.
    let mut deferred: Vec<MenuEvent> = Vec::new();
    let dev = loop {
        #[cfg(target_os = "windows")]
        settings_ui::poll();
        let mut event = sdl::SDL_Event::default();
        while unsafe { sdl::SDL_PollEvent(&mut event) } {
            if sdl::SDL_EventType(unsafe { event.r#type }) == sdl::SDL_EVENT_QUIT {
                unsafe { sdl::SDL_DestroyTray(tray) };
                return;
            }
        }
        // No base station yet, so nothing to leave on the display.
        #[cfg(target_os = "windows")]
        if session::SHUTDOWN.requested() {
            unsafe { sdl::SDL_DestroyTray(tray) };
            session::SHUTDOWN.finish();
            return;
        }
        while let Ok(event) = menu_rx.try_recv() {
            match event {
                MenuEvent::Quit => {
                    unsafe { sdl::SDL_DestroyTray(tray) };
                    return;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::OpenSettings => {
                    refresh_startup(&mut config, tm_startup_check);
                    settings_ui::open();
                }
                // Needs no base station: handled now. (Queued, several clicks used to be replayed once the base
                // station appeared, which could switch the setting back on.)
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleStartupFromWindow => {
                    let wanted = !config.startup;
                    change_startup(&mut config, wanted, tm_startup_check);
                    save_config(&config);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleStartup => {
                    let wanted = unsafe { sdl::SDL_GetTrayEntryChecked(tm_startup_check) };
                    change_startup(&mut config, wanted, tm_startup_check);
                    save_config(&config);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetUiMode(mode) => {
                    config.ui_mode=mode;
                    tm_ui_radio.update_checked(mode);
                    settings_ui::set_tray_mode(mode);
                    save_config(&config);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetLanguage(language) => {
                    config.language = language;
                    settings_ui::localize(language);
                    translate_tray(language);
                    set_tray_tooltip(tray, language, false);
                    save_config(&config);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetTheme(theme) => {
                    config.theme = theme;
                    settings_ui::set_theme(theme);
                    save_config(&config);
                }
                MenuEvent::SetClockStyle(style) => {
                    config.clock_style=style;
                    update_clock_style_checked(&tm_clock_style_entries,style);
                    // Choosing a clock leaves a Go animation and a widget (as in the main loop).
                    #[cfg(target_os = "windows")]
                    {
                        config.go_animation = None;
                        tm_go_anim_radio.update_checked(None);
                        config.widget = None;
                        tm_widget_radio.update_checked(None);
                    }
                    save_config(&config);
                }
                #[cfg(target_os = "windows")]
                ev @ (MenuEvent::SetWidget(_) | MenuEvent::ToggleWidget(_)) => {
                    let wanted = match ev {
                        MenuEvent::SetWidget(wanted) => wanted,
                        MenuEvent::ToggleWidget(kind) => (config.widget != Some(kind)).then_some(kind),
                        _ => None,
                    };
                    config.widget = wanted;
                    tm_widget_radio.update_checked(wanted);
                    if wanted.is_some() {
                        config.go_animation = None;
                        config.go_profile_filename = None;
                        tm_go_anim_radio.update_checked(None);
                        config.animation_playing = false;
                        animation_frames = None;
                        unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, false) };
                        // An older queued GIF click must not undo this newer choice once the device is there.
                        deferred.retain(|e| !matches!(e, MenuEvent::ToggleAnimation | MenuEvent::ToggleGifFromWindow));
                    }
                    save_config(&config);
                    // The widget starts once the SteelSeries device is there.
                }
                #[cfg(target_os = "windows")]
                MenuEvent::WidgetSetting(id) => {
                    if widgets::ui::apply(&mut config.screen_mirror, &mut config.webcam_mirror, &mut config.monitor, &mut config.calculator, id) {
                        save_config(&config);
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetMediaStyle(style) => {
                    config.media_style = style;
                    save_config(&config);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::CalcKey(c) => {
                    if let Some(key) = native::calc_key_of(c) {
                        native::calc_press(key);
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleVisualizer => {
                    config.audio_visualizer = !config.audio_visualizer;
                    unsafe { sdl::SDL_SetTrayEntryChecked(tm_visualizer_check, config.audio_visualizer) };
                    save_config(&config);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetGoProfile(kind, filename) => {
                    config.go_profile_filename = filename;
                    config.go_animation = Some(kind);
                    tm_go_anim_radio.update_checked(Some(kind));
                    config.widget = None;
                    tm_widget_radio.update_checked(None);
                    deferred.retain(|e| !matches!(e, MenuEvent::ToggleAnimation | MenuEvent::ToggleGifFromWindow));
                    // A Go animation and a GIF never share the screen: the GIF that was going to start is dropped.
                    config.animation_playing = false;
                    animation_frames = None;
                    unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, false) };
                    go_failures = 0;
                    save_config(&config);
                    // The renderer will start once the SteelSeries device reconnects.
                }
                MenuEvent::SetGoAnimation(anim) => {
                    config.go_animation=anim;
                    config.go_profile_filename=None;
                    #[cfg(target_os = "windows")]
                    {
                        tm_go_anim_radio.update_checked(anim);
                        go_failures = 0;
                        if anim.is_some() {
                            config.widget = None;
                            tm_widget_radio.update_checked(None);
                            deferred.retain(|e| !matches!(e, MenuEvent::ToggleAnimation | MenuEvent::ToggleGifFromWindow));
                        }
                    }
                    if anim.is_some() {
                        config.animation_playing = false;
                        animation_frames = None;
                        unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, false) };
                    }
                    save_config(&config);
                }
                other => deferred.push(other),
            }
        }
        // A decoded GIF is not kept in memory while nothing can show it.
        studio_slot.release_if_idle();
        // "When did GxOled last run" also while it waits for a base station (welcome GIF after a long break).
        if config.last_seen.is_none_or(|seen| unix_now() - seen >= 3600) {
            config.last_seen = Some(unix_now());
            save_config(&config);
        }
        #[cfg(target_os = "windows")]
        settings_ui::sync(&config);
        if last_connect.elapsed() >= Duration::from_secs(1) {
            last_connect = Instant::now();
            if let Ok(d) = Device::connect() {
                break d;
            }
        }
        #[cfg(target_os = "windows")]
        {
            let active = settings_ui::ui_active();
            if trim_due.is_some_and(|due| Instant::now() >= due) {
                trim_due = None;
                if !active {
                    trim_working_set();
                }
            }
            sleep(loop_pause(active, 0));
        }
        #[cfg(not(target_os = "windows"))]
        sleep(loop_pause(false, 0));
    };
    unsafe { sdl::SDL_SetTrayIcon(tray, icon.surf) };
    set_tray_tooltip(tray, config.language, true);
    #[cfg(target_os = "windows")]
    {
        settings_ui::set_device_name(gxoled_lib::product_name(dev.product_id));
        settings_ui::set_connected(true);
    }
    // Handled by the main loop below, together with everything the user clicks from now on.
    for event in deferred {
        let _ = menu_tx.send(event);
    }
    let mut dev = DrawDevice::new(dev, 30);
    if let Some((font_path, font_size)) = config.font.as_ref().map(|font| (font.path.clone(), font.size)) {
        match TextRenderer::load_from_file(&font_path, font_size) {
            Ok(text_renderer) => dev.set_text_renderer(text_renderer),
            Err(error) => {
                MessageDialog::new()
                    .set_level(MessageLevel::Error)
                    .set_title("GxOled custom font")
                    .set_description(&format!(
                        "Could not load custom font '{}': {error}\nUsing the built-in font instead.",
                        font_path.display()
                    ))
                    .show();
                config.font = None;
                save_config(&config);
            }
        }
    }
    dev.probe();

    // Go!
    #[cfg(target_os = "windows")]
    settings_ui::set_frame_tap(dev.frame_tap());
    dev.set_shift_mode(config.oled_shift.to_api());
    dev.set_volume_osd_hold(Duration::from_millis(config.volume_osd_hold_ms as u64));
    if let Some(brightness) = config.screen_brightness {
        // The selection was persisted; re-apply it to hardware after reconnect/restart.
        dev.set_brightness(brightness);
    }
    if config.animation_playing {
        // The layer takes the frames: no second copy stays behind, and a later Start renders the GIF afresh with
        // whatever the sliders say by then (a kept copy used to be replayed after the screen had been idle).
        if let Some(frames) = animation_frames.take() {
            let first = frames[0].bitmap.clone();
            let (x, y) = dev.center_bitmap(&first);
            animation_layer = Some(dev.add_layer(DrawLayer::Animation {
                frames,
                x,
                y,
                follow_fps: false,
                repeat: config.animation_settings.looping,
            }));
        } else {
            config.animation_playing = false;
            save_config(&config);
            unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, false) };
        }
    }
    dev.play();
    'main: loop {
        #[cfg(target_os = "windows")]
        settings_ui::poll();
        // Window event loop
        // TODO: handle system going to sleep
        let mut event = sdl::SDL_Event::default();
        while unsafe { sdl::SDL_PollEvent(&mut event) } {
            let event_type = sdl::SDL_EventType(unsafe { event.r#type });
            if event_type == sdl::SDL_EVENT_QUIT {
                break 'main;
            }
        }
        #[cfg(target_os = "windows")]
        if session::SHUTDOWN.requested() {
            break 'main;
        }

        // Handle tray menu events
        let mut config_updated = false;
        let mut force_redraw = false;


        while let Ok(event) = menu_rx.try_recv() {
            match event {
                MenuEvent::ToggleCheck => {
                    config_updated = true;
                    config.show_media = unsafe { sdl::SDL_GetTrayEntryChecked(tm_media_check) };
                    config.idle_timeout = unsafe { sdl::SDL_GetTrayEntryChecked(tm_idle_check) };
                    if !config.show_media {
                        // Clear immediately, even when last_media was already None.
                        dev.remove_layers(&media_layers);
                        media_layers.clear();
                    }
                    last_media = None;
                    last_clock_shift_minute = None;
                }
                MenuEvent::SetTimeMode(mode) => {
                    config_updated = true;
                    config.time_mode = mode;
                    tm_time_radio.update_checked(mode);
                    last_clock_shift_minute = None;
                    dev.remove_layers(&media_layers);
                    media_layers.clear();
                    last_media = None;
                }
                MenuEvent::SetBatteryOverlay(mode) => {
                    config_updated = true;
                    config.battery_overlay = mode;
                    tm_battery_overlay.update_checked(battery::MenuChoice::of(mode, config.battery_overlay_secs));
                    if mode == battery::BatteryOverlayMode::OnChange {
                        battery_watch.preview(Instant::now());
                    }
                    force_redraw = true;
                }
                MenuEvent::SetBatteryOverlaySecs(secs) => {
                    config_updated = true;
                    config.battery_overlay = battery::BatteryOverlayMode::OnChange;
                    config.battery_overlay_secs = battery::normalize_show_for(secs);
                    tm_battery_overlay.update_checked(battery::MenuChoice::of(config.battery_overlay, config.battery_overlay_secs));
                    battery_watch.preview(Instant::now());
                    force_redraw = true;
                }
                MenuEvent::SetStatusNotifyMode(mode) => {
                    config_updated = true;
                    config.status_notify = mode;
                    tm_status_notify.update_checked(mode);
                    let animation_active = animation_layer.is_some() || (cfg!(target_os = "windows") && (config.go_animation.is_some() || config.widget.is_some()));
                    notif_update(
                        &mut dev,
                        &mut notif_layer,
                        effective_status_notify(mode, config.clock_style, animation_active, battery_corner(battery_shown)),
                        is_connected,
                        notif_expiry,
                    );
                    last_clock_shift_minute = None;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::OpenSettings => {
                    // Task Manager may have changed the startup entry meanwhile.
                    if refresh_startup(&mut config, tm_startup_check) {
                        config_updated = true;
                    }
                    settings_ui::open();
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetUiMode(mode) => {
                    config.ui_mode = mode;
                    tm_ui_radio.update_checked(mode);
                    settings_ui::set_tray_mode(mode);
                    config_updated = true;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleIdleFromWindow => {
                    config.idle_timeout = !config.idle_timeout;
                    unsafe { sdl::SDL_SetTrayEntryChecked(tm_idle_check,config.idle_timeout); }
                    config_updated = true;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::OpenGifPickerFromWindow => start_gif_file_picker(&menu_tx),
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleGifFromWindow => {
                    let enabled=unsafe{sdl::SDL_GetTrayEntryChecked(tm_animation_check)};
                    unsafe{sdl::SDL_SetTrayEntryChecked(tm_animation_check,!enabled);}
                    let _=menu_tx.send(MenuEvent::ToggleAnimation);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::StudioSlider(id, value) => {
                    if let Some(studio) = studio_slot.get(&config, dev.dimensions()) {
                        let frames = studio.frame_count();
                        studio.update(|s| {
                            gxoled_ui::studio_bind::apply_slider(s, id, value, frames);
                        });
                        config.animation_settings = *studio.settings();
                        studio_ui.changed();
                        // While a slider is dragged the playing GIF is re-rendered a few times per second, not per
                        // mouse move; long GIFs take longer to render, so they are refreshed less often.
                        studio_apply_due.get_or_insert(Instant::now() + Duration::from_millis(150 + 3 * frames as u64));
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::StudioAction(id) => {
                    use gxoled_ui::ids as ui_ids;
                    let name_stem = config
                        .animation_path
                        .as_ref()
                        .and_then(|p| p.file_stem())
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "animation".to_owned());
                    let has_gif = studio_slot.get(&config, dev.dimensions()).is_some();
                    match id {
                        ui_ids::STUDIO_OPEN => start_project_dialog(
                            &menu_tx,
                            ProjectDialog::Open,
                            String::new(),
                            say(&config, "Open GIF project", "GIF projesini aç").to_owned(),
                        ),
                        ui_ids::STUDIO_SAVE | ui_ids::STUDIO_EXPORT if !has_gif => {
                            studio_ui.say(say(&config, "Add a GIF first.", "Önce bir GIF ekleyin.").to_owned(), false);
                        }
                        ui_ids::STUDIO_SAVE => start_project_dialog(
                            &menu_tx,
                            ProjectDialog::Save,
                            format!("{name_stem}.gxgif.json"),
                            say(&config, "Save GIF project", "GIF projesini kaydet").to_owned(),
                        ),
                        ui_ids::STUDIO_EXPORT => start_project_dialog(
                            &menu_tx,
                            ProjectDialog::Export,
                            format!("{name_stem}-oled.gif"),
                            say(&config, "Export as GIF", "GIF olarak dışa aktar").to_owned(),
                        ),
                        ui_ids::STUDIO_PREVIEW_TOGGLE => studio_ui.toggle_preview(),
                        ui_ids::STUDIO_EJECT => match install_sample_gif() {
                            // The loaded GIF goes (and stops if it plays on the OLED); the sample comes back with
                            // "Cover", paused, exactly as GxOled first showed it.
                            Some(sample) => {
                                let _ = menu_tx.send(MenuEvent::GifSelected(sample, Some(sample_settings()), true));
                            }
                            None => studio_ui.say(say(&config, "The sample GIF could not be written.", "Örnek GIF yazılamadı.").to_owned(), false),
                        },
                        _ => {
                            if let Some(studio) = studio_slot.get(&config, dev.dimensions()) {
                                if id == ui_ids::STUDIO_RESET {
                                    studio.replace_settings(gxoled_studio::Settings::default());
                                } else {
                                    let mut next = *studio.settings();
                                    if gxoled_ui::studio_bind::apply_action(&mut next, id) {
                                        studio.replace_settings(next);
                                    }
                                }
                                config.animation_settings = *studio.settings();
                                studio_ui.changed();
                                studio_apply_due = Some(Instant::now());
                            }
                        }
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::StudioProjectChosen(path) => {
                    let opened = std::fs::metadata(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|m| if m.len() > 1_000_000 { Err("file is too large for a project".to_owned()) } else { Ok(()) })
                        .and_then(|_| std::fs::read_to_string(&path).map_err(|e| e.to_string()))
                        .and_then(|json| gxoled_studio::Project::from_json(&json).map_err(|e| format!("{e:#}")));
                    match opened {
                        Ok(project) => {
                            // GifSelected loads the GIF and applies the project's settings.
                            let _ = menu_tx.send(MenuEvent::GifSelected(project.source, Some(project.settings), false));
                        }
                        Err(error) => studio_ui.say(
                            format!("{} {error}", say(&config, "Could not open the project:", "Proje açılamadı:")),
                            false,
                        ),
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::StudioSaveTo(path) => {
                    let result = studio_slot
                        .get(&config, dev.dimensions())
                        .ok_or_else(|| "no GIF".to_owned())
                        .and_then(|s| s.project().to_json().map_err(|e| e.to_string()))
                        .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()));
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    match result {
                        Ok(()) => studio_ui.say(format!("{} {name}", say(&config, "Project saved:", "Proje kaydedildi:")), true),
                        Err(error) => studio_ui.say(format!("{} {error}", say(&config, "Could not save:", "Kaydedilemedi:")), false),
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::StudioExportTo(path) => {
                    let result = studio_slot
                        .get(&config, dev.dimensions())
                        .ok_or_else(|| "no GIF".to_owned())
                        .and_then(|s| s.export_gif().map_err(|e| e.to_string()))
                        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()));
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    match result {
                        Ok(()) => studio_ui.say(format!("{} {name}", say(&config, "Exported:", "Dışa aktarıldı:")), true),
                        Err(error) => studio_ui.say(format!("{} {error}", say(&config, "Could not export:", "Dışa aktarılamadı:")), false),
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleStartupFromWindow => {
                    let wanted = !config.startup;
                    change_startup(&mut config, wanted, tm_startup_check);
                    config_updated = true;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleMediaFromWindow => {
                    if os.supports_media() {
                        config.show_media = !config.show_media;
                        unsafe { sdl::SDL_SetTrayEntryChecked(tm_media_check,config.show_media); }
                        if !config.show_media {
                            dev.remove_layers(&media_layers);
                            media_layers.clear();
                        }
                        config_updated = true;
                        last_media = None;
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetGoProfile(kind, filename) => {
                    config.go_profile_filename = filename;
                    config.go_animation = Some(kind);
                    tm_go_anim_radio.update_checked(Some(kind));
                    config.widget = None;
                    tm_widget_radio.update_checked(None);
                    // Replace the current renderer, even when the underlying animation type is unchanged.
                    // (The running-loop handler below also releases the OLED frame.)
                    go_runner=None;
                    go_failures=0;
                    if let Some(id)=go_layer.take(){dev.remove_layer(id);}
                    go_frame=None;
                    if let Some(id)=animation_layer.take(){dev.remove_layer(id);}
                    config.animation_playing=false;
                    animation_frames=None;
                    // The tray shows the GIF as stopped, so the next Start is a Start (it used to need two clicks).
                    unsafe {sdl::SDL_SetTrayEntryChecked(tm_animation_check,false);}
                    dev.remove_layers(&time_layers);time_layers.clear();
                    dev.remove_layers(&media_layers);media_layers.clear();
                    last_media=None;
                    config_updated=true;
                    last_time=Local::now()-TimeDelta::seconds(1);
                }
                MenuEvent::SetGoAnimation(anim) => {
                    #[cfg(target_os = "windows")]
                    {
                        // "Off / Clock" stops an animation, not a widget that happens to run.
                        if anim.is_some() || go_runner.as_ref().is_some_and(|(s, _)| matches!(s, sources::Source::Animation(..))) {
                            go_runner = None;  // Drop kills Go child; no background worker remains.
                            go_failures = 0;
                            if let Some(id) = go_layer.take() {dev.remove_layer(id);}
                            go_frame = None;
                        }
                        config.go_animation = anim;
                        config.go_profile_filename = None;
                        tm_go_anim_radio.update_checked(anim);
                        if anim.is_some() {
                            config.widget = None;
                            tm_widget_radio.update_checked(None);
                            if let Some(id)=animation_layer.take() {dev.remove_layer(id);}
                            config.animation_playing=false;
                            animation_frames=None;
                            unsafe {sdl::SDL_SetTrayEntryChecked(tm_animation_check,false);}
                            dev.remove_layers(&time_layers);time_layers.clear();
                            dev.remove_layers(&media_layers);media_layers.clear();
                            if let Some(id)=notif_layer.take(){dev.remove_layer(id);}
                        }
                        config_updated = true;
                        last_time=Local::now()-TimeDelta::seconds(1);
                    }
                    #[cfg(not(target_os = "windows"))]
                    { let _=anim; }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetLanguage(language) => {
                    config.language = language;
                    settings_ui::localize(language);
                    translate_tray(language);
                    set_tray_tooltip(tray, language, oled_available);
                    config_updated = true;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetTheme(theme) => {
                    config.theme = theme;
                    settings_ui::set_theme(theme);
                    config_updated = true;
                }
                MenuEvent::SetClockStyle(style) => {
                    #[cfg(target_os = "windows")]
                    {
                        go_runner=None;
                        if let Some(id)=go_layer.take(){dev.remove_layer(id);}
                        go_frame=None;
                        config.go_animation=None;
                        tm_go_anim_radio.update_checked(None);
                        config.widget=None;
                        tm_widget_radio.update_checked(None);
                    }
                    config_updated = true;
                    config.clock_style = style;
                    update_clock_style_checked(&tm_clock_style_entries, style);
                    last_clock_shift_minute = None;
                    dev.remove_layers(&media_layers);
                    media_layers.clear();
                    last_media = None;
                }
                MenuEvent::SetShiftMode(mode) => {
                    config_updated = true;
                    config.oled_shift = mode;
                    tm_shift_radio.update_checked(mode);
                    dev.set_shift_mode(config.oled_shift.to_api());
                }
                MenuEvent::SetVolumeOsdHold(ms) => {
                    let ms = normalize_volume_osd_hold_ms(ms);
                    config_updated = true;
                    config.volume_osd_hold_ms = ms;
                    tm_volume_osd_radio.update_checked(ms);
                    dev.set_volume_osd_hold(Duration::from_millis(ms as u64));
                }
                MenuEvent::SetClockBurnInMode(mode) => {
                    config_updated = true;
                    config.clock_shift = mode == ClockBurnInMode::Wide;
                    config.clock_shift_no_overlap = mode == ClockBurnInMode::NoOverlap;
                    tm_clock_burn_in_radio.update_checked(mode);
                    // Re-select immediately, even if the user changes modes mid-minute.
                    last_clock_shift_minute = None;
                }
                MenuEvent::SetBrightness(value) => {
                    // The Device is owned by DrawDevice's render thread; request the change
                    // there and update the checked menu item only after hardware confirms it.
                    dev.set_brightness(value);
                }
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleStartup => {
                    // The tray has already flipped its check mark: that is the wish.
                    let wanted = unsafe { sdl::SDL_GetTrayEntryChecked(tm_startup_check) };
                    change_startup(&mut config, wanted, tm_startup_check);
                    config_updated = true;
                }
                MenuEvent::GifSelected(path, project_settings, sample_paused) => {
                    // A project brings its own settings; a plain GIF keeps the current ones (trim is per GIF).
                    #[cfg(not(target_os = "windows"))]
                    let _ = sample_paused;
                    let settings = project_settings.unwrap_or_else(|| {
                        let mut s = config.animation_settings;
                        s.trim_start = 0;
                        s.trim_end = None;
                        s
                    });
                    match gxoled_studio::Studio::open(path.clone(), settings, dev.dimensions()) {
                        Ok(studio) => {
                            // Replacing the GIF stops the currently running animation.
                            if let Some(id) = animation_layer.take() {
                                dev.remove_layer(id);
                            }
                            animation_frames = None; // Validated, but loaded lazily on Start.
                            config.animation_settings = *studio.settings();
                            studio_slot.set(studio);
                            config.animation_path = Some(path.clone());
                            config.animation_playing = false;
                            config_updated = true;
                            unsafe {
                                sdl::SDL_SetTrayEntryChecked(tm_animation_check, false);
                                sdl::SDL_SetTrayEntryEnabled(tm_animation_check, true);
                            }
                            #[cfg(target_os = "windows")]
                            {
                                if sample_paused {
                                    studio_ui.sample_back();
                                } else {
                                    studio_ui.new_gif();
                                }
                                studio_apply_due = None;
                                preview_gif = None;
                            }
                            last_time = Local::now() - TimeDelta::seconds(1);
                            last_media = None;
                            force_redraw = true;
                        }
                        Err(error) => {
                            MessageDialog::new()
                                .set_level(MessageLevel::Error)
                                .set_title("GxOled")
                                .set_description(&format!("Could not load the selected GIF: {error}"))
                                .show();
                        }
                    }
                }
                MenuEvent::ToggleAnimation => {
                    // When returning from a GIF, choose a fresh clock location immediately.
                    last_clock_shift_minute = None;
                    let enabled = unsafe { sdl::SDL_GetTrayEntryChecked(tm_animation_check) };
                    config_updated = true;
                    if enabled {
                        // Load the GIF first: one that cannot be loaded must not take a running Go animation away.
                        if animation_frames.is_none() {
                            studio_slot.retry();
                            animation_frames = studio_slot.get(&config, dev.dimensions()).map(studio_frames);
                        }
                        if let Some(frames) = animation_frames.take() {
                            #[cfg(target_os = "windows")]
                            {
                                go_runner = None;
                                go_failures = 0;
                                if let Some(id)=go_layer.take(){dev.remove_layer(id);}
                                go_frame = None;
                                config.go_animation=None;
                                tm_go_anim_radio.update_checked(None);
                                config.widget=None;
                                tm_widget_radio.update_checked(None);
                            }
                            let first = frames[0].bitmap.clone();
                            let (x, y) = dev.center_bitmap(&first);
                            dev.remove_layers(&time_layers);
                            dev.remove_layers(&media_layers);
                            if let Some(id) = notif_layer.take() {
                                dev.remove_layer(id);
                            }
                            if let Some(id) = animation_layer.take() {
                                dev.remove_layer(id); // never leave an earlier GIF layer running unnoticed
                            }
                            time_layers.clear();
                            media_layers.clear();
                            last_media = None;
                            // The render thread owns the frames from here on.
                            animation_layer = Some(dev.add_layer(DrawLayer::Animation {
                                frames,
                                x,
                                y,
                                follow_fps: false,
                                repeat: config.animation_settings.looping,
                            }));
                            dev.play();
                            config.animation_playing = true;
                        } else {
                            config.animation_playing = false;
                            unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, false) };
                            let message = match &config.animation_path {
                                None => say(&config, "Add a GIF first.", "Önce bir GIF ekleyin.").to_owned(),
                                Some(path) => format!(
                                    "{}\n{}",
                                    say(&config, "The GIF could not be loaded:", "GIF yüklenemedi:"),
                                    path.display()
                                ),
                            };
                            MessageDialog::new()
                                .set_level(MessageLevel::Error)
                                .set_title("GxOled")
                                .set_description(&message)
                                .show();
                        }
                    } else {
                        if let Some(id) = animation_layer.take() {
                            dev.remove_layer(id);
                        }
                        config.animation_playing = false;
                        animation_frames=None;
                        last_time = Local::now() - TimeDelta::seconds(1);
                        last_media = None;
                        force_redraw = true;
                    }
                }
                MenuEvent::SetQuitMode(mode) => {
                    config_updated = true;
                    config.quit_mode = mode;
                    tm_quit_mode_radio.update_checked(mode);
                }
                #[cfg(target_os = "windows")]
                ev @ (MenuEvent::SetWidget(_) | MenuEvent::ToggleWidget(_)) => {
                    let wanted = match ev {
                        MenuEvent::SetWidget(wanted) => wanted,
                        MenuEvent::ToggleWidget(kind) => (config.widget != Some(kind)).then_some(kind),
                        _ => None,
                    };
                    // Whatever produced frames stops; the source loop starts the widget (or shows the clock). "Off"
                    // while no widget runs leaves a running animation alone.
                    let widget_running = go_runner.as_ref().is_some_and(|(s, _)| s.is_widget());
                    if wanted.is_some() || widget_running {
                        go_runner = None;
                        go_failures = 0;
                        if let Some(id) = go_layer.take() {
                            dev.remove_layer(id);
                        }
                        go_frame = None;
                    }
                    config.widget = wanted;
                    tm_widget_radio.update_checked(wanted);
                    if wanted.is_some() {
                        config.go_animation = None;
                        config.go_profile_filename = None;
                        tm_go_anim_radio.update_checked(None);
                        if let Some(id) = animation_layer.take() {
                            dev.remove_layer(id);
                        }
                        config.animation_playing = false;
                        animation_frames = None;
                        unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, false) };
                        dev.remove_layers(&time_layers);
                        time_layers.clear();
                        dev.remove_layers(&media_layers);
                        media_layers.clear();
                        if let Some(id) = notif_layer.take() {
                            dev.remove_layer(id);
                        }
                    }
                    last_media = None;
                    last_clock_shift_minute = None;
                    last_time = Local::now() - TimeDelta::seconds(1);
                    config_updated = true;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::WidgetSetting(id) => {
                    // A running widget is restarted with the new settings by the source loop.
                    if widgets::ui::apply(&mut config.screen_mirror, &mut config.webcam_mirror, &mut config.monitor, &mut config.calculator, id) {
                        config_updated = true;
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetMediaStyle(style) => {
                    config.media_style = style;
                    // The media layers are rebuilt in the new style on the next pass.
                    dev.remove_layers(&media_layers);
                    media_layers.clear();
                    last_media = None;
                    last_time = Local::now() - TimeDelta::seconds(1);
                    config_updated = true;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::CalcKey(c) => {
                    // The calculator widget draws the new state on its next frame (60 ms).
                    if let Some(key) = native::calc_key_of(c) {
                        native::calc_press(key);
                    }
                }
                #[cfg(target_os = "windows")]
                MenuEvent::ToggleVisualizer => {
                    config.audio_visualizer = !config.audio_visualizer;
                    unsafe { sdl::SDL_SetTrayEntryChecked(tm_visualizer_check, config.audio_visualizer) };
                    if !config.audio_visualizer {
                        visualizer_wanted = false;
                        media_banner_until = None;
                    }
                    last_media = None;
                    config_updated = true;
                }
                // A running visualizer is restarted on the new output (the output is part of `sources::Source`);
                // one that kept failing gets another chance.
                #[cfg(target_os = "windows")]
                MenuEvent::SetAudioSource(source) => {
                    config.audio_source = source;
                    visualizer_failed = false;
                    config_updated = true;
                }
                #[cfg(target_os = "windows")]
                MenuEvent::SetAudioOutput(output) => {
                    config.audio_source = ConfigAudioSource::Manual;
                    (config.audio_output_id, config.audio_output_name) = output.map_or((None, None), |(id, name)| (Some(id), Some(name)));
                    visualizer_failed = false;
                    config_updated = true;
                }
                MenuEvent::Quit => break 'main,
            }
        }
        // GIF Studio: a setting changed. Re-render the GIF if it is playing on the OLED and persist the settings.
        #[cfg(target_os = "windows")]
        if studio_apply_due.is_some_and(|due| Instant::now() >= due) {
            studio_apply_due = None;
            config_updated = true;
            preview_gif = None;
            if config.animation_playing && animation_layer.is_some() {
                if let Some(frames) = studio_slot.get(&config, dev.dimensions()).map(studio_frames) {
                    if let Some(first) = frames.first() {
                        let (x, y) = dev.center_bitmap(&first.bitmap);
                        let layer = DrawLayer::Animation {
                            frames,
                            x,
                            y,
                            follow_fps: false,
                            repeat: config.animation_settings.looping,
                        };
                        // Swapped in one step: removing and re-adding left a frame without the GIF on the screen.
                        animation_layer = Some(match animation_layer {
                            Some(id) => match dev.replace_layer(id, layer) {
                                Ok(()) => id,
                                Err(layer) => dev.add_layer(layer),
                            },
                            None => dev.add_layer(layer),
                        });
                    }
                }
            }
        }
        if studio_slot.release_if_idle() {
            #[cfg(target_os = "windows")]
            {
                trim_due = Some(Instant::now() + Duration::from_secs(1));
            }
        }
        if config_updated {
            save_config(&config);
        }

        force_redraw |= config_updated;
        #[cfg(target_os = "windows")]
        settings_ui::sync(&config);
        // Calculator: Ctrl+Insert from any app, registered only while the setting is on (tried once per change).
        #[cfg(target_os = "windows")]
        if config.calculator.hotkey != calc_hotkey_setting {
            calc_hotkey_setting = config.calculator.hotkey;
            _calc_hotkey = if calc_hotkey_setting { calc_input::Hotkey::start(menu_tx.clone()) } else { None };
            if calc_hotkey_setting && _calc_hotkey.is_none() {
                // Another program owns Ctrl+Insert: say so and show the switch as it really is (off).
                config.calculator.hotkey = false;
                calc_hotkey_setting = false;
                save_config(&config);
                MessageDialog::new()
                    .set_level(MessageLevel::Warning)
                    .set_title("GxOled Widgets")
                    .set_description(say(
                        &config,
                        "Ctrl+Insert is already used by another program, so it cannot start the calculator. The switch was turned off.",
                        "Ctrl+Insert başka bir program tarafından kullanılıyor, bu yüzden hesap makinesini başlatamaz. Anahtar kapatıldı.",
                    ))
                    .show();
            }
        }

        #[cfg(target_os = "windows")]
        {
            let idle = config.idle_timeout && os.is_idle();
            let turkish = config.language == ConfigLanguage::Turkish;
            let desired = sources::desired(&config, visualizer_wanted && !visualizer_failed);
            // A source that is no longer wanted, or wanted with other settings, is stopped (and replaced below).
            if go_runner.as_ref().is_some_and(|(running, _)| Some(running) != desired.as_ref()) {
                go_runner = None;
                if let Some(id) = go_layer.take() {
                    dev.remove_layer(id);
                }
                go_frame = None;
                go_failures = 0;
                go_last_attempt = ago(Duration::from_secs(3));
                // The clock (or the media text) comes back at once.
                last_time = Local::now() - TimeDelta::seconds(1);
            }
            // The helper process can stop by itself: a custom profile it rejects, a crash, a virus scanner, an
            // unplugged camera. Nothing would produce frames any more, the screen would stay blank and the loop
            // would stay in its fast mode.
            let mut go_trouble: Option<String> = None;
            if !idle {
                if let Some((_, feed)) = go_runner.as_mut() {
                    // A source that is alive but sends nothing (a hung camera driver, a helper stuck in a loop) would
                    // leave the OLED blank for ever: after SOURCE_SILENCE without a frame it counts as stopped.
                    let silent = go_last_frame.elapsed() >= SOURCE_SILENCE;
                    if !feed.is_alive() || silent {
                        let reason = if silent && feed.is_alive() {
                            say(&config, "No picture for 10 seconds.", "10 saniyedir görüntü gelmiyor.").to_owned()
                        } else {
                            feed.diagnostic().unwrap_or_else(|| "the animation helper stopped".to_owned())
                        };
                        eprintln!("Frame source stopped: {reason}");
                        go_runner = None;
                        if let Some(id) = go_layer.take() {
                            dev.remove_layer(id);
                        }
                        go_frame = None;
                        // A run that lasted a while was fine until now; only quick, repeated stops count.
                        go_failures = if go_started.elapsed() < GO_STABLE_AFTER { go_failures + 1 } else { 1 };
                        go_trouble = Some(reason);
                    }
                }
            }
            if !idle && oled_available && go_runner.is_none() && go_trouble.is_none() && desired.is_some()
                && go_last_attempt.elapsed()>=Duration::from_secs(2) {
                go_last_attempt=Instant::now();
                let source = desired.clone().unwrap();
                match sources::Feed::start(&source, turkish) {
                    Ok(feed) => {
                        go_runner = Some((source, feed));
                        go_started = Instant::now();
                        go_last_frame = Instant::now();
                    }
                    Err(err) => {
                        // Often a short sharing violation (a virus scanner looking at the freshly written helper).
                        eprintln!("Frame source start failed: {}", err.message);
                        go_failures = if err.permanent { GO_MAX_FAILURES } else { go_failures + 1 };
                        go_trouble = Some(err.message);
                    }
                }
            }
            if let Some(reason) = go_trouble.filter(|_| go_failures >= GO_MAX_FAILURES) {
                // It keeps failing: tell the user once and go back to the clock instead of retrying forever.
                let failed = desired.clone();
                let (title, text) = match &failed {
                    Some(sources::Source::Visualizer(_)) => (
                        "GxOled Audio Visualizer",
                        say(
                            &config,
                            "The audio visualizer keeps stopping, so GxOled shows the title and artist instead until it is restarted.",
                            "Ses görselleştirici sürekli duruyor; GxOled yeniden başlatılana kadar bunun yerine başlık ve sanatçıyı gösterecek.",
                        ),
                    ),
                    Some(s) if s.is_widget() => (
                        "GxOled Widgets",
                        say(&config, "The widget could not run, so GxOled went back to the clock.", "Eklenti çalışamadı, bu yüzden GxOled saate döndü."),
                    ),
                    _ => (
                        "GxOled Animation",
                        say(
                            &config,
                            "The animation helper keeps stopping, so GxOled went back to the clock.\nIf you chose a custom profile, open it in the profile editor and check its values.",
                            "Animasyon yardımcısı sürekli duruyor, bu yüzden GxOled saate döndü.\nÖzel bir profil seçtiyseniz profil düzenleyicide değerlerini kontrol edin.",
                        ),
                    ),
                };
                let heading = failed.as_ref().map(|f| f.title(turkish)).unwrap_or("GxOled");
                MessageDialog::new().set_level(MessageLevel::Error)
                    .set_title(title)
                    .set_description(&format!("{heading}: {text}\n\n{reason}"))
                    .show();
                match failed {
                    Some(sources::Source::Visualizer(_)) => visualizer_failed = true,
                    Some(ref s) if s.is_widget() => {
                        config.widget = None;
                        tm_widget_radio.update_checked(None);
                    }
                    _ => {
                        config.go_animation = None;
                        config.go_profile_filename = None;
                        tm_go_anim_radio.update_checked(None);
                    }
                }
                save_config(&config);
                go_failures = 0;
                last_time = Local::now() - TimeDelta::seconds(1);
            }
            // While the title of a new track is shown, the visualizer keeps running but stays off the screen.
            let hidden = media_banner_until.is_some_and(|until| Instant::now() < until)
                && go_runner.as_ref().is_some_and(|(s, _)| matches!(s, sources::Source::Visualizer(_)));
            if !idle {
                if let Some((_, feed))=&go_runner {
                    let mut newest=None;
                    while let Ok(bitmap)=feed.frames().try_recv(){newest=Some(bitmap);}
                    if newest.is_some() {
                        go_last_frame = Instant::now();
                    }
                    if hidden {
                        if let Some(id) = go_layer.take() {
                            dev.remove_layer(id);
                            last_time = Local::now() - TimeDelta::seconds(1); // draw the title now
                        }
                        go_frame = None;
                    } else if let Some(bitmap)=newest {
                        // The render thread draws the source's newest frame itself (`DrawLayer::Live`), so the
                        // OLED keeps moving while this loop waits in a window loop (a dragged window, a menu).
                        if go_layer.is_none() {
                            dev.remove_layers(&time_layers);time_layers.clear();
                            dev.remove_layers(&media_layers);media_layers.clear();
                            if let Some(id)=notif_layer.take(){dev.remove_layer(id);}
                            go_layer=Some(dev.add_layer(DrawLayer::Live(feed.live())));
                        }
                        go_frame=Some(bitmap);
                    }
                }
            }
        }

        // Handle events
        while let Some(event) = dev.try_event() {
            #[cfg(debug_assertions)]
            println!("event: {:?}", event);
            match event {
                DrawEvent::DeviceDisconnected => {
                    unsafe { sdl::SDL_SetTrayIcon(tray, icon_error.surf) };
                    set_tray_tooltip(tray, config.language, false);
                    // Nothing is known about the headset and the batteries until the base station is back.
                    is_connected = None;
                    if let Some(id) = notif_layer.take() {
                        dev.remove_layer(id);
                    }
                    battery_watch.forget();
                    force_redraw = true;
                    #[cfg(target_os = "windows")]
                    {
                        settings_ui::set_connected(false);
                        oled_available=false;
                        go_runner=None;
                        if let Some(id)=go_layer.take(){dev.remove_layer(id);}
                        go_frame=None;
                    }
                },
                DrawEvent::DeviceReconnected => {
                    #[cfg(target_os = "windows")]
                    {
                        oled_available=true;
                        settings_ui::set_connected(true);
                    }
                    unsafe { sdl::SDL_SetTrayIcon(tray, icon.surf) }
                    set_tray_tooltip(tray, config.language, true);
                    dev.probe(); // re-probe when base station reappears
                    // USB reconnection may reset the device-side brightness level.
                    if let Some(brightness) = config.screen_brightness {
                        dev.set_brightness(brightness);
                    }
                }
                DrawEvent::BrightnessSet { value, error } => {
                    if let Some(error) = error {
                        tm_brightness_radio.update_checked(config.screen_brightness.unwrap_or(0));
                        MessageDialog::new()
                            .set_level(MessageLevel::Error)
                            .set_title("GxOled")
                            .set_description(&format!("Could not set screen brightness: {error}"))
                            .show();
                    } else {
                        config.screen_brightness = Some(value);
                        tm_brightness_radio.update_checked(value);
                        save_config(&config);
                    }
                }
                DrawEvent::DeviceEvent(gxoled_lib::DeviceEvent::Battery { headset, spare }) => {
                    battery_watch.battery(headset, spare, Instant::now());
                    force_redraw = true;
                }
                DrawEvent::DeviceEvent(gxoled_lib::DeviceEvent::HeadsetConnection {
                    wireless,
                    cable_charging,
                    ..
                }) => {
                    battery_watch.connection(wireless, cable_charging, Instant::now());
                    force_redraw = true;
                    if is_connected != Some(wireless) {
                        // A change shows the "Notify" icon; the first report after the start or a reconnect does not.
                        if is_connected.is_some() {
                            notif_expiry = Local::now() + NOTIF_DUR;
                        }
                        is_connected = Some(wireless);
                        // The per-second pass (forced) puts up the icon of the new state where it belongs.
                        if let Some(id) = notif_layer.take() {
                            dev.remove_layer(id);
                        }
                        last_clock_shift_minute = None;
                    }
                }
                DrawEvent::DeviceEvent(_) => {}
            }
        }

        // Update layers every second
        let time = Local::now();
        if time.second() != last_time.second() || force_redraw {
            last_time = time;
            // "When did GxOled last run" for the welcome GIF after a long break.
            if config.last_seen.is_none_or(|seen| unix_now() - seen >= 3600) {
                config.last_seen = Some(unix_now());
                save_config(&config);
            }

            // Remove expired notifications in Notify mode
            if config.status_notify == StatusNotifyMode::Notify
                && time >= notif_expiry
                && let Some(layer) = notif_layer.take()
            {
                dev.remove_layer(layer);
            }
            // Check if idle
            let idle_now = config.idle_timeout && os.is_idle();
            // The battery indicator, over every screen; not while the screen is idle (blank).
            let battery_wanted = if idle_now {
                None
            } else {
                battery_watch.shown(config.battery_overlay, battery::show_for(config.battery_overlay_secs), Instant::now())
            };
            if battery_wanted != battery_shown {
                battery_shown = battery_wanted;
                let parts = battery_shown.map_or_else(Vec::new, |b| gxoled_draw::battery::render(&b, SCREEN_DIMS.0));
                dev.set_overlay(parts.into_iter().map(|(b, x, y)| (Arc::new(b), x, y)).collect());
            }

            // The icon does not belong on the Casio face, over an animation (a change of clock style or the start
            // of an animation leaves it behind otherwise) or under the battery indicator's headset.
            let animation_active = animation_layer.is_some() || (cfg!(target_os = "windows") && (config.go_animation.is_some() || config.widget.is_some()));
            let status_mode = effective_status_notify(config.status_notify, config.clock_style, animation_active, battery_corner(battery_shown));
            if status_mode == StatusNotifyMode::Off
                && let Some(layer) = notif_layer.take()
            {
                dev.remove_layer(layer);
            }
            if !idle_now && gif_resume_after_idle {
                // The user is back: a GIF that was playing when the screen went blank plays again (a Go animation
                // already does, and so does the clock). Done through the normal Start so it behaves the same.
                gif_resume_after_idle = false;
                if config.go_animation.is_none() && config.widget.is_none() && config.animation_path.is_some() && animation_layer.is_none() {
                    unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, true) };
                    let _ = menu_tx.send(MenuEvent::ToggleAnimation);
                }
            }
            if idle_now {
                #[cfg(target_os = "windows")]
                {
                    go_runner=None;
                    go_layer=None;
                    go_frame=None;
                    // Decided again from the media state once the user is back.
                    visualizer_wanted = false;
                    media_banner_until = None;
                }
                dev.clear_layers(); // clear screen when idle
                notif_layer = None;
                last_media = None; // reset media so we check again when not idle
                if animation_layer.take().is_some() {
                    config.animation_playing = false;
                    save_config(&config);
                    gif_resume_after_idle = true;
                }
                unsafe { sdl::SDL_SetTrayEntryChecked(tm_animation_check, false) };
            } else if animation_layer.is_some() || (cfg!(target_os = "windows") && (config.go_animation.is_some() || config.widget.is_some())) {
                // Animation owns the OLED while it is active.
                // Keep tray/status processing alive, but don't redraw the clock/media over it.
                #[cfg(target_os = "windows")]
                {
                    visualizer_wanted = false;
                }
            } else {
                // Fetch media once a second (before pausing screen): for the title / artist text and for the
                // audio visualizer, which shows while media plays.
                let visualizer_enabled = cfg!(target_os = "windows") && config.audio_visualizer && os.supports_media();
                let playing = if (config.show_media || visualizer_enabled) && !config.animation_playing && config.go_animation.is_none() {
                    os.get_media().map(Media::sanitize)
                } else {
                    None
                };
                let track_since = match &playing {
                    Some(m) => match &media_track_since {
                        Some((title, artist, since)) if *title == m.title && *artist == m.artist => *since,
                        _ => {
                            let now = Instant::now();
                            media_track_since = Some((m.title.clone(), m.artist.clone(), now));
                            now
                        }
                    },
                    None => {
                        media_track_since = None;
                        Instant::now()
                    }
                };
                #[cfg(target_os = "windows")]
                let visualizer_shows = {
                    let track = playing.as_ref().map(|m| (m.title.clone(), m.artist.clone()));
                    visualizer_wanted = visualizer_enabled && playing.is_some() && !visualizer_failed;
                    if !visualizer_wanted {
                        media_banner_until = None;
                    } else if config.show_media && track != last_track {
                        // A new track (or playback started): its title and artist first, then the visualizer.
                        media_banner_until = Some(Instant::now() + MEDIA_BANNER);
                    }
                    last_track = track;
                    visualizer_wanted && media_banner_until.is_none_or(|until| Instant::now() >= until)
                };
                #[cfg(not(target_os = "windows"))]
                let visualizer_shows = false;
                let media = if config.show_media && !visualizer_shows { playing } else { None };
                if visualizer_shows {
                    // The visualizer owns the screen: no clock, no title, no status icon underneath.
                    dev.remove_layers(&time_layers);
                    time_layers.clear();
                    dev.remove_layers(&media_layers);
                    media_layers.clear();
                    last_media = None;
                    last_clock_shift_minute = None;
                    if let Some(id) = notif_layer.take() {
                        dev.remove_layer(id);
                    }
                } else {
                // Update notifications
                if notif_layer.is_none() {
                    notif_update(&mut dev, &mut notif_layer, status_mode, is_connected, notif_expiry);
                }

                // Time. Update the existing clock layer atomically rather than pausing the
                // render thread; a native tray menu can block this UI loop for several seconds.
                // Media and clock own the full screen exclusively. The old
                // 128x24 overlay caused corrupt-looking combinations on OLED.
                let media_visible = false;
                let clock_hidden_for_media = media.is_some() && config.show_media;
                if config.time_mode != ConfigTimeMode::Off && !clock_hidden_for_media {
                    let time_str = match config.time_mode {
                        ConfigTimeMode::Off => unreachable!(),
                        ConfigTimeMode::H24 => time.format("%H:%M:%S").to_string(),
                        ConfigTimeMode::H12 => {
                            let hour=(time.hour()+11)%12+1;
                            let suffix=if config.language==ConfigLanguage::Turkish {
                                if time.hour()<12 {"ÖÖ"}else{"ÖS"}
                            }else if time.hour()<12 {"AM"}else{"PM"};
                            format!("{hour:02}:{:02}:{:02} {suffix}",time.minute(),time.second())
                        },
                    };
                    // Full-canvas Casio cannot safely use random clock movements.
                    let burn_in_mode = if config.clock_style.is_full_screen() {
                        ClockBurnInMode::Off
                    } else { config.clock_burn_in_mode() };
                    if media != last_media {
                        // Media geometry changes the safe clock area; choose a legal position now.
                        last_clock_shift_minute = None;
                    }
                    if burn_in_mode == ClockBurnInMode::Off {
                        clock_offset = (0, 0);
                        last_clock_shift_minute = None;
                    } else {
                        let minute_key = time.timestamp().div_euclid(60);
                        if last_clock_shift_minute != Some(minute_key) {
                            let obstacles = clock_obstacles(
                                &dev,
                                media.as_ref(),
                                notif_layer.is_some(),
                                config.clock_style,
                            );
                            clock_offset = choose_clock_offset(
                                &dev,
                                &time_str,
                                media_visible,
                                burn_in_mode,
                                last_clock_rect,
                                &obstacles,
                                minute_key,
                                config.clock_style,
                            );
                            last_clock_shift_minute = Some(minute_key);
                        }
                    }
                    let clock_layer = DrawLayer::Clock {
                        style: config.clock_style.to_draw(),
                        twelve_hour: config.time_mode == ConfigTimeMode::H12,
                        x_offset: clock_offset.0,
                        y_offset: clock_offset.1,
                        media_visible,
                        turkish: config.language == ConfigLanguage::Turkish,
                    };
                    if let Some(existing_id) = time_layers.first().copied() {
                        match dev.replace_layer(existing_id, clock_layer) {
                            Ok(()) => {}
                            Err(layer) => time_layers = vec![dev.add_layer(layer)],
                        }
                    } else {
                        time_layers = vec![dev.add_layer(clock_layer)];
                    }

                    // Remember the exact bitmap rectangle actually used this second. The strict
                    // mode compares the next minute's placement against this prior position.
                    let (base_x, base_y, bitmap_w, bitmap_h, screen_w, _) =
                        clock_layout(&dev, &time_str, media_visible, config.clock_style);
                    if bitmap_w > 0 && bitmap_h > 0 {
                        let actual_x = if bitmap_w >= screen_w { 0 } else { base_x + clock_offset.0 };
                        let actual_y = base_y + clock_offset.1;
                        last_clock_rect = Some(ClockRect {
                            x: actual_x,
                            y: actual_y,
                            w: bitmap_w.min(screen_w),
                            h: bitmap_h,
                        });
                    }
                } else {
                    // Keep the last occupied clock rectangle while the clock is disabled,
                    // so re-enabling it in strict mode can still avoid that recent pixel area.
                    dev.remove_layers(&time_layers);
                    time_layers.clear();
                    last_clock_shift_minute = None;
                }

                // Media
                // The visible layer state can outlive last_media (for example when
                // media is turned off in Settings). Never retain such stale pixels.
                let media_layers_expected = media.is_some()
                    && (config.time_mode == ConfigTimeMode::Off || clock_hidden_for_media);
                let styled = config.media_style.to_draw().filter(|_| media_layers_expected);
                if let (Some(style), Some(m)) = (styled, &media) {
                    // A media style: one layer, refreshed every second with the new position.
                    let layer = DrawLayer::Media { style, media: Arc::new(media_snapshot(m, track_since)) };
                    let leftover = if media_layers_styled && media_layers.len() == 1 {
                        dev.replace_layer(media_layers[0], layer).err()
                    } else {
                        Some(layer)
                    };
                    if let Some(layer) = leftover {
                        dev.remove_layers(&media_layers);
                        media_layers = vec![dev.add_layer(layer)];
                        media_layers_styled = true;
                    }
                    last_media = media;
                } else if media_layers_styled || media_layers_need_refresh(
                    &media, &last_media, !media_layers.is_empty(), media_layers_expected,
                ) {
                    dev.remove_layers(&media_layers);
                    media_layers.clear();
                    media_layers_styled = false;
                    if let Some(m) = &media {
                        let media_text = format!("{}\n{}", m.title, m.artist);
                        if media_visible {
                            // Two independently sized regions: small clock at the top, metadata
                            // only in the lower band. Text is clipped/truncated in advance so
                            // scrolling and overpainting never collide with the clock.
                            let title: String=m.title.chars().take(40).collect();
                            let artist: String=m.artist.chars().take(40).collect();
                            let text=format!("{}\n{}", title, artist);
                            let mut panel=Bitmap::new(128,20,false);
                            for (index,line) in dev.render_lines_at_size(&text,10.0).iter().take(2).enumerate(){
                                let width=line.w.min(124);
                                let height=line.h.min(10);
                                if width>0 && height>0 {
                                    let clipped=line.crop(0,0,width,height);
                                    panel.blit(&clipped,2,(index*10) as isize,false);
                                }
                            }
                            media_layers=vec![dev.add_layer(DrawLayer::Image{
                                bitmap:Arc::new(panel),x:0,y:39,
                            })];
                        } else if config.time_mode == ConfigTimeMode::Off || clock_hidden_for_media {
                            media_layers = dev.add_text(&media_text, None, Some(12));
                        }
                    }
                    last_media = media;
                }
                }

            }
        }

        // Live OLED mirror of the settings window. In order of preference:
        //  1. the frame of a running Go animation;
        //  2. the frame the render thread is really sending to the base station (live) - a GIF therefore appears
        //     when it is started and disappears when it is stopped, like on the device;
        //  3. without a device frame (not connected, or the base station shows its own volume screen): what the
        //     configured GIF / clock would look like (a preview).
        #[cfg(target_os = "windows")]
        {
            // The mirror and the editor previews are only computed while a settings window is on screen.
            let ui_active = settings_ui::ui_active();
            if ui_active != ui_was_active {
                ui_was_active = ui_active;
                last_preview = None; // drawn afresh when a window appears
                if ui_active {
                    last_preview_tick = ago(Duration::from_secs(1));
                } else {
                    // The window went away: the editor's preview clock stops, and what only the windows needed
                    // (decoded GIF, preview frames, pixel buffers) is dropped.
                    let (screen_w, screen_h) = dev.dimensions();
                    studio_ui_tick(&mut studio_ui, &mut studio_slot, &config, (screen_w, screen_h));
                    preview_gif = None;
                    if studio_apply_due.is_none() {
                        studio_slot.release();
                    }
                    trim_due = Some(Instant::now() + Duration::from_secs(2));
                }
            }
            if trim_due.is_some_and(|due| Instant::now() >= due) {
                trim_due = None;
                if !ui_active {
                    trim_working_set();
                }
            }
            // The outputs of the Media page: listed again every 3 s while the page is on screen (an output that is
            // plugged in or out shows up), on a thread of their own.
            if let Some(rx) = &outputs_scan {
                match rx.try_recv() {
                    Ok(outputs) => {
                        settings_ui::set_audio_outputs(outputs);
                        outputs_scan = None;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => outputs_scan = None,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            } else if ui_active && outputs_scanned.elapsed() >= Duration::from_secs(3) && settings_ui::media_page_visible() {
                outputs_scanned = Instant::now();
                outputs_scan = Some(audio::scan_outputs());
            }
            if ui_active && (last_preview_tick.elapsed() >= Duration::from_millis(40) || force_redraw) {
                last_preview_tick = Instant::now();
                let (screen_w, screen_h) = dev.dimensions();
                studio_ui_tick(&mut studio_ui, &mut studio_slot, &config, (screen_w, screen_h));
                let gif_path = config.animation_path.clone();
                let gif_wanted = config.animation_playing && gif_path.is_some();
                if !gif_wanted || preview_gif.as_ref().is_some_and(|(p, _)| Some(p) != gif_path.as_ref()) {
                    preview_gif = None; // drop the decoded frames once they are not needed (or the file changed)
                }
                // What the OLED really shows (with the pixel shift) comes first, so the mirror never shows more than
                // the screen.
                let (frame, live): (Bitmap, bool) = if let Some(frame) = dev.latest_frame(Duration::from_millis(1500)) {
                    (frame, true)
                } else if let Some(frame) = &go_frame {
                    ((**frame).clone(), oled_available)
                } else if gif_wanted {
                    (gif_preview_screen(&mut preview_gif, &mut studio_slot, &config, screen_w, screen_h), false)
                } else if config.time_mode != ConfigTimeMode::Off && config.go_animation.is_none() && config.widget.is_none() {
                    let clock = dev.clock_screen(
                        config.clock_style.to_draw(),
                        config.time_mode == ConfigTimeMode::H12,
                        config.language == ConfigLanguage::Turkish,
                        clock_offset,
                    );
                    (clock, false)
                } else {
                    (Bitmap::new(screen_w, screen_h, false), false)
                };
                if last_preview.as_ref().is_none_or(|(old, was_live)| *old != frame || *was_live != live) {
                    settings_ui::preview(&frame, live);
                    last_preview = Some((frame, live));
                }
            }
        }
        #[cfg(target_os = "windows")]
        let busy = ui_was_active || studio_apply_due.is_some();
        #[cfg(not(target_os = "windows"))]
        let busy = false;
        sleep(loop_pause(busy, Local::now().timestamp_subsec_millis()));
    }
    #[cfg(target_os = "windows")]
    drop(go_runner);
    // Changes made in the last moments (the same pass as the Quit click, a slider that was still being applied).
    config.last_seen = Some(unix_now());
    save_config(&config);
    // Take the icon out of the notification area now; otherwise Windows leaves a dead icon there until the mouse
    // passes over it.
    unsafe { sdl::SDL_DestroyTray(tray) };
    let dev = dev.stop();
    let left = match config.quit_mode {
        ConfigQuitMode::Screensaver => dev.draw(&Bitmap::new(dev.width, dev.height, false), 0, 0),
        ConfigQuitMode::StockUi => dev.return_to_ui(),
    };
    if let Err(error) = left {
        // The base station was unplugged: there is nothing left to hand over, and quitting must not panic.
        eprintln!("Could not leave the display in its final state: {error:#}");
    }
    // The end of the session may go on now (it waits for this, see `session`).
    #[cfg(target_os = "windows")]
    session::SHUTDOWN.finish();
}

#[cfg(test)]
mod media_layer_state_tests {
    use super::{Media, media_layers_need_refresh};

    #[test]
    fn disable_media_clears_stale_layers_even_when_last_media_is_none() {
        assert!(media_layers_need_refresh(&None, &None, true, false));
        assert!(!media_layers_need_refresh(&None, &None, false, false));
    }

    #[test]
    fn stopped_video_clears_previous_media() {
        let previous = Some(Media::new("Video".into(), "Channel".into()));
        assert!(media_layers_need_refresh(&None, &previous, true, false));
    }

    #[test]
    fn active_media_is_rebuilt_when_layers_are_missing() {
        let media = Some(Media::new("Playing".into(), "Artist".into()));
        assert!(media_layers_need_refresh(&media, &media, false, true));
        assert!(!media_layers_need_refresh(&media, &media, true, true));
    }
}

#[cfg(test)]
mod clock_style_order_tests {
    use super::ConfigClockStyle;

    #[test]
    fn the_gallery_order_and_names_are_the_requested_ones() {
        let names: Vec<&str> = ConfigClockStyle::ALL.iter().map(|s| s.names().0).collect();
        assert_eq!(
            names,
            [
                "Digital Standard",
                "Digital Big",
                "Monochrome Bold",
                "Segment",
                "Casio Digital Dial",
                "Round",
                "Square",
                "Modern Round",
                "Modern Square",
                "Clean Digital",
                "Left Calendar",
                "Right Calendar",
            ]
        );
        // Every style once, and the tray shows the same names.
        for (i, style) in ConfigClockStyle::ALL.iter().enumerate() {
            let name = style.names().0;
            assert!(!ConfigClockStyle::ALL[..i].contains(style), "{name} twice");
            assert_eq!(style.tray_title().to_str().unwrap(), name);
        }
    }
}

#[cfg(all(test, target_os = "windows"))]
mod single_instance_tests {
    use super::another_instance_is_running;

    #[test]
    fn second_call_in_the_same_process_sees_the_mutex() {
        // The first call may already see a GxOled that is running on this machine; whatever it answers, it has
        // created the mutex, so the second one must see it.
        let _ = another_instance_is_running();
        assert!(another_instance_is_running());
    }
}

#[cfg(test)]
mod volume_osd_hold_setting_tests {
    use super::{battery, normalize_volume_osd_hold_ms, Config, ConfigAudioSource, ConfigTheme, DEFAULT_VOLUME_OSD_HOLD_MS, VOLUME_OSD_HOLD_CHOICES_MS};

    #[test]
    fn default_is_two_and_a_half_seconds_and_selectable() {
        assert_eq!(DEFAULT_VOLUME_OSD_HOLD_MS, 2500);
        assert_eq!(Config::default().volume_osd_hold_ms, 2500);
        assert!(VOLUME_OSD_HOLD_CHOICES_MS.contains(&DEFAULT_VOLUME_OSD_HOLD_MS));
        assert_eq!(VOLUME_OSD_HOLD_CHOICES_MS, [1000, 1500, 2000, 2500, 3000, 4000, 5000]);
    }

    #[test]
    fn every_choice_survives_normalisation_and_odd_values_snap_to_the_nearest() {
        for choice in VOLUME_OSD_HOLD_CHOICES_MS {
            assert_eq!(normalize_volume_osd_hold_ms(choice), choice);
        }
        assert_eq!(normalize_volume_osd_hold_ms(0), 1000);
        assert_eq!(normalize_volume_osd_hold_ms(2200), 2000);
        assert_eq!(normalize_volume_osd_hold_ms(2300), 2500);
        assert_eq!(normalize_volume_osd_hold_ms(3500), 3000); // tie: the lower choice wins
        assert_eq!(normalize_volume_osd_hold_ms(60_000), 5000);
    }

    #[test]
    fn a_config_without_the_field_gets_the_default_and_a_stored_value_round_trips() {
        let old = Config::parse_config("show_media = true\n").expect("old config parses");
        assert_eq!(old.volume_osd_hold_ms, 2500);
        let new = Config::parse_config("volume_osd_hold_ms = 4000\n").expect("new config parses");
        assert_eq!(new.volume_osd_hold_ms, 4000);
        let odd = Config::parse_config("volume_osd_hold_ms = 99999\n").expect("odd config parses");
        assert_eq!(odd.volume_osd_hold_ms, 5000);
    }

    #[test]
    fn the_v1_1_settings_have_their_defaults_and_odd_values_are_dropped() {
        let old = Config::parse_config("show_media = true\nui_style = \"Classic\"\ntheme = \"Light\"\n").expect("a v1.0.0 file parses");
        assert!(old.theme == ConfigTheme::Light, "the theme of v1.0.0 stays");
        assert!(old.battery_overlay == battery::BatteryOverlayMode::Off && old.battery_overlay_secs == battery::DEFAULT_SHOW_FOR_SECS);
        assert!(old.audio_source == ConfigAudioSource::Automatic && old.audio_output_id.is_none());
        let new = Config::parse_config(
            "theme = \"Arctic\"\nbattery_overlay = \"OnChange\"\nbattery_overlay_secs = 3\naudio_source = \"Manual\"\n\
             audio_output_id = \"{0.0.0.00000000}.{5f1c4a8e}\"\naudio_output_name = \"Speakers\"\n",
        )
        .expect("a v1.1.0 file parses");
        assert!(new.theme == ConfigTheme::Arctic && new.battery_overlay_secs == 3 && new.audio_source == ConfigAudioSource::Manual);
        assert_eq!((new.audio_output_id.as_deref(), new.audio_output_name.as_deref()), (Some("{0.0.0.00000000}.{5f1c4a8e}"), Some("Speakers")));
        let saved = toml::to_string(&new).expect("saves");
        let back = Config::parse_config(&saved).expect("reads back");
        assert!(back.theme == ConfigTheme::Arctic && back.audio_output_id == new.audio_output_id && back.battery_overlay_secs == 3);
        let odd = Config::parse_config("battery_overlay_secs = 9\naudio_output_id = \"\"\naudio_output_name = \"x\"\n").expect("parses");
        assert_eq!(odd.battery_overlay_secs, battery::DEFAULT_SHOW_FOR_SECS);
        assert!(odd.audio_output_id.is_none() && odd.audio_output_name.is_none(), "an empty ID is none, and so is its name");
        let long = format!("audio_output_id = \"{}\"\n", "x".repeat(600));
        assert!(Config::parse_config(&long).expect("parses").audio_output_id.is_none(), "too long for an endpoint ID");
    }
}

#[cfg(test)]
mod gif_studio_tests {
    use super::*;
    use gxoled_studio::{Dither, Fit, Settings};

    fn temp_gif(name: &str, frames: &[(Bitmap, u32)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gxoled_app_studio_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let refs: Vec<(&Bitmap, u32)> = frames.iter().map(|(b, d)| (b, *d)).collect();
        let path = dir.join("test.gif");
        std::fs::write(&path, gxoled_studio::export::encode_gif(&refs, true).unwrap()).unwrap();
        path
    }

    fn config_for(path: &std::path::Path) -> Config {
        Config { animation_path: Some(path.to_owned()), ..Config::default() }
    }

    #[test]
    fn settings_survive_a_config_round_trip_and_old_configs_get_the_defaults() {
        let custom = Settings {
            fit: Fit::Cover,
            rotate: 270,
            flip_h: true,
            zoom: 1.25,
            offset_x: -12,
            dither: Dither::Atkinson,
            invert: true,
            looping: false,
            speed: 2.5,
            trim_start: 2,
            trim_end: Some(9),
            ..Settings::default()
        };
        let text = toml::to_string(&Config { animation_settings: custom, ..Config::default() }).expect("serialises");
        let back = Config::parse_config(&text).expect("parses");
        assert_eq!(back.animation_settings, custom);
        // The default has `trim_end = None`, which TOML leaves out; it must come back as None.
        let text = toml::to_string(&Config::default()).unwrap();
        assert_eq!(Config::parse_config(&text).unwrap().animation_settings, Settings::default());
        assert_eq!(Config::parse_config("show_media = true\n").unwrap().animation_settings, Settings::default());
    }

    #[test]
    fn hand_edited_settings_are_clamped() {
        let conf = Config::parse_config("[animation_settings]\nzoom = 40.0\nrotate = 91\nthreshold = 200\nspeed = 0.0\n").unwrap();
        assert_eq!((conf.animation_settings.zoom, conf.animation_settings.rotate), (3.0, 90));
        assert_eq!((conf.animation_settings.threshold, conf.animation_settings.speed), (200, 0.1));
    }

    #[test]
    fn the_slot_loads_the_configured_gif_once_and_hands_out_playable_frames() {
        let (mut on, mut off) = (Bitmap::new(128, 64, false), Bitmap::new(128, 64, false));
        on.data.negate();
        off.data.fill(false);
        let path = temp_gif("load", &[(on, 100), (off, 250)]);
        let config = config_for(&path);
        let mut slot = StudioSlot::new();
        let frames = {
            let studio = slot.get(&config, SCREEN_DIMS).expect("loads");
            assert_eq!(studio.frame_count(), 2);
            studio_frames(studio)
        };
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].delay, Some(Duration::from_millis(100)));
        assert_eq!(frames[1].delay, Some(Duration::from_millis(250)));
        assert_eq!((frames[0].bitmap.w, frames[0].bitmap.h), (128, 64));
        assert!(frames[0].bitmap.data.iter().all(|v| v), "white frame stays white");
        assert!(frames[1].bitmap.data.iter().all(|v| !v), "black frame stays black");
        // The same studio instance is returned while the path is unchanged.
        assert!(slot.get(&config, SCREEN_DIMS).is_some());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_configured_settings_are_applied_to_the_frames() {
        let mut half = Bitmap::new(128, 64, false);
        for y in 0..64 {
            for x in 0..64 {
                half.data.set(y * 128 + x, true);
            }
        }
        let path = temp_gif("settings", &[(half, 100)]);
        let mut config = config_for(&path);
        config.animation_settings = Settings { flip_h: true, dither: Dither::Threshold, ..Settings::default() };
        let mut slot = StudioSlot::new();
        let frames = studio_frames(slot.get(&config, SCREEN_DIMS).unwrap());
        let b = &frames[0].bitmap;
        assert!(!b.data[10 * 128 + 10] && b.data[10 * 128 + 120], "the lit half moved to the right");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_missing_or_broken_gif_is_reported_once_and_not_retried() {
        let dir = std::env::temp_dir().join(format!("gxoled_app_studio_{}_broken", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("broken.gif");
        std::fs::write(&path, b"not a gif").unwrap();
        let config = config_for(&path);
        let mut slot = StudioSlot::new();
        assert!(slot.get(&config, SCREEN_DIMS).is_none());
        assert_eq!(slot.failed.as_deref(), Some(path.as_path()));
        // Even if the file becomes valid, the failed path is not re-read until the configuration points elsewhere.
        std::fs::write(&path, gxoled_studio::export::encode_gif(&[(&Bitmap::new(8, 8, true), 100)], true).unwrap()).unwrap();
        assert!(slot.get(&config, SCREEN_DIMS).is_none());
        // Choosing the GIF again (a fresh studio is set) clears the failure.
        let studio = gxoled_studio::Studio::open(path.clone(), Settings::default(), SCREEN_DIMS).unwrap();
        slot.set(studio);
        assert!(slot.failed.is_none() && slot.get(&config, SCREEN_DIMS).is_some());
        // No GIF configured: nothing to hand out and nothing kept.
        assert!(slot.get(&Config::default(), SCREEN_DIMS).is_none());
        assert!(slot.studio.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_idle_studio_gives_its_memory_back() {
        let path = temp_gif("idle", &[(Bitmap::new(128, 64, true), 100)]);
        let config = config_for(&path);
        let mut slot = StudioSlot::new();
        assert!(slot.get(&config, SCREEN_DIMS).is_some());
        slot.release_if_idle();
        assert!(slot.studio.is_some(), "still in use");
        slot.last_used = ago(StudioSlot::IDLE_RELEASE + Duration::from_secs(1));
        slot.release_if_idle();
        assert!(slot.studio.is_none(), "released after being idle");
        // It simply loads again when needed.
        assert!(slot.get(&config, SCREEN_DIMS).is_some());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

#[cfg(test)]
mod welcome_gif_tests {
    use super::*;

    const DAY: i64 = 24 * 60 * 60;

    fn fake_sample() -> Option<PathBuf> {
        Some(PathBuf::from("sample.gif"))
    }

    #[test]
    fn the_first_start_brings_the_sample_with_cover_and_plays_it() {
        let mut c = Config::default();
        welcome_gif_with(&mut c, true, 1000, fake_sample);
        assert_eq!(c.animation_path.as_deref(), Some(Path::new("sample.gif")));
        assert_eq!(c.animation_settings.fit, gxoled_studio::Fit::Cover);
        assert!(c.animation_playing);
        assert_eq!(c.last_seen, Some(1000));
    }

    #[test]
    fn an_ordinary_start_keeps_the_screen_as_it_was() {
        let mut c = Config { last_seen: Some(10 * DAY), animation_path: Some("mine.gif".into()), ..Config::default() };
        welcome_gif_with(&mut c, false, 10 * DAY + 3600, fake_sample);
        assert_eq!(c.animation_path.as_deref(), Some(Path::new("mine.gif")), "the user's own GIF is kept");
        assert!(!c.animation_playing);
        assert_eq!(c.animation_settings.fit, gxoled_studio::Fit::Contain, "the user's settings are kept");
    }

    #[test]
    fn after_a_week_away_the_gif_plays_again_unless_something_else_was_chosen() {
        let mut c = Config { last_seen: Some(0), animation_path: Some("mine.gif".into()), ..Config::default() };
        welcome_gif_with(&mut c, false, 7 * DAY, fake_sample);
        assert!(c.animation_playing);
        let mut c = Config { last_seen: Some(0), go_animation: Some(GoAnimation::Matrix), ..Config::default() };
        welcome_gif_with(&mut c, false, 30 * DAY, fake_sample);
        assert!(!c.animation_playing, "a chosen animation is not replaced");
        let mut c = Config { last_seen: Some(0), widget: Some(widgets::WidgetKind::ScreenMirror), ..Config::default() };
        welcome_gif_with(&mut c, true, 30 * DAY, fake_sample);
        assert!(!c.animation_playing, "a chosen widget is not replaced");
    }

    #[test]
    fn an_upgrade_gets_the_sample_without_playing_it() {
        // Settings of v0.6.2 have no last_seen and no GIF.
        let mut c = Config::default();
        welcome_gif_with(&mut c, false, 5 * DAY, fake_sample);
        assert!(c.animation_path.is_some() && !c.animation_playing);
    }

    #[test]
    fn the_sample_file_is_written_once_and_is_a_gif() {
        let dir = std::env::temp_dir().join(format!("gxoled-sample-{}", std::process::id()));
        let path = install_sample_gif_in(&dir).expect("written");
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"GIF89a") || bytes.starts_with(b"GIF87a"));
        assert_eq!(bytes.len(), SAMPLE_GIF.len());
        assert_eq!(install_sample_gif_in(&dir), Some(path));
        let studio = gxoled_studio::Studio::open(dir.join(SAMPLE_GIF_NAME), gxoled_studio::Settings::default(), SCREEN_DIMS);
        assert!(studio.is_ok(), "GIF Studio opens the sample");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod config_file_tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gxoled_app_config_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn new_settings_show_the_media_centered_and_mirror_at_30_fps() {
        let c = Config::parse_config("").unwrap();
        assert!(c.show_media && c.media_style == ConfigMediaStyle::CenteredStudio && c.screen_mirror.fps == 30);
        // A saved choice stays.
        let c = Config::parse_config("show_media = false\nmedia_style = \"Classic\"\n[screen_mirror]\nfps = 15\n").unwrap();
        assert!(!c.show_media && c.media_style == ConfigMediaStyle::Classic && c.screen_mirror.fps == 15);
    }

    #[test]
    fn a_v080_settings_file_with_removed_names_still_loads() {
        // Minimal Pill, Compact Bar / Ultra Minimal and the system presets were removed in v0.9.0.
        let text = "clock_style = \"MinimalPill\"\nmedia_style = \"UltraMinimal\"\ngo_animation = \"VolumeMeter\"\nlanguage = \"Turkish\"\n";
        let c = Config::parse_config(text).expect("still readable");
        assert!(c.clock_style == ConfigClockStyle::CleanDigital && c.media_style == ConfigMediaStyle::ModernCard);
        assert!(c.go_animation.is_none() && c.language == ConfigLanguage::Turkish);
        let c = Config::parse_config("media_style = \"CompactBar\"\ngo_animation = \"Fireworks\"\n").unwrap();
        assert!(c.media_style == ConfigMediaStyle::ModernCard && c.go_animation == Some(GoAnimation::Fireworks));
        assert!(Config::parse_config("").unwrap().go_animation.is_none(), "a missing key is no animation");
        let saved = toml::to_string(&Config { go_animation: Some(GoAnimation::LavaLamp), ..Config::default() }).unwrap();
        assert_eq!(Config::parse_config(&saved).unwrap().go_animation, Some(GoAnimation::LavaLamp));
    }

    #[test]
    fn a_first_launch_migrates_the_legacy_file_once() {
        let dir = scratch("migrate");
        let (path, legacy) = (dir.join("GxOled").join("config.toml"), dir.join("ggoled_app.toml"));
        std::fs::write(&legacy, "language = \"Turkish\"\n").unwrap();
        let config = Config::load_from(&path, Some(&legacy));
        assert!(config.language == ConfigLanguage::Turkish);
        assert!(path.exists(), "the migrated settings are written to the new location");
        assert!(legacy.exists(), "the old file stays as a backup");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_settings_file_is_kept_and_never_replaced_by_the_legacy_one() {
        let dir = scratch("broken");
        let (path, legacy) = (dir.join("config.toml"), dir.join("ggoled_app.toml"));
        std::fs::write(&legacy, "language = \"Turkish\"\n").unwrap();
        std::fs::write(&path, "language = \"Klingon\"\nclock_style = [oops\n").unwrap();
        let config = Config::load_from(&path, Some(&legacy));
        assert!(config.language == Config::default().language, "defaults, not the legacy settings");
        let backup = dir.join("config.toml.bad");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "language = \"Klingon\"\nclock_style = [oops\n");
        assert!(std::fs::read_to_string(&path).unwrap().contains("Klingon"), "loading alone does not rewrite the file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_that_were_saved_come_back_and_make_no_backup() {
        let dir = scratch("roundtrip");
        let path = dir.join("config.toml");
        let mut config = Config::default();
        config.language = ConfigLanguage::Turkish;
        config.save_to(&path).unwrap();
        assert!(Config::load_from(&path, None).language == ConfigLanguage::Turkish);
        assert!(!dir.join("config.toml.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_at_all_gives_the_defaults() {
        let dir = scratch("empty");
        let config = Config::load_from(&dir.join("config.toml"), Some(&dir.join("ggoled_app.toml")));
        assert!(config.language == Config::default().language);
        assert!(!dir.join("config.toml").exists(), "reading never creates the file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod loop_pause_tests {
    use super::loop_pause;
    use std::time::Duration;

    #[test]
    fn a_busy_loop_runs_at_ten_milliseconds() {
        for subsec in [0, 500, 999] {
            assert_eq!(loop_pause(true, subsec), Duration::from_millis(10));
        }
    }

    #[test]
    fn an_idle_loop_wakes_at_fifty_milliseconds() {
        assert_eq!(loop_pause(false, 0), Duration::from_millis(50));
        assert_eq!(loop_pause(false, 100), Duration::from_millis(50));
        assert_eq!(loop_pause(false, 940), Duration::from_millis(50));
    }

    #[test]
    fn an_idle_loop_never_sleeps_through_the_start_of_a_second() {
        // 20 ms before the next full second it wakes 21 ms later (the +1 ms makes sure the second has changed).
        assert_eq!(loop_pause(false, 980), Duration::from_millis(21));
        assert_eq!(loop_pause(false, 999), Duration::from_millis(2));
        // Never zero, even for an odd clock reading.
        assert!(loop_pause(false, 5000) >= Duration::from_millis(1));
        // Every pass of an idle loop reaches the next second within one extra pass: wake-ups are at most 50 ms apart.
        let mut t = 0u64;
        let mut wakeups = 0;
        while t < 1000 {
            t += loop_pause(false, (t % 1000) as u32).as_millis() as u64;
            wakeups += 1;
        }
        assert!((20..=22).contains(&wakeups), "{wakeups} wake-ups per second");
    }
}

#[cfg(test)]
mod clock_placement_tests {
    use super::*;

    type Layout = (isize, isize, usize, usize, usize, usize);
    const SCREEN: (usize, usize) = (128, 64);

    /// What `clock_layout` gives a digital clock with the bundled font at its default size (16 px) on a 128 x 64
    /// screen: the position of the centred clock and the size of the drawn text.
    fn digital(style: ConfigClockStyle, text: &str) -> Layout {
        let font = TextRenderer::new_pixel_operator();
        let size = if style == ConfigClockStyle::DigitalBold { 16.0 * 1.48 } else { 16.0 };
        let bitmap = font.render_lines_at_size(text, size).into_iter().next().unwrap();
        let w = bitmap.w + if style == ConfigClockStyle::DigitalBold { 1 } else { 0 };
        let line_height = font.line_height_at_size(size);
        ((SCREEN.0 - w.min(SCREEN.0)) as isize / 2, (SCREEN.1 as isize - line_height as isize) / 2, w, bitmap.h, SCREEN.0, SCREEN.1)
    }

    /// The round / square analog clock without media (54 x 54 px, centred).
    const ANALOG: Layout = (37, 5, 54, 54, SCREEN.0, SCREEN.1);

    /// The rectangle a clock of `layout` takes with the offset the search returned.
    fn placed(layout: Layout, offset: (isize, isize)) -> ClockRect {
        ClockRect { x: layout.0 + offset.0, y: layout.1 + offset.1, w: layout.2, h: layout.3 }
    }

    /// `minutes` consecutive minutes of "No overlapping Pixels", each placed against the clock of the minute before.
    /// The first minute follows a clock that stood in the middle, as when the mode is switched on or the clock
    /// style is changed.
    fn run(layout: Layout, style: ConfigClockStyle, minutes: i64) -> Vec<ClockRect> {
        let mut rects = Vec::new();
        let mut previous = Some(placed(layout, (0, 0)));
        for minute in 0..minutes {
            let offset = clock_offset_in(layout, false, ClockBurnInMode::NoOverlap, previous, &[], 20_000 + minute, style);
            let rect = placed(layout, offset);
            rects.push(rect);
            previous = Some(rect);
        }
        rects
    }

    #[test]
    fn the_bundled_font_gives_the_sizes_these_tests_rely_on() {
        assert_eq!(digital(ConfigClockStyle::DigitalOriginal, "12:34:56"), (38, 24, 52, 10, 128, 64));
        assert_eq!(digital(ConfigClockStyle::DigitalBold, "12:34:56"), (25, 20, 78, 15, 128, 64));
        assert_eq!(digital(ConfigClockStyle::DigitalBold, "12:34:56 ÖS"), (11, 20, 105, 18, 128, 64));
    }

    #[test]
    fn clearance_is_the_gap_that_separated_from_asks_for() {
        let a = ClockRect { x: 10, y: 10, w: 20, h: 10 };
        // 12 px to the right, level: exactly the margin.
        let right = ClockRect { x: 42, y: 10, w: 20, h: 10 };
        assert_eq!(a.clearance(right), 12);
        assert!(a.separated_from(right, 12) && !a.separated_from(right, 13));
        // Below and to the right: the larger of the two gaps counts.
        let diagonal = ClockRect { x: 40, y: 40, w: 5, h: 5 };
        assert_eq!(a.clearance(diagonal), 20);
        // Overlapping on both axes is negative, deeper overlap is lower; the order of the arguments does not matter.
        let near = ClockRect { x: 15, y: 12, w: 20, h: 10 };
        let nearer = ClockRect { x: 11, y: 10, w: 20, h: 10 };
        assert!(a.clearance(near) < 0 && a.clearance(nearer) < a.clearance(near));
        assert_eq!(a.clearance(near), near.clearance(a));
    }

    #[test]
    fn the_clearest_positions_are_the_ones_furthest_from_the_previous_clock() {
        let position = |x| make_clock_position(x, 5, 54, 54, 128);
        let previous = position(37).rect;
        let best = clearest_of_previous(vec![position(4), position(30), position(37), position(44), position(70)], previous);
        // 4 and 70 reach equally far to either side, the others lie deeper in the old clock.
        assert_eq!(best.iter().map(|p| p.x).collect::<Vec<_>>(), vec![4, 70]);
        assert!(clearest_of_previous(Vec::new(), previous).is_empty());
    }

    #[test]
    fn the_analog_clock_leaves_the_middle_and_keeps_moving() {
        // 54 x 54 px on a 128 x 64 screen with the 4 px edge guard: only x = 4 and x = 70 are 12 px apart. From the
        // middle the old search found nothing and returned "no offset" every minute, for ever.
        for style in [ConfigClockStyle::AnalogRound, ConfigClockStyle::AnalogSquare] {
            let rects = run(ANALOG, style, 120);
            let xs: Vec<isize> = rects.iter().map(|r| r.x).collect();
            assert!(xs.iter().all(|x| *x == 4 || *x == 70), "{xs:?}");
            // It never stays where it was, and from the second minute on it has the whole 12 px gap again.
            assert_ne!(rects[0], placed(ANALOG, (0, 0)), "still in the middle after the first minute");
            assert!(xs.windows(2).all(|w| w[0] != w[1]), "{xs:?}");
            for pair in rects.windows(2) {
                assert!(pair[1].separated_from(pair[0], 12), "{:?} -> {:?}", pair[0], pair[1]);
            }
        }
    }

    #[test]
    fn the_big_digital_clock_leaves_the_middle_and_keeps_moving() {
        // Digital Big (also with the 12-hour "ÖS" / "PM" suffix) is too large for a 12 px gap from a clock that stands
        // in the middle: the old search stood still there, too.
        for (style, text) in [
            (ConfigClockStyle::DigitalBold, "12:34:56"),
            (ConfigClockStyle::DigitalBold, "12:34:56 ÖS"),
        ] {
            let layout = digital(style, text);
            let rects = run(layout, style, 200);
            assert_ne!(rects[0], placed(layout, (0, 0)), "{text}: still in the middle after the first minute");
            for pair in rects.windows(2) {
                assert_ne!(pair[0], pair[1], "{text}: stood still");
                assert!(pair[1].separated_from(pair[0], 12), "{text}: {:?} -> {:?}", pair[0], pair[1]);
            }
        }
    }

    #[test]
    fn the_standard_digital_clock_keeps_the_full_gap_every_minute() {
        // The usual case (a clock that leaves room) does not need the fallback and is not changed by it.
        for text in ["12:34:56", "12:34:56 AM", "12:34:56 ÖS"] {
            let layout = digital(ConfigClockStyle::DigitalOriginal, text);
            let rects = run(layout, ConfigClockStyle::DigitalOriginal, 300);
            for pair in rects.windows(2) {
                assert!(pair[1].separated_from(pair[0], 12), "{text}: {:?} -> {:?}", pair[0], pair[1]);
            }
            let distinct: std::collections::HashSet<(isize, isize)> = rects.iter().map(|r| (r.x, r.y)).collect();
            assert!(distinct.len() > 10, "{text}: only {} different places in 300 minutes", distinct.len());
        }
    }

    #[test]
    fn no_clock_leaves_the_screen_whatever_the_mode() {
        let layouts = [
            (ANALOG, ConfigClockStyle::AnalogRound),
            (digital(ConfigClockStyle::DigitalOriginal, "12:34:56"), ConfigClockStyle::DigitalOriginal),
            (digital(ConfigClockStyle::DigitalBold, "12:34:56"), ConfigClockStyle::DigitalBold),
            (digital(ConfigClockStyle::DigitalBold, "12:34:56 ÖS"), ConfigClockStyle::DigitalBold),
        ];
        for (layout, style) in layouts {
            for mode in [ClockBurnInMode::Off, ClockBurnInMode::Wide, ClockBurnInMode::NoOverlap] {
                let mut previous = Some(placed(layout, (0, 0)));
                for minute in 0..200 {
                    let offset = clock_offset_in(layout, false, mode, previous, &[], 900 + minute, style);
                    let rect = placed(layout, offset);
                    assert!(rect.x >= 0 && rect.y >= 0, "{rect:?}");
                    assert!(rect.x + rect.w as isize <= SCREEN.0 as isize, "{rect:?}");
                    assert!(rect.y + rect.h as isize <= SCREEN.1 as isize, "{rect:?}");
                    previous = Some(rect);
                }
            }
        }
    }
}

#[cfg(test)]
mod status_icon_tests {
    use super::*;

    const MODES: [StatusNotifyMode; 5] = [
        StatusNotifyMode::Off,
        StatusNotifyMode::Notify,
        StatusNotifyMode::Always,
        StatusNotifyMode::WhenConnected,
        StatusNotifyMode::WhenDisconnected,
    ];

    #[test]
    fn the_icon_follows_the_chosen_mode_on_an_ordinary_clock() {
        for style in [ConfigClockStyle::DigitalOriginal, ConfigClockStyle::DigitalBold, ConfigClockStyle::AnalogRound, ConfigClockStyle::AnalogSquare] {
            for mode in MODES {
                assert!(effective_status_notify(mode, style, false, false) == mode);
            }
        }
    }

    #[test]
    fn the_casio_face_and_every_animation_have_no_icon() {
        for mode in MODES {
            assert!(effective_status_notify(mode, ConfigClockStyle::CasioF91W, false, false) == StatusNotifyMode::Off);
            assert!(effective_status_notify(mode, ConfigClockStyle::DigitalOriginal, true, false) == StatusNotifyMode::Off);
            assert!(effective_status_notify(mode, ConfigClockStyle::CasioF91W, true, false) == StatusNotifyMode::Off);
        }
    }

    #[test]
    fn the_icon_waits_while_the_battery_indicator_shows_the_headset() {
        use gxoled_draw::battery::{Batteries, Headset};
        let headset = Some(Batteries { headset: Some(Headset::Battery(6)), spare: 0 });
        let spare_only = Some(Batteries { headset: None, spare: 8 });
        assert!(battery_corner(headset) && !battery_corner(spare_only) && !battery_corner(None));
        for mode in MODES {
            assert!(effective_status_notify(mode, ConfigClockStyle::DigitalOriginal, false, true) == StatusNotifyMode::Off);
        }
    }
}
