//! Frame sources that run outside the render thread and hand over whole 128 × 64 frames: the Go helper (SteelClock
//! animations, the audio visualizer, the screen mirror), the webcam, and GxOled's own System Monitor and Calculator. At most one runs at a time; which one is
//! decided from the settings by [`desired`] and the main loop starts / replaces / stops it accordingly.
#![cfg(target_os = "windows")]

use crate::{
    Config, GoAnimation, go_bridge, native, webcam,
    widgets::{CalculatorSettings, MonitorSettings, ScreenMirrorSettings, WebcamSettings, WidgetKind},
};
use gxoled_lib::Bitmap;
use std::sync::{Arc, mpsc::Receiver};

/// What should be producing frames.
#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    /// Animations page: a built-in SteelClock animation or a custom profile file.
    Animation(GoAnimation, Option<String>),
    /// Media page: the audio visualizer while media plays.
    Visualizer,
    /// Widgets page.
    ScreenMirror(ScreenMirrorSettings),
    Webcam(WebcamSettings),
    Monitor(MonitorSettings),
    /// The keyboard settings that need a restart (the Ctrl+Insert hot key does not: it lives in the main loop) and
    /// the decimal comma (Turkish).
    Calculator(CalculatorSettings, bool),
}

impl Source {
    /// Short name for messages.
    pub fn title(&self, turkish: bool) -> &'static str {
        match self {
            Source::Animation(..) => if turkish { "Animasyon" } else { "Animation" },
            Source::Visualizer => if turkish { "Ses görselleştirici" } else { "Audio visualizer" },
            Source::ScreenMirror(_) => if turkish { "Ekran yansıtma" } else { "Screen Mirror" },
            Source::Webcam(_) => if turkish { "Webcam yansıtma" } else { "Webcam Mirror" },
            Source::Monitor(_) => if turkish { "Sistem monitörü" } else { "System Monitor" },
            Source::Calculator(..) => if turkish { "Hesap makinesi" } else { "Calculator" },
        }
    }
}

/// The source the settings ask for. A widget wins over an animation (they are exclusive anyway); the visualizer
/// only runs when nothing else owns the screen and `visualizer` says media is playing.
pub fn desired(config: &Config, visualizer: bool) -> Option<Source> {
    if let Some(kind) = config.widget {
        return Some(match kind {
            WidgetKind::ScreenMirror => Source::ScreenMirror(config.screen_mirror),
            WidgetKind::WebcamMirror => Source::Webcam(config.webcam_mirror),
            WidgetKind::SystemMonitor => Source::Monitor(config.monitor),
            WidgetKind::Calculator => Source::Calculator(
                CalculatorSettings { hotkey: false, ..config.calculator },
                config.language == crate::ConfigLanguage::Turkish,
            ),
        });
    }
    if let Some(animation) = config.go_animation {
        return Some(Source::Animation(animation, config.go_profile_filename.clone()));
    }
    (visualizer && !config.animation_playing).then_some(Source::Visualizer)
}

/// A running source.
pub enum Feed {
    Go(go_bridge::Runner),
    Webcam(webcam::Runner),
    Native(native::Runner),
}

/// Why a source could not start.
pub struct StartError {
    pub message: String,
    /// Retrying cannot help (no camera): give up at once instead of after three attempts.
    pub permanent: bool,
}

impl Feed {
    pub fn start(source: &Source, turkish: bool) -> Result<Feed, StartError> {
        let transient = |e: anyhow::Error| StartError { message: format!("{e:#}"), permanent: false };
        match source {
            Source::Animation(animation, file) => {
                go_bridge::Runner::start(animation.arg(), file.as_deref()).map(Feed::Go).map_err(transient)
            }
            Source::Visualizer => go_bridge::Runner::start("visualizer", None).map(Feed::Go).map_err(transient),
            Source::ScreenMirror(settings) => {
                go_bridge::Runner::start_with_profile("screenmirror", &settings.profile_json()).map(Feed::Go).map_err(transient)
            }
            Source::Webcam(settings) => webcam::Runner::start(*settings, turkish).map(Feed::Webcam).map_err(|e| {
                let permanent = e.downcast_ref::<webcam::NoCamera>().is_some();
                StartError { message: format!("{e:#}"), permanent }
            }),
            Source::Monitor(settings) => native::Runner::monitor(*settings).map(Feed::Native).map_err(transient),
            Source::Calculator(settings, comma) => native::Runner::calculator(*settings, *comma).map(Feed::Native).map_err(transient),
        }
    }

    pub fn is_alive(&mut self) -> bool {
        match self {
            Feed::Go(runner) => runner.is_alive(),
            Feed::Webcam(runner) => runner.is_alive(),
            Feed::Native(runner) => runner.is_alive(),
        }
    }

    pub fn diagnostic(&self) -> Option<String> {
        match self {
            Feed::Go(runner) => runner.diagnostic(),
            Feed::Webcam(runner) => runner.diagnostic(),
            Feed::Native(runner) => runner.diagnostic(),
        }
    }

    pub fn frames(&self) -> &Receiver<Arc<Bitmap>> {
        match self {
            Feed::Go(runner) => &runner.frames,
            Feed::Webcam(runner) => &runner.frames,
            Feed::Native(runner) => &runner.frames,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_source_owns_the_screen_in_a_fixed_order() {
        let mut c = Config::default();
        assert_eq!(desired(&c, false), None);
        assert_eq!(desired(&c, true), Some(Source::Visualizer), "media plays: the visualizer");
        c.animation_playing = true;
        assert_eq!(desired(&c, true), None, "a playing GIF is never interrupted");
        c.animation_playing = false;
        c.go_animation = Some(GoAnimation::HackerCode);
        assert_eq!(desired(&c, true), Some(Source::Animation(GoAnimation::HackerCode, None)));
        c.widget = Some(WidgetKind::WebcamMirror);
        assert_eq!(desired(&c, true), Some(Source::Webcam(c.webcam_mirror)));
        c.widget = Some(WidgetKind::ScreenMirror);
        assert_eq!(desired(&c, false), Some(Source::ScreenMirror(c.screen_mirror)));
        c.widget = Some(WidgetKind::SystemMonitor);
        assert_eq!(desired(&c, true), Some(Source::Monitor(c.monitor)));
        c.widget = Some(WidgetKind::Calculator);
        assert_eq!(desired(&c, true), Some(Source::Calculator(c.calculator, false)));
        // The hot key does not restart the calculator; the language does (decimal comma).
        let before = desired(&c, true);
        c.calculator.hotkey = !c.calculator.hotkey;
        assert_eq!(desired(&c, true), before);
        c.calculator.capture_numpad = !c.calculator.capture_numpad;
        assert_ne!(desired(&c, true), before);
        c.language = crate::ConfigLanguage::Turkish;
        assert!(matches!(desired(&c, true), Some(Source::Calculator(_, true))));
    }

    #[test]
    fn changed_widget_settings_ask_for_a_new_source() {
        let mut c = Config::default();
        c.widget = Some(WidgetKind::ScreenMirror);
        let before = desired(&c, false);
        c.screen_mirror.fps = 30;
        assert_ne!(before, desired(&c, false), "the running mirror is replaced with the new settings");
    }
}
