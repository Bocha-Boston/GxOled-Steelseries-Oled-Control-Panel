//! Bridge between the modern windows (`modern_window` + the `gxoled_ui` crate) and the application.
//!
//! Everything here runs on the main (UI) thread, so the state lives in thread-locals. Control ids map to the
//! `MenuEvent`s the tray menu sends too; profiles are read from and written to the files of `profile_files`. If
//! anything here panics, the dispatcher (`settings_ui`) stops using the window for the session and says so.
//!
//! Re-entrancy: no `RefCell` borrow is ever held across a call into `modern_window` or across a modal dialog.

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    sync::mpsc::Sender,
};

use gxoled_lib::Bitmap;
use gxoled_ui::{
    Ui, ids,
    model::{Image, Lang, Page, StudioModel, UiEvent},
    theme::ThemeId,
};

use super::{
    ClockBurnInMode, Config, ConfigAudioSource, ConfigClockStyle, ConfigLanguage, ConfigMediaStyle, ConfigQuitMode, ConfigShiftMode,
    ConfigTheme, ConfigTimeMode, ConfigUiMode, GoAnimation, MenuEvent, StatusNotifyMode,
    audio::OutputInfo,
    battery::BatteryOverlayMode,
    modern_window::{self, Kind},
    profile_files::{self, ProfileEntry},
    shell,
};

// ───────────────────────── state ─────────────────────────

#[derive(Clone, PartialEq)]
struct Snapshot {
    checked: Vec<u32>,
    brightness: Option<u8>,
    running: Option<(GoAnimation, Option<String>)>,
    language: ConfigLanguage,
    theme: ConfigTheme,
    /// What the gallery previews depend on: 12-hour clock, Turkish.
    thumbs_for: (bool, bool),
    /// The output chosen for the visualizer (Manual): endpoint ID and the name it had; `None`: the default output.
    audio_output: Option<(String, Option<String>)>,
}

struct EditorCtx {
    animation: GoAnimation,
    target: PathBuf,
    /// The target is the user's copy of a built-in (not a profile of the user's own).
    builtin: bool,
    /// The name the profile had when the editor opened it (or was last saved).
    name: String,
}

struct Bridge {
    tx: Sender<MenuEvent>,
    language: ConfigLanguage,
    theme: ConfigTheme,
    snapshot: Option<Snapshot>,
    entries: Vec<ProfileEntry>,
    selected: usize,
    qr: Option<Image>,
    connected: bool,
    /// Product name of the connected base station (empty until one is found).
    device_name: String,
    /// The outputs the visualizer can listen to, as last listed (Media page).
    outputs: Vec<OutputInfo>,
    oled: Vec<bool>,
    oled_live: bool,
    studio: StudioModel,
    editor: Option<EditorCtx>,
}

thread_local! {
    static BRIDGE: RefCell<Option<Bridge>> = const { RefCell::new(None) };
    /// A modal dialog is running (its nested message loop could otherwise deliver a second click).
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// The (12-hour, Turkish) the settings window's gallery previews were drawn for.
    static THUMBS_FOR: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
}

