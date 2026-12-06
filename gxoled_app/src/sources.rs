//! Frame sources that run outside the render thread and hand over whole 128 × 64 frames: the Go helper (SteelClock
//! animations, the audio visualizer, the screen mirror), the webcam, and GxOled's own System Monitor, Calculator and
//! Volume. At most one runs at a time; which one is
//! decided from the settings by [`desired`] and the main loop starts / replaces / stops it accordingly.
#![cfg(target_os = "windows")]

use crate::{
    Config, ConfigAudioSource, GoAnimation, go_bridge, native, webcam,
    widgets::{CalculatorSettings, MonitorSettings, ScreenMirrorSettings, WebcamSettings, WidgetKind},
};
use gxoled_draw::LiveFrame;
use gxoled_lib::Bitmap;
use std::sync::{
    Arc,
    mpsc::{self, Receiver, SyncSender, TrySendError},
};

/// The sending end of a source's frames: a short channel for the main loop and the newest frame for the render
/// thread (`DrawLayer::Live`), which keeps the OLED moving while the main loop waits in a window loop.
pub struct FrameTx {
    tx: SyncSender<Arc<Bitmap>>,
    live: LiveFrame,
}

impl FrameTx {
    /// A full channel drops the frame for the main loop only; the render thread always gets it.
    pub fn send(&self, frame: Arc<Bitmap>) -> Result<(), TrySendError<Arc<Bitmap>>> {
        self.live.set(frame.clone());
        self.tx.try_send(frame)
    }
}

pub fn frame_channel() -> (FrameTx, Receiver<Arc<Bitmap>>, LiveFrame) {
    let (tx, rx) = mpsc::sync_channel(2);
    let live = LiveFrame::default();
    (FrameTx { tx, live: live.clone() }, rx, live)
}

/// What should be producing frames.
#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    /// Animations page: a built-in SteelClock animation or a custom profile file.
    Animation(GoAnimation, Option<String>),
    /// Media page: the audio visualizer while media plays, listening to that output.
    Visualizer(AudioOutput),
    /// Widgets page.
    ScreenMirror(ScreenMirrorSettings),
    Webcam(WebcamSettings),
    Monitor(MonitorSettings),
    /// The keyboard settings that need a restart (the Ctrl+Insert hot key does not: it lives in the main loop) and
    /// the decimal comma (Turkish).
    Calculator(CalculatorSettings, bool),
    /// Turkish texts.
    Volume(bool),
}

/// The output the visualizer listens to (Media page, v1.1.0), as the helper's `--audio-output` takes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AudioOutput {
    /// The output that plays: the helper follows the sound (pull request #2 by fraustiz).
    Automatic,
    /// The default output of Windows, never another one.
    Default,
    /// One output, by its endpoint ID (the default one while it is not connected).
    Device(String),
}

impl AudioOutput {
    pub fn of(config: &Config) -> AudioOutput {
        match (config.audio_source, &config.audio_output_id) {
            (ConfigAudioSource::Automatic, _) => AudioOutput::Automatic,
            (ConfigAudioSource::Manual, None) => AudioOutput::Default,
            (ConfigAudioSource::Manual, Some(id)) => AudioOutput::Device(id.clone()),
        }
    }

    /// The value of the helper's `--audio-output`.
    pub fn arg(&self) -> &str {
        match self {
            AudioOutput::Automatic => "auto",
            AudioOutput::Default => "default",
            AudioOutput::Device(id) => id,
        }
    }
}

