//! The application's one door to its settings window and profile editor (`modern_ui` / `modern_window`).
//!
//! v1.1.0 removed the classic Win32 window, which used to be the fallback. A panic inside the interface still
//! never takes the application down: it is caught, the window is not used again in this session, the user is told
//! once, and the tray menu keeps working. The message pump, the tray-click hook, links and message boxes live in
//! `shell`.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::atomic::{AtomicBool, Ordering},
    sync::mpsc::Sender,
};

use gxoled_lib::Bitmap;

use super::{Config, ConfigLanguage, ConfigTheme, ConfigUiMode, MenuEvent, modern_ui, shell};

static FAILURE_REPORTED: AtomicBool = AtomicBool::new(false);
static TURKISH: AtomicBool = AtomicBool::new(false);

/// Run code of the interface that is called from the main loop (not from a window procedure, which has its own
/// guard). A panic there marks the interface as failed, after which it is no longer touched. `None` = skipped or
/// panicked.
fn guarded<R>(f: impl FnOnce() -> R) -> Option<R> {
    if modern_ui::failed() {
        return None;
    }
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => Some(r),
        Err(_) => {
            modern_ui::mark_failed();
            None
        }
    }
}

/// Tell the user once that the settings window cannot be used in this session.
fn report_failure(detail: &str) {
    if FAILURE_REPORTED.swap(true, Ordering::Relaxed) {
        return;
    }
    eprintln!("GxOled settings window failed: {detail}");
    let message = if TURKISH.load(Ordering::Relaxed) {
        format!("Ayar penceresi bu oturumda açılamıyor ({detail}).\n\nTepsi menüsü çalışmaya devam ediyor. Tekrar denemek için GxOled'i yeniden başlatın.")
    } else {
        format!("The settings window cannot be used in this session ({detail}).\n\nThe tray menu keeps working. Restart GxOled to try again.")
    };
    shell::error_box("GxOled", &message);
}

pub fn create(tx: Sender<MenuEvent>, config: &Config) {
    shell::set_sender(tx.clone());
    TURKISH.store(config.language == ConfigLanguage::Turkish, Ordering::Relaxed);
    guarded(|| modern_ui::init(tx, config));
}

pub fn open() {
    match guarded(modern_ui::open) {
        Some(Ok(())) => {}
        Some(Err(err)) => report_failure(&err),
        None => report_failure("the interface stopped working"),
    }
}

pub fn sync(config: &Config) {
    guarded(|| modern_ui::sync(config));
}

pub fn localize(language: ConfigLanguage) {
    TURKISH.store(language == ConfigLanguage::Turkish, Ordering::Relaxed);
    guarded(|| modern_ui::localize(language));
}

pub fn set_theme(theme: ConfigTheme) {
    guarded(|| modern_ui::set_theme(theme));
}

pub fn set_tray_mode(mode: ConfigUiMode) {
    shell::set_tray_mode(mode);
}

pub fn install_tray_hook(mode: ConfigUiMode) {
    shell::install_tray_hook(mode);
}

/// Where the settings window reads the OLED frame while Windows moves or sizes it (the main loop waits then).
pub fn set_frame_tap(tap: gxoled_draw::FrameTap) {
    modern_ui::set_frame_tap(tap);
}

/// Show a 128x64 frame in the OLED mirror. `live`: it is what the base station is really showing.
pub fn preview(bitmap: &Bitmap, live: bool) {
    guarded(|| modern_ui::preview(bitmap, live));
}

/// `true` while the settings window or the profile editor is on screen. The application only computes the OLED
/// mirror, and only polls quickly, while this is true.
pub fn ui_active() -> bool {
    guarded(modern_ui::any_visible).unwrap_or(false)
}

/// `true` while the settings window shows the GIF Studio page.
pub fn studio_page_visible() -> bool {
    guarded(modern_ui::studio_page_visible).unwrap_or(false)
}

/// `true` while the settings window shows the Media page.
pub fn media_page_visible() -> bool {
    guarded(modern_ui::media_page_visible).unwrap_or(false)
}

/// The outputs the audio visualizer can listen to (Media page).
pub fn set_audio_outputs(outputs: Vec<super::audio::OutputInfo>) {
    guarded(|| modern_ui::set_audio_outputs(outputs));
}

pub fn set_studio_state(state: gxoled_ui::model::StudioModel) {
    guarded(|| modern_ui::set_studio_state(state));
}

pub fn set_studio_preview(source: Option<gxoled_ui::model::Image>, mono: &Bitmap) {
    guarded(|| modern_ui::set_studio_preview(source, mono));
}

pub fn set_connected(connected: bool) {
    guarded(|| modern_ui::set_connected(connected));
}

/// Name of the connected base station for the header of the settings window.
pub fn set_device_name(name: &str) {
    guarded(|| modern_ui::set_device_name(name));
}

/// Pump the window messages of this thread and notice a failure of the interface (reported once).
pub fn poll() {
    shell::pump();
    if modern_ui::failed() {
        report_failure("the interface stopped working");
    }
}