fn with_bridge<R>(f: impl FnOnce(&mut Bridge) -> R) -> Option<R> {
    BRIDGE.with(|b| b.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn send(event: MenuEvent) {
    if let Some(tx) = with_bridge(|b| b.tx.clone()) {
        let _ = tx.send(event);
    }
}

fn lang() -> Lang {
    match with_bridge(|b| b.language) {
        Some(ConfigLanguage::Turkish) => Lang::Tr,
        _ => Lang::En,
    }
}

fn t(en: &str, tr: &str) -> String {
    lang().t(en, tr).to_owned()
}

// ───────────────────────── config → UI state ─────────────────────────

fn snapshot(c: &Config) -> Snapshot {
    let mut checked = vec![
        match c.ui_mode {
            ConfigUiMode::Tray => ids::MODE_TRAY,
            ConfigUiMode::Window => ids::MODE_WINDOW,
            ConfigUiMode::Hybrid => ids::MODE_HYBRID,
        },
        clock_style_id(c.clock_style),
        ids::MEDIA_STYLE_BASE + ConfigMediaStyle::ALL.iter().position(|m| *m == c.media_style).unwrap_or(0) as u32,
        match c.time_mode {
            ConfigTimeMode::Off => ids::TIME_OFF,
            ConfigTimeMode::H24 => ids::TIME_24,
            ConfigTimeMode::H12 => ids::TIME_12,
        },
        match c.oled_shift {
            ConfigShiftMode::Off => ids::SHIFT_OFF,
            ConfigShiftMode::Low => ids::SHIFT_LOW,
            ConfigShiftMode::High => ids::SHIFT_HIGH,
        },
        match c.clock_burn_in_mode() {
            ClockBurnInMode::Off => ids::BURN_OFF,
            ClockBurnInMode::Wide => ids::BURN_WIDE,
            ClockBurnInMode::NoOverlap => ids::BURN_NO_OVERLAP,
        },
        match c.status_notify {
            StatusNotifyMode::Off => ids::NOTIFY_OFF,
            StatusNotifyMode::Notify => ids::NOTIFY_NOTIFY,
            StatusNotifyMode::Always => ids::NOTIFY_ALWAYS,
            StatusNotifyMode::WhenConnected => ids::NOTIFY_CONNECTED,
            StatusNotifyMode::WhenDisconnected => ids::NOTIFY_DISCONNECTED,
        },
        match c.battery_overlay {
            BatteryOverlayMode::Off => ids::BATTERY_OFF,
            BatteryOverlayMode::OnChange => ids::BATTERY_CHANGE,
            BatteryOverlayMode::WhenLow => ids::BATTERY_LOW,
            BatteryOverlayMode::Always => ids::BATTERY_ALWAYS,
        },
        // The time of "On change" stays marked in every mode (its row says what it is for).
        ids::BATTERY_SECS_BASE
            + super::battery::SHOW_FOR_CHOICES
                .iter()
                .position(|s| *s == super::battery::normalize_show_for(c.battery_overlay_secs))
                .unwrap_or(0) as u32,
        match c.quit_mode {
            ConfigQuitMode::Screensaver => ids::QUIT_SCREENSAVER,
            ConfigQuitMode::StockUi => ids::QUIT_STOCK_UI,
        },
        ids::VOLUME_HOLD_BASE
            + super::VOLUME_OSD_HOLD_CHOICES_MS
                .iter()
                .position(|ms| *ms == c.volume_osd_hold_ms)
                .unwrap_or(3) as u32,
        match c.language {
            ConfigLanguage::English => ids::LANG_EN,
            ConfigLanguage::Turkish => ids::LANG_TR,
        },
        theme_of(c.theme).id(),
    ];
    checked.extend(gxoled_ui::studio_bind::checked_ids(&c.animation_settings));
    if c.idle_timeout {
        checked.push(ids::IDLE);
    }
    if c.show_media {
        checked.push(ids::MEDIA);
    }
    if c.startup {
        checked.push(ids::STARTUP);
    }
    if c.audio_visualizer {
        checked.push(ids::VISUALIZER);
    }
    checked.push(match c.audio_source {
        ConfigAudioSource::Automatic => ids::AUDIO_SOURCE_AUTO,
        ConfigAudioSource::Manual => ids::AUDIO_SOURCE_MANUAL,
    });
    match c.widget {
        Some(super::widgets::WidgetKind::ScreenMirror) => checked.push(ids::WIDGET_SCREEN_ON),
        Some(super::widgets::WidgetKind::WebcamMirror) => checked.push(ids::WIDGET_WEBCAM_ON),
        Some(super::widgets::WidgetKind::SystemMonitor) => checked.push(ids::WIDGET_MONITOR_ON),
        Some(super::widgets::WidgetKind::Calculator) => checked.push(ids::WIDGET_CALC_ON),
        Some(super::widgets::WidgetKind::Volume) => checked.push(ids::WIDGET_VOLUME_ON),
        None => {}
    }
    checked.extend(super::widgets::ui::checked_ids(&c.screen_mirror, &c.webcam_mirror, &c.monitor, &c.calculator));
    checked.sort_unstable();
    Snapshot {
        checked,
        brightness: c.screen_brightness,
        running: c.go_animation.map(|a| (a, c.go_profile_filename.clone())),
        language: c.language,
        theme: c.theme,
        thumbs_for: (c.time_mode == ConfigTimeMode::H12, c.language == ConfigLanguage::Turkish),
        audio_output: c.audio_output_id.clone().map(|id| (id, c.audio_output_name.clone())),
    }
}

/// One row of the Media page's list of outputs: label, hint, and what choosing it sends (`None`: the default output
/// of Windows).
struct OutputRow {
    label: String,
    hint: Option<String>,
    target: Option<(String, String)>,
}

/// The list of outputs (Media page, Manual): the default output of Windows, every output Windows offers, and the
/// chosen one while it is not connected (so the choice stays visible). Returns the rows and the row of the choice.
fn output_rows(outputs: &[OutputInfo], chosen: Option<&(String, Option<String>)>, tr: bool) -> (Vec<OutputRow>, usize) {
    let t = |en: &str, tr_text: &str| if tr { tr_text.to_owned() } else { en.to_owned() };
    let default_name = outputs.iter().find(|o| o.default).map(|o| o.name.clone());
    let mut rows = vec![OutputRow { label: t("Windows default output", "Windows varsayılan çıkışı"), hint: default_name, target: None }];
    // Room for every output but one (the default row is the first); the chosen one is kept if there are more.
    let room = ids::AUDIO_OUTPUT_MAX as usize - 2;
    let mut shown: Vec<&OutputInfo> = outputs.iter().collect();
    if let Some(at) = chosen.and_then(|(id, _)| shown.iter().position(|o| o.id == *id)).filter(|at| *at >= room) {
        shown.swap(at, room - 1);
    }
    shown.truncate(room);
    rows.extend(shown.iter().map(|o| OutputRow {
        label: o.name.clone(),
        hint: o.default.then(|| t("default", "varsayılan")),
        target: Some((o.id.clone(), o.name.clone())),
    }));
    let selected = match chosen {
        None => 0,
        Some((id, name)) => match shown.iter().position(|o| o.id == *id) {
            Some(at) => at + 1,
            None => {
                let name = name.clone().unwrap_or_else(|| t("The chosen output", "Seçilen çıkış"));
                rows.push(OutputRow { label: name.clone(), hint: Some(t("not connected", "bağlı değil")), target: Some((id.clone(), name)) });
                rows.len() - 1
            }
        },
    };
    (rows, selected)
}

/// Put the list of outputs into the window's model, with its chosen row checked.
fn apply_outputs(ui: &mut Ui, snap: &Snapshot, outputs: &[OutputInfo]) {
    let (rows, selected) = output_rows(outputs, snap.audio_output.as_ref(), snap.language == ConfigLanguage::Turkish);
    ui.model.audio_outputs = rows.into_iter().map(|r| (r.label, r.hint)).collect();
    let range = ids::AUDIO_OUTPUT_BASE..ids::AUDIO_OUTPUT_BASE + ids::AUDIO_OUTPUT_MAX;
    ui.model.checked.retain(|id| !range.contains(id));
    ui.model.checked.push(ids::AUDIO_OUTPUT_BASE + selected as u32);
}

/// The gallery id of a clock style (`ConfigClockStyle::ALL` and `ids::CLOCK_STYLES` share their order).
fn clock_style_id(style: ConfigClockStyle) -> u32 {
    let i = ConfigClockStyle::ALL.iter().position(|s| *s == style).unwrap_or(0);
    ids::CLOCK_STYLES[i]
}

fn bits(b: &Bitmap) -> Vec<bool> {
    let mut px = vec![false; 128 * 64];
    for y in 0..b.h.min(64) {
        for x in 0..b.w.min(128) {
            px[y * 128 + x] = b.data[y * b.w + x];
        }
    }
    px
}

/// Previews of the Clock, Media and System Monitor galleries, drawn with the very code that draws the OLED.
fn thumbnails(twelve_hour: bool, turkish: bool) -> Vec<(u32, Vec<bool>)> {
    use gxoled_draw::{media, monitor};
    let texter = gxoled_draw::TextRenderer::new_pixel_operator();
    let mut out: Vec<(u32, Vec<bool>)> = ConfigClockStyle::ALL
        .iter()
        .map(|style| (clock_style_id(*style), bits(&gxoled_draw::clock_thumbnail(&texter, style.to_draw(), twelve_hour, turkish))))
        .collect();
    let track = media::MediaFrame {
        title: "Midnight City".into(),
        artist: "M83".into(),
        kind: media::MediaKind::Music,
        position_ms: Some(84_000),
        duration_ms: Some(215_000),
        playing: true,
        elapsed_ms: 0,
    };
    for (i, style) in ConfigMediaStyle::ALL.iter().enumerate() {
        let picture = match style.to_draw() {
            Some(s) => media::render(s, &track),
            None => {
                // The classic text: title and artist lines, centred, from y = 12 (as `DrawDevice::add_text` does).
                let mut b = Bitmap::new(128, 64, false);
                let mut y = 12isize;
                for line in texter.render_lines(&format!("{}
{}", track.title, track.artist)) {
                    b.blit(&line, (128 - line.w as isize) / 2, y, false);
                    y += texter.line_height() as isize;
                }
                b
            }
        };
        out.push((ids::MEDIA_STYLE_BASE + i as u32, bits(&picture)));
    }
    let stats = monitor::HwStats {
        cpu_load: Some(38.0),
        cpu_temp: Some(56.0),
        gpu_load: Some(84.0),
        gpu_temp: Some(62.0),
        ram_used_gb: Some(18.4),
        ram_total_gb: Some(32.0),
        ram_load: Some(57.0),
        fps: Some(144.0),
        show_fps: true,
        cpu_history: (0..61).map(|i| 35.0 + 18.0 * (i as f32 / 5.0).sin()).collect(),
        gpu_history: (0..61).map(|i| 62.0 + 25.0 * (i as f32 / 7.0).cos()).collect(),
    };
    for (i, style) in super::widgets::MonitorStyle::ALL.iter().enumerate() {
        out.push((ids::MONITOR_STYLE_BASE + i as u32, bits(&monitor::render(style.to_draw(), &stats))));
    }
    out
}

fn running_index(entries: &[ProfileEntry], running: &Option<(GoAnimation, Option<String>)>) -> Option<usize> {
    let (kind, file) = running.as_ref()?;
    entries.iter().position(|e| e.animation == *kind && e.custom == *file)
}

fn lang_of(l: ConfigLanguage) -> Lang {
    if l == ConfigLanguage::Turkish { Lang::Tr } else { Lang::En }
}

/// The window theme of a config theme (the config file keeps `ConfigTheme`'s own names).
fn theme_of(t: ConfigTheme) -> ThemeId {
    match t {
        ConfigTheme::Light => ThemeId::Light,
        ConfigTheme::Dark => ThemeId::Dark,
        ConfigTheme::Black => ThemeId::Black,
        ConfigTheme::Arctic => ThemeId::Arctic,
        ConfigTheme::Crimson => ThemeId::Crimson,
        ConfigTheme::Violet => ThemeId::Violet,
        ConfigTheme::Sand => ThemeId::Sand,
    }
}

fn config_theme_of(t: ThemeId) -> ConfigTheme {
    match t {
        ThemeId::Light => ConfigTheme::Light,
        ThemeId::Dark => ConfigTheme::Dark,
        ThemeId::Black => ConfigTheme::Black,
        ThemeId::Arctic => ConfigTheme::Arctic,
        ThemeId::Crimson => ConfigTheme::Crimson,
        ThemeId::Violet => ConfigTheme::Violet,
        ThemeId::Sand => ConfigTheme::Sand,
    }
}

/// Push `snap` into a UI model. `follow_running` moves the list selection to the playing profile.
fn apply_snapshot(ui: &mut Ui, snap: &Snapshot, entries: &[ProfileEntry], outputs: &[OutputInfo], follow_running: bool) {
    if ui.model.thumbs.is_empty() || THUMBS_FOR.with(|t| t.get()) != Some(snap.thumbs_for) {
        ui.model.thumbs = thumbnails(snap.thumbs_for.0, snap.thumbs_for.1);
        THUMBS_FOR.with(|t| t.set(Some(snap.thumbs_for)));
    }
    ui.model.checked = snap.checked.clone();
    apply_outputs(ui, snap, outputs);
    ui.model.brightness = snap.brightness;
    ui.model.lang = lang_of(snap.language);
    ui.model.theme = theme_of(snap.theme);
    let running = running_index(entries, &snap.running);
    ui.model.profile_running = running;
    if follow_running {
        if let Some(i) = running {
            ui.model.profile_selected = i;
        }
    }
    ui.invalidate();
}

fn version_label() -> String {
    format!("v{}", super::display_version())
}

fn qr_image() -> Option<Image> {
    let (w, h, px) = shell::load_embedded_qr()?;
    let mut rgba = Vec::with_capacity(px.len() * 4);
    for p in px {
        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
    }
    Some(Image { w, h, rgba })
}

// ───────────────────────── creation / visibility ─────────────────────────

/// Remember the channel and hook the window events. Creates no window.
pub fn init(tx: Sender<MenuEvent>, config: &Config) {
    BRIDGE.with(|b| {
        *b.borrow_mut() = Some(Bridge {
            tx,
            language: config.language,
            theme: config.theme,
            snapshot: Some(snapshot(config)),
            entries: Vec::new(),
            selected: 0,
            qr: None,
            connected: false,
            device_name: String::new(),
            outputs: Vec::new(),
            oled: vec![false; 128 * 64],
            oled_live: true,
            studio: StudioModel::default(),
            editor: None,
        });
    });
    modern_window::install(modern_window::Hooks { on_event, on_modal_tick });
}

static FRAME_TAP: std::sync::OnceLock<gxoled_draw::FrameTap> = std::sync::OnceLock::new();

pub fn set_frame_tap(tap: gxoled_draw::FrameTap) {
    let _ = FRAME_TAP.set(tap);
}

/// The window is being dragged or sized: keep the OLED mirror moving from the render thread's frames.
fn on_modal_tick(kind: Kind) {
    if kind != Kind::Settings {
        return;
    }
    if let Some(frame) = FRAME_TAP.get().and_then(|tap| tap.latest(std::time::Duration::from_millis(1500))) {
        preview(&frame, true);
    }
}

fn settings_title() -> String {
    t("GxOled — Settings", "GxOled — Ayarlar")
}

fn labels(entries: &[ProfileEntry]) -> Vec<String> {
    entries.iter().map(|e| e.label.clone()).collect()
}

fn ensure_settings() -> Result<(), String> {
    if modern_window::exists(Kind::Settings) {
        return Ok(());
    }
    let built = with_bridge(|b| {
        b.entries = profile_files::entries(lang() == Lang::Tr);
        if b.qr.is_none() {
            b.qr = qr_image();
        }
        let mut ui = Ui::new();
        ui.model.version = version_label();
        ui.model.qr = b.qr.clone();
        ui.model.connected = b.connected;
        if !b.device_name.is_empty() {
            ui.model.device_name = b.device_name.clone();
        }
        ui.model.profiles = labels(&b.entries);
        ui.model.profile_selected = b.selected.min(b.entries.len().saturating_sub(1));
        ui.model.set_oled_bitmap(b.oled.iter().copied());
        ui.model.oled_live = b.oled_live;
        ui.model.studio = b.studio.clone();
        if let Some(s) = b.snapshot.clone() {
            apply_snapshot(&mut ui, &s, &b.entries, &b.outputs, true);
        }
        (ui, theme_of(b.theme))
    });
    let Some((ui, theme)) = built else {
        return Err("the settings window is not initialised".to_owned());
    };
    modern_window::create(Kind::Settings, &settings_title(), theme, ui)
}

pub fn open() -> Result<(), String> {
    ensure_settings()?;
    modern_window::show(Kind::Settings);
    Ok(())
}

pub fn failed() -> bool {
    modern_window::failed()
}

/// Mark the modern UI as unusable (a panic was caught outside a window procedure).
pub fn mark_failed() {
    modern_window::mark_failed();
}

// ───────────────────────── updates from the application ─────────────────────────

pub fn sync(config: &Config) {
    let snap = snapshot(config);
    let changed = with_bridge(|b| {
        if b.snapshot.as_ref() == Some(&snap) {
            None
        } else {
            let running_changed = b.snapshot.as_ref().map(|s| &s.running) != Some(&snap.running);
            b.snapshot = Some(snap.clone());
            Some((b.entries.clone(), b.outputs.clone(), running_changed))
        }
    })
    .flatten();
    let Some((entries, outputs, running_changed)) = changed else { return };
    modern_window::with_ui(Kind::Settings, |ui| apply_snapshot(ui, &snap, &entries, &outputs, running_changed));
    modern_window::with_ui(Kind::Editor, |ui| {
        ui.model.lang = lang_of(snap.language);
        ui.model.theme = theme_of(snap.theme);
        ui.invalidate();
    });
}

pub fn localize(language: ConfigLanguage) {
    with_bridge(|b| b.language = language);
    modern_window::set_title(Kind::Settings, &settings_title());
    let title = editor_title();
    modern_window::set_title(Kind::Editor, &title);
    for kind in [Kind::Settings, Kind::Editor] {
        modern_window::with_ui(kind, |ui| {
            ui.model.lang = lang_of(language);
            ui.invalidate();
        });
    }
}

pub fn set_theme(theme: ConfigTheme) {
    with_bridge(|b| b.theme = theme);
    let theme = theme_of(theme);
    for kind in [Kind::Settings, Kind::Editor] {
        modern_window::with_ui(kind, |ui| {
            ui.model.theme = theme;
            ui.invalidate();
        });
        modern_window::apply_theme(kind, theme);
    }
}

pub fn set_connected(connected: bool) {
    with_bridge(|b| b.connected = connected);
    modern_window::with_ui(Kind::Settings, |ui| {
        ui.model.connected = connected;
        ui.invalidate();
    });
}

/// Name of the base station that was found (shown in the header while connected).
pub fn set_device_name(name: &str) {
    with_bridge(|b| b.device_name = name.to_owned());
    modern_window::with_ui(Kind::Settings, |ui| {
        ui.model.device_name = name.to_owned();
        ui.invalidate();
    });
}

/// Show `bitmap` in the OLED mirror. `live` = it is the frame the base station really shows (the panel is then
/// titled "Live OLED", otherwise "OLED preview").
pub fn preview(bitmap: &Bitmap, live: bool) {
    if bitmap.w != 128 || bitmap.h != 64 {
        return;
    }
    with_bridge(|b| {
        for (dst, src) in b.oled.iter_mut().zip(bitmap.data.iter()) {
            *dst = src;
        }
        b.oled_live = live;
    });
    if !modern_window::is_visible(Kind::Settings) {
        return;
    }
    modern_window::with_ui(Kind::Settings, |ui| {
        ui.model.set_oled_bitmap(bitmap.data.iter());
        if ui.model.oled_live != live {
            ui.model.oled_live = live;
            ui.invalidate(); // the panel title changes: needs a full render, not just the mirror
        }
    });
    modern_window::present_oled(Kind::Settings);
}

/// The outputs the visualizer can listen to (listed by `audio::scan_outputs`); the window is redrawn when they
/// changed.
pub fn set_audio_outputs(outputs: Vec<OutputInfo>) {
    let changed = with_bridge(|b| {
        if b.outputs == outputs {
            return None;
        }
        b.outputs = outputs.clone();
        b.snapshot.clone()
    })
    .flatten();
    let Some(snap) = changed else { return };
    modern_window::with_ui(Kind::Settings, |ui| {
        apply_outputs(ui, &snap, &outputs);
        ui.invalidate();
    });
}

/// `true` while the settings window is on screen showing the Media page (where the outputs are listed).
pub fn media_page_visible() -> bool {
    modern_window::is_visible(Kind::Settings) && modern_window::with_ui(Kind::Settings, |ui| ui.model.page == Page::Media).unwrap_or(false)
}

/// `true` while the settings window is on screen showing the GIF Studio page.
pub fn studio_page_visible() -> bool {
    modern_window::is_visible(Kind::Settings)
        && modern_window::with_ui(Kind::Settings, |ui| ui.model.page == Page::GifStudio).unwrap_or(false)
}

/// The animated previews of `old` carried over into the new editor state.
fn keep_preview(mut new: StudioModel, old: StudioModel) -> StudioModel {
    new.source = old.source;
    new.mono = old.mono;
    new.mono_w = old.mono_w;
    new.mono_h = old.mono_h;
    new
}

/// Replace the editor's controls (name, sliders, status). The animated previews are kept.
pub fn set_studio_state(state: StudioModel) {
    with_bridge(|b| {
        let old = std::mem::take(&mut b.studio);
        b.studio = keep_preview(state.clone(), old);
    });
    modern_window::with_ui(Kind::Settings, |ui| {
        let old = std::mem::take(&mut ui.model.studio);
        ui.model.studio = keep_preview(state, old);
        ui.invalidate();
    });
}

/// Show the previewed frame (source picture + its 1-bit result) in the editor; only those regions are repainted.
pub fn set_studio_preview(source: Option<Image>, mono: &Bitmap) {
    // Only called while the page is on screen, so the window's own model is the one that matters: no second copy
    // of the picture is kept in the bridge (a new window is built from the editor state alone), and the pixel
    // buffer of the previous frame is reused.
    if !modern_window::is_visible(Kind::Settings) {
        return;
    }
    modern_window::with_ui(Kind::Settings, |ui| {
        let st = &mut ui.model.studio;
        st.source = source;
        st.mono.clear();
        st.mono.extend(mono.data.iter());
        st.mono_w = mono.w;
        st.mono_h = mono.h;
    });
    modern_window::present_oled(Kind::Settings);
}

/// `true` while any modern window (settings or profile editor) is on screen.
pub fn any_visible() -> bool {
    modern_window::is_visible(Kind::Settings) || modern_window::is_visible(Kind::Editor)
}

// ───────────────────────── events from the windows ─────────────────────────

fn on_event(kind: Kind, event: UiEvent) {
    if BUSY.with(|b| b.get()) {
        return;
    }
    match (kind, event) {
        (Kind::Settings, UiEvent::Brightness(v)) => send(MenuEvent::SetBrightness(v)),
        (Kind::Settings, UiEvent::Slider(id, v)) => send(MenuEvent::StudioSlider(id, v)),
        (Kind::Settings, UiEvent::ProfileSelected(row)) => {
            with_bridge(|b| b.selected = row);
        }
        (Kind::Settings, UiEvent::Action(id)) => settings_action(id),
        (Kind::Settings, UiEvent::CalcKey(c)) => send(MenuEvent::CalcKey(c)),
        (Kind::Editor, UiEvent::Action(id)) => editor_action(id),
        _ => {}
    }
}

/// Control id → the event the tray menu sends for the same setting.
fn menu_event_for(id: u32) -> Option<MenuEvent> {
    if let Some(theme) = ThemeId::from_id(id) {
        return Some(MenuEvent::SetTheme(config_theme_of(theme)));
    }
    Some(match id {
        ids::MODE_TRAY => MenuEvent::SetUiMode(ConfigUiMode::Tray),
        ids::MODE_WINDOW => MenuEvent::SetUiMode(ConfigUiMode::Window),
        ids::MODE_HYBRID => MenuEvent::SetUiMode(ConfigUiMode::Hybrid),
        ids::STYLE_DIGITAL => MenuEvent::SetClockStyle(ConfigClockStyle::DigitalOriginal),
        ids::STYLE_DIGITAL_BOLD => MenuEvent::SetClockStyle(ConfigClockStyle::DigitalBold),
        ids::STYLE_ANALOG_ROUND => MenuEvent::SetClockStyle(ConfigClockStyle::AnalogRound),
        ids::STYLE_ANALOG_SQUARE => MenuEvent::SetClockStyle(ConfigClockStyle::AnalogSquare),
        ids::STYLE_CASIO => MenuEvent::SetClockStyle(ConfigClockStyle::CasioF91W),
        id if ids::CLOCK_STYLES.contains(&id) => {
            MenuEvent::SetClockStyle(ConfigClockStyle::ALL[ids::CLOCK_STYLES.iter().position(|s| *s == id).unwrap_or(0)])
        }
        id if (ids::MEDIA_STYLE_BASE..ids::MEDIA_STYLE_BASE + ids::MEDIA_STYLE_COUNT).contains(&id) => {
            MenuEvent::SetMediaStyle(ConfigMediaStyle::ALL[(id - ids::MEDIA_STYLE_BASE) as usize])
        }
        ids::TIME_OFF => MenuEvent::SetTimeMode(ConfigTimeMode::Off),
        ids::TIME_24 => MenuEvent::SetTimeMode(ConfigTimeMode::H24),
        ids::TIME_12 => MenuEvent::SetTimeMode(ConfigTimeMode::H12),
        ids::LANG_EN => MenuEvent::SetLanguage(ConfigLanguage::English),
        ids::LANG_TR => MenuEvent::SetLanguage(ConfigLanguage::Turkish),
        ids::QUIT => MenuEvent::Quit,
        ids::STARTUP => MenuEvent::ToggleStartupFromWindow,
        ids::GIF_ADD => MenuEvent::OpenGifPickerFromWindow,
        ids::GIF_TOGGLE => MenuEvent::ToggleGifFromWindow,
        ids::ANIM_STOP => MenuEvent::SetGoAnimation(None),
        ids::SHIFT_OFF => MenuEvent::SetShiftMode(ConfigShiftMode::Off),
        ids::SHIFT_LOW => MenuEvent::SetShiftMode(ConfigShiftMode::Low),
        ids::SHIFT_HIGH => MenuEvent::SetShiftMode(ConfigShiftMode::High),
        ids::BURN_OFF => MenuEvent::SetClockBurnInMode(ClockBurnInMode::Off),
        ids::BURN_WIDE => MenuEvent::SetClockBurnInMode(ClockBurnInMode::Wide),
        ids::BURN_NO_OVERLAP => MenuEvent::SetClockBurnInMode(ClockBurnInMode::NoOverlap),
        ids::NOTIFY_OFF => MenuEvent::SetStatusNotifyMode(StatusNotifyMode::Off),
        ids::NOTIFY_NOTIFY => MenuEvent::SetStatusNotifyMode(StatusNotifyMode::Notify),
        ids::NOTIFY_ALWAYS => MenuEvent::SetStatusNotifyMode(StatusNotifyMode::Always),
        ids::NOTIFY_CONNECTED => MenuEvent::SetStatusNotifyMode(StatusNotifyMode::WhenConnected),
        ids::NOTIFY_DISCONNECTED => MenuEvent::SetStatusNotifyMode(StatusNotifyMode::WhenDisconnected),
        ids::BATTERY_OFF => MenuEvent::SetBatteryOverlay(BatteryOverlayMode::Off),
        ids::BATTERY_CHANGE => MenuEvent::SetBatteryOverlay(BatteryOverlayMode::OnChange),
        ids::BATTERY_LOW => MenuEvent::SetBatteryOverlay(BatteryOverlayMode::WhenLow),
        ids::BATTERY_ALWAYS => MenuEvent::SetBatteryOverlay(BatteryOverlayMode::Always),
        ids::QUIT_SCREENSAVER => MenuEvent::SetQuitMode(ConfigQuitMode::Screensaver),
        ids::QUIT_STOCK_UI => MenuEvent::SetQuitMode(ConfigQuitMode::StockUi),
        ids::IDLE => MenuEvent::ToggleIdleFromWindow,
        ids::MEDIA => MenuEvent::ToggleMediaFromWindow,
        ids::VISUALIZER => MenuEvent::ToggleVisualizer,
        ids::AUDIO_SOURCE_AUTO => MenuEvent::SetAudioSource(ConfigAudioSource::Automatic),
        ids::AUDIO_SOURCE_MANUAL => MenuEvent::SetAudioSource(ConfigAudioSource::Manual),
        ids::WIDGET_SCREEN => MenuEvent::ToggleWidget(super::widgets::WidgetKind::ScreenMirror),
        ids::WIDGET_WEBCAM => MenuEvent::ToggleWidget(super::widgets::WidgetKind::WebcamMirror),
        ids::WIDGET_MONITOR => MenuEvent::ToggleWidget(super::widgets::WidgetKind::SystemMonitor),
        ids::WIDGET_CALC => MenuEvent::ToggleWidget(super::widgets::WidgetKind::Calculator),
        ids::WIDGET_VOLUME => MenuEvent::ToggleWidget(super::widgets::WidgetKind::Volume),
        // The keypad's one parenthesis key opens or closes ('p', see `native::calc_key_of`).
        id if ids::calc_key(id) == Some('(') => MenuEvent::CalcKey('p'),
        id if ids::calc_key(id).is_some() => MenuEvent::CalcKey(ids::calc_key(id).unwrap_or('C')),
        id if ids::is_widget_setting(id) => MenuEvent::WidgetSetting(id),
        id if (ids::VOLUME_HOLD_BASE..ids::VOLUME_HOLD_BASE + super::VOLUME_OSD_HOLD_CHOICES_MS.len() as u32).contains(&id) => {
            MenuEvent::SetVolumeOsdHold(super::VOLUME_OSD_HOLD_CHOICES_MS[(id - ids::VOLUME_HOLD_BASE) as usize])
        }
        id if (ids::BATTERY_SECS_BASE..ids::BATTERY_SECS_BASE + super::battery::SHOW_FOR_CHOICES.len() as u32).contains(&id) => {
            MenuEvent::SetBatteryOverlaySecs(super::battery::SHOW_FOR_CHOICES[(id - ids::BATTERY_SECS_BASE) as usize])
        }
        _ => return None,
    })
}

fn settings_action(id: u32) {
    if let Some(event) = menu_event_for(id) {
        send(event);
        return;
    }
    if ids::is_studio_action(id) {
        send(MenuEvent::StudioAction(id));
        return;
    }
    if (ids::AUDIO_OUTPUT_BASE..ids::AUDIO_OUTPUT_BASE + ids::AUDIO_OUTPUT_MAX).contains(&id) {
        // The row's output, from the list the window shows.
        let target = with_bridge(|b| {
            let chosen = b.snapshot.as_ref().and_then(|s| s.audio_output.clone());
            let (rows, _) = output_rows(&b.outputs, chosen.as_ref(), b.language == ConfigLanguage::Turkish);
            rows.into_iter().nth((id - ids::AUDIO_OUTPUT_BASE) as usize).map(|r| r.target)
        })
        .flatten();
        if let Some(target) = target {
            send(MenuEvent::SetAudioOutput(target));
        }
        return;
    }
    match id {
        ids::GITHUB => shell::open_github(),
        ids::KOFI => shell::open_kofi(),
        ids::PROFILE_SELECT => profile_use(),
        ids::PROFILE_EDIT => profile_edit(),
        ids::PROFILE_NEW => profile_new(),
        ids::PROFILE_IMPORT => profile_import(),
        ids::PROFILE_EXPORT => profile_export(),
        ids::PROFILE_DELETE => profile_delete(),
        _ => {}
    }
}

// ───────────────────────── modal dialogs ─────────────────────────

/// Run a blocking dialog with the owning window disabled and further clicks ignored.
fn modal<R>(kind: Kind, f: impl FnOnce() -> R) -> R {
    BUSY.with(|b| b.set(true));
    modern_window::set_enabled(kind, false);
    let r = f();
    modern_window::set_enabled(kind, true);
    BUSY.with(|b| b.set(false));
    modern_window::show(kind);
    r
}

fn pick_json(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).add_filter("JSON profile", &["json"]).pick_file()
}

fn save_json(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter("JSON profile", &["json"])
        .set_file_name("gxoled-profile.json")
        .save_file()
}

// ───────────────────────── profile list ─────────────────────────

fn selected_entry() -> Option<ProfileEntry> {
    let row = modern_window::with_ui(Kind::Settings, |ui| ui.model.profile_selected)?;
    with_bridge(|b| b.entries.get(row).cloned()).flatten()
}

/// Reload the profile files and select `select` (a custom file name) or keep the current row.
fn refresh_profiles(select: Option<String>) {
    let entries = profile_files::entries(lang() == Lang::Tr);
    let current = modern_window::with_ui(Kind::Settings, |ui| ui.model.profile_selected);
    let (running, remembered) = with_bridge(|b| {
        b.entries = entries.clone();
        (b.snapshot.as_ref().and_then(|s| running_index(&entries, &s.running)), b.selected)
    })
    .unwrap_or((None, 0));
    let wanted = select
        .and_then(|name| entries.iter().position(|e| e.custom.as_deref() == Some(name.as_str())))
        .unwrap_or_else(|| current.unwrap_or(remembered).min(entries.len().saturating_sub(1)));
    with_bridge(|b| b.selected = wanted);
    modern_window::with_ui(Kind::Settings, |ui| {
        ui.model.profiles = labels(&entries);
        ui.model.profile_selected = wanted;
        ui.model.profile_running = running;
        ui.invalidate();
    });
}

fn profile_use() {
    if let Some(entry) = selected_entry() {
        send(MenuEvent::SetGoProfile(entry.animation, entry.custom));
    }
}

fn profile_edit() {
    let Some(entry) = selected_entry() else { return };
    let Some(target) = profile_files::path_of(&entry) else { return };
    let content = std::fs::read_to_string(&target).unwrap_or_else(|_| profile_files::default_text(entry.animation).to_owned());
    open_editor(entry, target, profile_files::pretty_json(&content));
}

/// "New" always opens a clean profile named "New Profile", whatever is selected in the list.
fn profile_new() {
    let Some((name, target)) = profile_files::unique_name() else {
        shell::error_box("New Profile", &t("Unable to allocate a custom profile filename", "Özel profil dosya adı ayrılamadı"));
        return;
    };
    // Only a proposed file name: nothing is created until the user saves a valid profile.
    let fresh = ProfileEntry { label: crate::profiles::NEW_PROFILE_NAME.to_owned(), animation: GoAnimation::Custom, custom: Some(name) };
    open_editor(fresh, target, crate::profiles::NEW_PROFILE.to_owned());
}

fn profile_import() {
    let Some(path) = modal(Kind::Settings, || pick_json(&t("Import profile", "Profil içe aktar"))) else { return };
    let imported = std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|text| profile_files::create_from_text(&text, &profile_files::stem_of(&path)));
    match imported {
        Ok((_, name, notes)) => {
            refresh_profiles(Some(name));
            if !notes.is_empty() {
                // Imported, but not all of it: say what was left out and why.
                let title = t("Profile imported", "Profil içe aktarıldı");
                let head = t("These parts cannot run in GxOled and were left out:", "Şu bölümler GxOled'de çalışamadığı için çıkarıldı:");
                modal(Kind::Settings, || {
                    rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Info)
                        .set_title(&title)
                        .set_description(&format!("{head}\n\n• {}", notes.join("\n• ")))
                        .show()
                });
            }
        }
        Err(err) => shell::error_box(&t("Import failed", "İçe aktarma başarısız"), &err),
    }
}