impl Source {
    /// Short name for messages.
    pub fn title(&self, turkish: bool) -> &'static str {
        match self {
            Source::Animation(..) => if turkish { "Animasyon" } else { "Animation" },
            Source::Visualizer(_) => if turkish { "Ses görselleştirici" } else { "Audio visualizer" },
            Source::ScreenMirror(_) => if turkish { "Ekran yansıtma" } else { "Screen Mirror" },
            Source::Webcam(_) => if turkish { "Webcam yansıtma" } else { "Webcam Mirror" },
            Source::Monitor(_) => if turkish { "Sistem monitörü" } else { "System Monitor" },
            Source::Calculator(..) => if turkish { "Hesap makinesi" } else { "Calculator" },
            Source::Volume(_) => if turkish { "Ses seviyesi" } else { "Volume" },
        }
    }

    /// A source of the Widgets page.
    pub fn is_widget(&self) -> bool {
        !matches!(self, Source::Animation(..) | Source::Visualizer(_))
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
            WidgetKind::Volume => Source::Volume(config.language == crate::ConfigLanguage::Turkish),
        });
    }
    if let Some(animation) = config.go_animation {
        return Some(Source::Animation(animation, config.go_profile_filename.clone()));
    }
    (visualizer && !config.animation_playing).then(|| Source::Visualizer(AudioOutput::of(config)))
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
            Source::Visualizer(output) => go_bridge::Runner::start_visualizer(output.arg()).map(Feed::Go).map_err(transient),
            Source::ScreenMirror(settings) => {
                go_bridge::Runner::start_with_profile("screenmirror", &settings.profile_json()).map(Feed::Go).map_err(transient)
            }
            Source::Webcam(settings) => webcam::Runner::start(*settings, turkish).map(Feed::Webcam).map_err(|e| {
                let permanent = e.downcast_ref::<webcam::NoCamera>().is_some();
                StartError { message: format!("{e:#}"), permanent }
            }),
            Source::Monitor(settings) => native::Runner::monitor(*settings).map(Feed::Native).map_err(transient),
            Source::Calculator(settings, comma) => native::Runner::calculator(*settings, *comma).map(Feed::Native).map_err(transient),
            Source::Volume(turkish) => native::Runner::volume(*turkish).map(Feed::Native).map_err(transient),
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

    pub fn live(&self) -> LiveFrame {
        match self {
            Feed::Go(runner) => runner.live.clone(),
            Feed::Webcam(runner) => runner.live.clone(),
            Feed::Native(runner) => runner.live.clone(),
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
        assert_eq!(desired(&c, true), Some(Source::Visualizer(AudioOutput::Automatic)), "media plays: the visualizer");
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
        c.widget = Some(WidgetKind::Volume);
        assert_eq!(desired(&c, true), Some(Source::Volume(true)), "the volume screen follows the language");
        assert!(Source::Volume(false).is_widget() && Source::Monitor(c.monitor).is_widget());
        assert!(!Source::Visualizer(AudioOutput::Automatic).is_widget() && !Source::Animation(GoAnimation::Fire, None).is_widget());
    }

    #[test]
    fn the_chosen_output_is_part_of_the_visualizer_source() {
        let mut c = Config::default();
        let automatic = desired(&c, true);
        assert_eq!(automatic, Some(Source::Visualizer(AudioOutput::Automatic)), "Automatic is the default");
        c.audio_source = ConfigAudioSource::Manual;
        assert_eq!(desired(&c, true), Some(Source::Visualizer(AudioOutput::Default)), "Manual without an output: Windows' default");
        c.audio_output_id = Some("{0.0.0.00000000}.{5f1c4a8e-1d2b-4c3a-9e7f-0123456789ab}".into());
        let device = desired(&c, true);
        assert_ne!(device, automatic, "a new choice restarts a running visualizer");
        assert_eq!(AudioOutput::of(&c).arg(), "{0.0.0.00000000}.{5f1c4a8e-1d2b-4c3a-9e7f-0123456789ab}");
        assert_eq!(AudioOutput::Automatic.arg(), "auto");
        assert_eq!(AudioOutput::Default.arg(), "default");
        c.audio_source = ConfigAudioSource::Automatic;
        assert_eq!(desired(&c, true), automatic, "Automatic ignores a remembered output");
    }

    #[test]
    fn changed_widget_settings_ask_for_a_new_source() {
        let mut c = Config::default();
        c.widget = Some(WidgetKind::ScreenMirror);
        let before = desired(&c, false);
        // Any other frame rate than the default (30 fps since v1.0.0).
        c.screen_mirror.fps = 15;
        assert_ne!(before, desired(&c, false), "the running mirror is replaced with the new settings");
    }
}