fn profile_export() {
    let Some(entry) = selected_entry() else { return };
    let text = profile_files::path_of(&entry)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| profile_files::default_text(entry.animation).to_owned());
    let Some(path) = modal(Kind::Settings, || save_json(&t("Export profile", "Profili dışa aktar"))) else { return };
    if let Err(err) = std::fs::write(path, profile_files::pretty_json(&text)) {
        shell::error_box(&t("Export failed", "Dışa aktarma başarısız"), &err.to_string());
    }
}

fn profile_delete() {
    let Some(entry) = selected_entry() else { return };
    if entry.custom.is_none() {
        shell::error_box("GxOled", &t("Built-in profiles cannot be deleted", "Yerleşik profiller silinemez"));
        return;
    }
    if let Some(path) = profile_files::path_of(&entry) {
        if let Err(err) = std::fs::remove_file(path) {
            shell::error_box("GxOled", &err.to_string());
            return;
        }
    }
    let was_running = with_bridge(|b| {
        b.snapshot
            .as_ref()
            .and_then(|s| s.running.as_ref())
            .is_some_and(|(kind, file)| *kind == entry.animation && *file == entry.custom)
    })
    .unwrap_or(false);
    if was_running {
        send(MenuEvent::SetGoAnimation(None));
    }
    refresh_profiles(None);
}

// ───────────────────────── editor ─────────────────────────

fn editor_title() -> String {
    "GxOled — Advanced Animation Editor".to_owned()
}

fn set_status(message: String, ok: bool) {
    modern_window::with_ui(Kind::Editor, |ui| {
        ui.model.editor_status = message;
        ui.model.editor_status_ok = ok;
        ui.invalidate();
    });
}

/// The name the editor shows for a profile: its config_name, else the list label (built-ins: their name).
fn display_name(entry: &ProfileEntry, content: &str) -> String {
    if entry.custom.is_none() {
        // A built-in keeps its own name; typing another one saves a copy under that name.
        let (en, tr) = entry.animation.names();
        return if lang() == Lang::Tr { tr } else { en }.to_owned();
    }
    crate::profiles::name_of(content).unwrap_or_else(|| entry.label.clone())
}

fn open_editor(entry: ProfileEntry, target: PathBuf, content: String) {
    let (theme, snap) = with_bridge(|b| (theme_of(b.theme), b.snapshot.clone())).unwrap_or((ThemeId::Dark, None));
    if !modern_window::exists(Kind::Editor) {
        let mut ui = Ui::new();
        if let Some(s) = &snap {
            ui.model.lang = lang_of(s.language);
        }
        if let Err(err) = modern_window::create(Kind::Editor, &editor_title(), theme, ui) {
            eprintln!("GxOled profile editor failed: {err}");
            shell::error_box("GxOled", &format!("{}\n\n{err}", t("The profile editor could not be opened.", "Profil düzenleyici açılamadı.")));
            return;
        }
    }
    let name = display_name(&entry, &content);
    with_bridge(|b| b.editor = Some(EditorCtx { animation: entry.animation, target, builtin: entry.custom.is_none(), name: name.clone() }));
    modern_window::with_ui(Kind::Editor, |ui| {
        ui.model.editor_title = name.clone();
        ui.model.editor_status.clear();
        ui.model.editor_status_ok = true;
        ui.invalidate();
    });
    modern_window::set_title(Kind::Editor, &format!("GxOled — {name}"));
    modern_window::editor_set_name(&name);
    modern_window::editor_set_text(&content);
    modern_window::show(Kind::Editor);
    modern_window::editor_focus();
}

fn editor_action(id: u32) {
    match id {
        ids::EDITOR_SAVE => editor_apply(false),
        ids::EDITOR_RESET => editor_apply(true),
        ids::EDITOR_FORMAT => editor_format(),
        ids::EDITOR_IMPORT => editor_import(),
        ids::EDITOR_EXPORT => editor_export(),
        _ => {}
    }
}

/// Current text, validated as a profile.
fn editor_valid_text() -> Result<(String, GoAnimation), String> {
    let text = modern_window::editor_text().ok_or_else(|| t("The editor is not available", "Düzenleyici kullanılamıyor"))?;
    if text.len() > crate::profiles::MAX_BYTES {
        return Err(t("Profile must be smaller than 64 KiB", "Profil 64 KiB'den küçük olmalı"));
    }
    let kind = profile_files::validate(&text)?;
    Ok((text, kind))
}

/// Save (or reset) the profile in the editor and run it.
///
/// - A profile of the user's is saved where it is, with the name from the name field (`config_name`).
/// - A built-in is saved as the user's copy of it (`profiles/<name>.json`, Reset brings back the original) while
///   it stays that animation under its own name. Typing another name, or making another widget the first one,
///   saves a new profile of the user's instead and leaves the built-in alone.
fn editor_apply(reset: bool) {
    let Some(ctx) = with_bridge(|b| b.editor.as_ref().map(|e| (e.animation, e.target.clone(), e.builtin, e.name.clone()))).flatten() else {
        return;
    };
    let (animation, target, builtin, old_name) = ctx;
    let typed = modern_window::editor_name().map(|n| crate::profiles::clean_name(&n)).unwrap_or_default();
    let name = if typed.is_empty() { old_name.clone() } else { typed };
    let content = if reset {
        if builtin { profile_files::default_text(animation).to_owned() } else { crate::profiles::NEW_PROFILE.to_owned() }
    } else {
        match editor_valid_text() {
            Ok((text, _)) => text,
            Err(err) => return set_status(err, false),
        }
    };
    let kind = match profile_files::validate(&content) {
        Ok(k) => k,
        Err(err) => return set_status(err, false),
    };
    // Where it goes.
    let as_copy = builtin && !reset && (name != old_name || kind != crate::profiles::kind_of(&serde_json::from_str(profile_files::default_text(animation)).unwrap_or_default()));
    let (target, builtin) = if as_copy {
        match profile_files::unique_name() {
            Some((_, path)) => (path, false),
            None => return set_status(t("Unable to allocate a custom profile filename", "Özel profil dosya adı ayrılamadı"), false),
        }
    } else {
        (target, builtin)
    };
    let content = if builtin { content } else { crate::profiles::with_name(&content, &name) };
    // The name can make a profile near the size limit too long: check again what is written.
    if let Err(err) = profile_files::validate(&content) {
        return set_status(err, false);
    }
    let written = if reset && builtin {
        // A built-in resets by removing the user's copy.
        match std::fs::remove_file(&target) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&target, content.as_bytes()))
    };
    if let Err(err) = written {
        return set_status(err.to_string(), false);
    }
    let run_as = if builtin { animation } else { kind };
    with_bridge(|b| b.editor = Some(EditorCtx { animation: run_as, target: target.clone(), builtin, name: name.clone() }));
    // The text stays as the user wrote it (only the name may have changed); Reset shows the formatted template.
    modern_window::editor_set_text(&if reset { profile_files::pretty_json(&content) } else { content.clone() });
    modern_window::editor_set_name(&name);
    modern_window::set_title(Kind::Editor, &format!("GxOled — {name}"));
    modern_window::with_ui(Kind::Editor, |ui| {
        ui.model.editor_title = name.clone();
        ui.invalidate();
    });
    let file = if builtin { None } else { target.file_name().and_then(|x| x.to_str()).map(str::to_owned) };
    send(MenuEvent::SetGoProfile(run_as, file.clone()));
    refresh_profiles(file);
    set_status(
        if reset {
            t("Reset to the starter template and applied.", "Başlangıç şablonuna döndürüldü ve uygulandı.")
        } else if as_copy {
            t("Saved as a new profile of yours and applied; the built-in is unchanged.", "Sizin yeni profiliniz olarak kaydedildi ve uygulandı; yerleşik profil değişmedi.")
        } else {
            t("Saved and applied.", "Kaydedildi ve uygulandı.")
        },
        true,
    );
}

fn editor_format() {
    match editor_valid_text() {
        Ok((text, _)) => match serde_json::from_str::<serde_json::Value>(&text).and_then(|v| serde_json::to_string_pretty(&v)) {
            Ok(pretty) => {
                modern_window::editor_set_text(&pretty);
                set_status(t("Valid profile — formatted.", "Geçerli profil — biçimlendirildi."), true);
            }
            Err(err) => set_status(err.to_string(), false),
        },
        Err(err) => set_status(err, false),
    }
}

fn editor_import() {
    let Some(path) = modal(Kind::Editor, || pick_json(&t("Import JSON", "JSON içe aktar"))) else { return };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(err) => return set_status(err.to_string(), false),
    };
    match crate::profiles::sanitize_import(&text, &profile_files::stem_of(&path)) {
        Ok((clean, notes)) => {
            if let Some(name) = crate::profiles::name_of(&clean) {
                modern_window::editor_set_name(&name);
            }
            modern_window::editor_set_text(&clean);
            let done = t("Imported — press Save & Apply to keep it.", "İçe aktarıldı — saklamak için Kaydet ve Uygula'ya basın.");
            let left_out = t("Left out:", "Çıkarılanlar:");
            set_status(if notes.is_empty() { done } else { format!("{done} {left_out} {}", notes.join("; ")) }, true);
        }
        Err(err) => set_status(err, false),
    }
}

fn editor_export() {
    let (text, _) = match editor_valid_text() {
        Ok(v) => v,
        Err(err) => return set_status(err, false),
    };
    let name = modern_window::editor_name().map(|n| crate::profiles::clean_name(&n)).unwrap_or_default();
    let text = crate::profiles::with_name(&text, &name);
    let Some(dest) = modal(Kind::Editor, || save_json(&t("Export JSON", "JSON dışa aktar"))) else { return };
    match std::fs::write(dest, profile_files::pretty_json(&text)) {
        Ok(()) => set_status(t("Exported.", "Dışa aktarıldı."), true),
        Err(err) => set_status(err.to_string(), false),
    }
}

// ───────────────────────── tests ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clock_gallery_tile_selects_its_own_style() {
        assert_eq!(ConfigClockStyle::ALL.len(), ids::CLOCK_STYLES.len());
        for (style, id) in ConfigClockStyle::ALL.iter().zip(ids::CLOCK_STYLES) {
            assert_eq!(clock_style_id(*style), id);
            assert!(matches!(menu_event_for(id), Some(MenuEvent::SetClockStyle(s)) if s == *style), "{}", style.names().0);
        }
    }

    #[test]
    fn studio_ids_are_routed_to_the_studio_events_and_not_to_menu_events() {
        // Every chip / toggle / button of the GIF Studio page is a studio action, none is a tray-menu MenuEvent id.
        for id in [
            ids::STUDIO_OPEN, ids::STUDIO_SAVE, ids::STUDIO_EXPORT, ids::STUDIO_RESET, ids::STUDIO_PREVIEW_TOGGLE, ids::STUDIO_FIT_CONTAIN, ids::STUDIO_FLIP_H,
            ids::STUDIO_BG_WHITE, ids::STUDIO_INVERT, ids::STUDIO_DITHER_BASE + 4, ids::STUDIO_LOOP, ids::STUDIO_ROTATE_BASE + 3,
        ] {
            assert!(ids::is_studio_action(id), "{id}");
            assert!(menu_event_for(id).is_none(), "{id} must not be a tray-menu event");
        }
        // Sliders have their own event, the tray-menu ids are not studio actions.
        assert!(!ids::is_studio_action(ids::STUDIO_SLIDER_BASE));
        for id in [ids::GIF_ADD, ids::GIF_TOGGLE, ids::BRIGHTNESS, ids::IDLE] {
            assert!(!ids::is_studio_action(id), "{id}");
        }
    }

    #[test]
    fn the_snapshot_carries_the_studio_chips() {
        let mut c = Config::default();
        let snap = snapshot(&c);
        assert!(snap.checked.contains(&ids::STUDIO_FIT_CONTAIN) && snap.checked.contains(&ids::STUDIO_LOOP));
        c.animation_settings.dither = gxoled_studio::Dither::Atkinson;
        c.animation_settings.flip_h = true;
        let snap = snapshot(&c);
        assert!(snap.checked.contains(&(ids::STUDIO_DITHER_BASE + 1)) && snap.checked.contains(&ids::STUDIO_FLIP_H));
        assert!(!snap.checked.contains(&ids::STUDIO_DITHER_BASE));
        assert_eq!(snap.checked, { let mut s = snap.checked.clone(); s.sort_unstable(); s }, "the list stays sorted");
    }

    #[test]
    fn every_action_id_of_the_ui_is_mapped_or_handled_locally() {
        // Ids the dispatcher in `settings_action` / `editor_action` handles itself.
        let local = [
            ids::GITHUB,
            ids::KOFI,
            ids::PROFILE_SELECT,
            ids::PROFILE_EDIT,
            ids::PROFILE_NEW,
            ids::PROFILE_IMPORT,
            ids::PROFILE_EXPORT,
            ids::PROFILE_DELETE,
            ids::EDITOR_SAVE,
            ids::EDITOR_RESET,
            ids::EDITOR_IMPORT,
            ids::EDITOR_EXPORT,
            ids::EDITOR_FORMAT,
            ids::AUDIO_OUTPUT_BASE,
            ids::AUDIO_OUTPUT_BASE + ids::AUDIO_OUTPUT_MAX - 1,
        ];
        let mapped = [
            ids::MODE_TRAY, ids::MODE_WINDOW, ids::MODE_HYBRID, ids::STYLE_DIGITAL, ids::STYLE_DIGITAL_BOLD,
            ids::STYLE_ANALOG_ROUND, ids::STYLE_ANALOG_SQUARE, ids::STYLE_CASIO, ids::TIME_OFF, ids::TIME_24, ids::TIME_12,
            ids::LANG_EN, ids::LANG_TR, ids::QUIT, ids::BATTERY_OFF, ids::BATTERY_CHANGE, ids::BATTERY_LOW, ids::BATTERY_ALWAYS,
            ids::AUDIO_SOURCE_AUTO, ids::AUDIO_SOURCE_MANUAL,
            ids::STARTUP, ids::GIF_ADD, ids::GIF_TOGGLE, ids::ANIM_STOP, ids::SHIFT_OFF, ids::SHIFT_LOW, ids::SHIFT_HIGH,
            ids::BURN_OFF, ids::BURN_WIDE, ids::BURN_NO_OVERLAP, ids::NOTIFY_OFF, ids::NOTIFY_NOTIFY, ids::NOTIFY_ALWAYS,
            ids::NOTIFY_CONNECTED, ids::NOTIFY_DISCONNECTED, ids::QUIT_SCREENSAVER, ids::QUIT_STOCK_UI, ids::IDLE, ids::MEDIA,
            ids::VISUALIZER, ids::WIDGET_SCREEN, ids::WIDGET_WEBCAM, ids::SCREEN_SCALE_BASE, ids::SCREEN_DISPLAY_ALL,
            ids::WEBCAM_MIRROR, ids::WEBCAM_CAMERA_BASE + 2,
        ];
        for id in mapped {
            assert!(menu_event_for(id).is_some(), "id {id} has no MenuEvent");
            assert!(!local.contains(&id), "id {id} listed twice");
        }
        for i in 0..super::super::VOLUME_OSD_HOLD_CHOICES_MS.len() as u32 {
            assert!(menu_event_for(ids::VOLUME_HOLD_BASE + i).is_some());
        }
        assert!(menu_event_for(ids::VOLUME_HOLD_BASE + super::super::VOLUME_OSD_HOLD_CHOICES_MS.len() as u32).is_none());
        for id in local {
            assert!(menu_event_for(id).is_none(), "id {id} must be handled locally");
        }
    }

    fn output(id: &str, name: &str, default: bool) -> OutputInfo {
        OutputInfo { id: id.into(), name: name.into(), default }
    }

    #[test]
    fn the_output_list_starts_with_the_default_and_keeps_a_missing_choice_visible() {
        let outputs = vec![output("{a}", "Speakers", true), output("{b}", "SteelSeries Sonar - Media", false)];
        let (rows, selected) = output_rows(&outputs, None, false);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0].label.as_str(), rows[0].hint.as_deref(), &rows[0].target), ("Windows default output", Some("Speakers"), &None));
        assert_eq!(rows[1].hint.as_deref(), Some("default"));
        assert_eq!(rows[2].target, Some(("{b}".to_owned(), "SteelSeries Sonar - Media".to_owned())));
        assert_eq!(selected, 0, "no output chosen: the default output");
        let chosen = ("{b}".to_owned(), Some("SteelSeries Sonar - Media".to_owned()));
        assert_eq!(output_rows(&outputs, Some(&chosen), false).1, 2);
        // Unplugged: the choice stays in the list, marked, and choosing it again keeps it.
        let gone = ("{c}".to_owned(), Some("USB DAC".to_owned()));
        let (rows, selected) = output_rows(&outputs, Some(&gone), true);
        assert_eq!(selected, 3);
        assert_eq!((rows[3].label.as_str(), rows[3].hint.as_deref()), ("USB DAC", Some("bağlı değil")));
        assert_eq!(rows[3].target, Some(("{c}".to_owned(), "USB DAC".to_owned())));
        assert_eq!(rows[0].label, "Windows varsayılan çıkışı");
        // Never more rows than the window has ids for, and a chosen output far down the list stays in it.
        let many: Vec<OutputInfo> = (0..40).map(|i| output(&format!("{{{i}}}"), &format!("Output {i}"), i == 0)).collect();
        let far = ("{39}".to_owned(), Some("Output 39".to_owned()));
        let (rows, selected) = output_rows(&many, Some(&far), false);
        assert!(rows.len() <= ids::AUDIO_OUTPUT_MAX as usize);
        assert_eq!(rows[selected].label, "Output 39");
        let (rows, _) = output_rows(&[], None, false);
        assert_eq!(rows.len(), 1, "without any output listed, the default output can still be chosen");
    }

    #[test]
    fn the_audio_source_is_in_the_snapshot() {
        let mut c = Config::default();
        let s = snapshot(&c);
        assert!(s.checked.contains(&ids::AUDIO_SOURCE_AUTO) && !s.checked.contains(&ids::AUDIO_SOURCE_MANUAL));
        assert_eq!(s.audio_output, None);
        c.audio_source = ConfigAudioSource::Manual;
        c.audio_output_id = Some("{b}".into());
        c.audio_output_name = Some("Sonar".into());
        let s = snapshot(&c);
        assert!(s.checked.contains(&ids::AUDIO_SOURCE_MANUAL));
        assert_eq!(s.audio_output, Some(("{b}".to_owned(), Some("Sonar".to_owned()))));
    }

    #[test]
    fn every_theme_tile_sets_its_own_theme() {
        assert_eq!(ids::THEMES.len(), ThemeId::ALL.len());
        for theme in ThemeId::ALL {
            let config = config_theme_of(theme);
            assert!(theme_of(config) == theme);
            match menu_event_for(theme.id()) {
                Some(MenuEvent::SetTheme(t)) => assert!(t == config, "{:?}", theme),
                _ => panic!("the {:?} tile does not set a theme", theme),
            }
            let mut c = Config::default();
            c.theme = config;
            let checked = snapshot(&c).checked;
            assert_eq!(ids::THEMES.iter().filter(|id| checked.contains(id)).count(), 1, "one theme tile is selected");
            assert!(checked.contains(&theme.id()));
        }
    }

    #[test]
    fn volume_hold_choices_match_the_ui() {
        assert_eq!(gxoled_ui::pages::VOLUME_HOLD_MS, super::super::VOLUME_OSD_HOLD_CHOICES_MS);
        assert_eq!(gxoled_ui::pages::VOLUME_HOLD_DEFAULT_MS, super::super::DEFAULT_VOLUME_OSD_HOLD_MS);
    }

    #[test]
    fn battery_times_match_the_ui_and_each_chip_sets_its_own() {
        use super::super::battery::{BatteryOverlayMode, DEFAULT_SHOW_FOR_SECS, SHOW_FOR_CHOICES};
        assert_eq!(gxoled_ui::pages::BATTERY_SECS, SHOW_FOR_CHOICES);
        for (i, secs) in SHOW_FOR_CHOICES.iter().enumerate() {
            let id = ids::BATTERY_SECS_BASE + i as u32;
            assert!(matches!(menu_event_for(id), Some(MenuEvent::SetBatteryOverlaySecs(s)) if s == *secs), "{id}");
            let mut c = Config::default();
            c.battery_overlay_secs = *secs;
            let checked = snapshot(&c).checked;
            assert!(checked.contains(&id) && checked.contains(&ids::BATTERY_OFF), "off by default, the time stays marked");
        }
        assert!(menu_event_for(ids::BATTERY_SECS_BASE + SHOW_FOR_CHOICES.len() as u32).is_none());
        let c = Config::default();
        assert!(c.battery_overlay == BatteryOverlayMode::Off && c.battery_overlay_secs == DEFAULT_SHOW_FOR_SECS);
    }

    #[test]
    fn snapshot_reflects_config() {
        let mut c = Config::default();
        c.screen_brightness = Some(7);
        let s = snapshot(&c);
        assert!(s.checked.contains(&ids::THEME_DARK), "dark is the default theme");
        assert!(s.checked.contains(&(ids::VOLUME_HOLD_BASE + 3)), "2.5 s is the default");
        assert!(s.checked.contains(&ids::VISUALIZER), "the audio visualizer is on by default");
        assert!(!s.checked.contains(&ids::WIDGET_SCREEN_ON) && !s.checked.contains(&ids::WIDGET_WEBCAM_ON));
        c.widget = Some(super::super::widgets::WidgetKind::WebcamMirror);
        assert!(snapshot(&c).checked.contains(&ids::WIDGET_WEBCAM_ON));
        assert_eq!(s.brightness, Some(7));
        let mut sorted = s.checked.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, s.checked);
    }

    #[test]
    fn version_label_matches_the_package_version() {
        assert_eq!(version_label(), format!("v{}", env!("CARGO_PKG_VERSION")));
    }
}
