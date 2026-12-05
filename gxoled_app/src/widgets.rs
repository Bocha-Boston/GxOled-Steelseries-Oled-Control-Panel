//! Settings of the "Widgets" page: Screen Mirror and Webcam Mirror (v0.7.0), System Monitor and Calculator
//! (v0.8.0), Volume (v0.9.0, no settings). A widget owns the OLED while it runs, exactly like a Go animation or a playing GIF; starting one stops
//! the others.
//!
//! Screen Mirror is SteelClock's `screen_mirror` widget, run by the embedded Go helper with a profile that is
//! built here and handed over on the helper's standard input. Webcam Mirror is GxOled's own (Media Foundation,
//! `webcam.rs`); its frames go through the GIF Studio pipeline (`gxoled_studio::process`).

// The widgets run on Windows; elsewhere only their settings are kept in the config file.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum WidgetKind {
    ScreenMirror,
    WebcamMirror,
    SystemMonitor,
    Calculator,
    /// v0.9.0: master volume and level meter (`audio.rs`).
    Volume,
}

/// Which System Monitor screen (`gxoled_draw::monitor`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MonitorStyle {
    #[default]
    ThreeColumn,
    MeterBars,
    CompactSplit,
    History,
}

impl MonitorStyle {
    pub const ALL: [MonitorStyle; 4] = [MonitorStyle::ThreeColumn, MonitorStyle::MeterBars, MonitorStyle::CompactSplit, MonitorStyle::History];
    pub fn to_draw(self) -> gxoled_draw::monitor::MonitorStyle {
        use gxoled_draw::monitor::MonitorStyle as M;
        match self {
            MonitorStyle::ThreeColumn => M::ThreeColumn,
            MonitorStyle::MeterBars => M::MeterBars,
            MonitorStyle::CompactSplit => M::CompactSplit,
            MonitorStyle::History => M::History,
        }
    }
}

/// System Monitor: the screen and the sensor apps GxOled may read (`hwmon.rs`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct MonitorSettings {
    pub style: MonitorStyle,
    /// The third value of the RAM column is the frame rate (else the installed memory).
    pub show_fps: bool,
    pub hwinfo: bool,
    pub aida64: bool,
    /// LibreHardwareMonitor / OpenHardwareMonitor web server on 127.0.0.1:8085.
    pub lhm: bool,
    /// RivaTuner Statistics Server and MSI Afterburner.
    pub rtss: bool,
    /// Core Temp (v0.9.0).
    pub coretemp: bool,
}

impl Default for MonitorSettings {
    fn default() -> Self {
        Self { style: MonitorStyle::ThreeColumn, show_fps: true, hwinfo: true, aida64: true, lhm: true, rtss: true, coretemp: true }
    }
}

/// Calculator: how the keyboard reaches it.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct CalculatorSettings {
    /// While the calculator runs, the numeric keypad types into it in every app (and nowhere else).
    pub capture_numpad: bool,
    /// Ctrl+Insert starts and stops the calculator from any app.
    pub hotkey: bool,
}

impl Default for CalculatorSettings {
    fn default() -> Self {
        Self { capture_numpad: true, hotkey: false }
    }
}

/// How the captured picture is fitted to 128 × 64.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MirrorScale {
    /// Whole picture visible, black bands.
    #[default]
    Fit,
    /// Screen filled, the picture is cropped.
    Fill,
    /// Stretched, aspect ratio not kept.
    Stretch,
}

impl MirrorScale {
    pub const ALL: [MirrorScale; 3] = [MirrorScale::Fit, MirrorScale::Fill, MirrorScale::Stretch];
}

/// Grey to black-and-white conversion of the screen mirror (the three modes SteelClock offers).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MirrorDither {
    #[default]
    FloydSteinberg,
    Ordered,
    /// Plain threshold.
    None,
}

impl MirrorDither {
    pub const ALL: [MirrorDither; 3] = [MirrorDither::FloydSteinberg, MirrorDither::Ordered, MirrorDither::None];
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct ScreenMirrorSettings {
    pub scale: MirrorScale,
    pub dither: MirrorDither,
    /// `false` = the primary display, `true` = all displays side by side.
    pub all_displays: bool,
    /// Captures per second (SteelClock allows 1 – 30; GxOled offers 10, 15 and 30).
    pub fps: u8,
}

impl Default for ScreenMirrorSettings {
    fn default() -> Self {
        Self { scale: MirrorScale::Fit, dither: MirrorDither::FloydSteinberg, all_displays: false, fps: 30 }
    }
}

pub const SCREEN_FPS_CHOICES: [u8; 3] = [10, 15, 30];

impl ScreenMirrorSettings {
    /// A hand-edited value is snapped to something the UI can show.
    pub fn clamped(mut self) -> Self {
        self.fps = *SCREEN_FPS_CHOICES.iter().min_by_key(|c| c.abs_diff(self.fps)).unwrap_or(&30);
        self
    }

    /// The SteelClock profile the Go helper runs (`--animation screenmirror --profile-stdin`).
    pub fn profile_json(&self) -> String {
        let s = self.clamped();
        let scale = match s.scale {
            MirrorScale::Fit => "fit",
            MirrorScale::Fill => "crop",
            MirrorScale::Stretch => "stretch",
        };
        let dither = match s.dither {
            MirrorDither::FloydSteinberg => "floyd_steinberg",
            MirrorDither::Ordered => "ordered",
            MirrorDither::None => "none",
        };
        // The capture runs at `fps`; the helper sends a frame per refresh (never faster than the capture).
        let refresh_ms = (1000 / s.fps as u32).max(33);
        let display = if s.all_displays { serde_json::json!(-1) } else { serde_json::Value::Null };
        serde_json::json!({
            "config_name": "Screen mirror",
            "refresh_rate_ms": refresh_ms,
            "display": {"width": 128, "height": 64, "background": 0},
            "widgets": [{
                "type": "screen_mirror",
                "position": {"x": 0, "y": 0, "w": 128, "h": 64},
                "screen_mirror": {"scale_mode": scale, "fps": s.fps, "dither_mode": dither, "display": display}
            }]
        })
        .to_string()
    }
}

/// Black-and-white conversion of the webcam picture (a subset of GIF Studio's).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WebcamDither {
    #[default]
    FloydSteinberg,
    Atkinson,
    Ordered,
    Threshold,
}

impl WebcamDither {
    pub const ALL: [WebcamDither; 4] =
        [WebcamDither::FloydSteinberg, WebcamDither::Atkinson, WebcamDither::Ordered, WebcamDither::Threshold];
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct WebcamSettings {
    pub scale: MirrorScale,
    pub dither: WebcamDither,
    /// Show the picture like a mirror (left and right swapped), as camera apps do.
    pub mirror: bool,
    /// Stretch the darkest and brightest parts of each picture to black and white (helps dim rooms).
    pub auto_levels: bool,
    /// 0-based index among the cameras Windows lists.
    pub camera: u8,
}

pub const WEBCAM_CAMERAS: u8 = 3;
/// Webcam pictures shown per second.
pub const WEBCAM_FPS: u32 = 15;

impl Default for WebcamSettings {
    fn default() -> Self {
        Self { scale: MirrorScale::Fill, dither: WebcamDither::FloydSteinberg, mirror: true, auto_levels: true, camera: 0 }
    }
}

impl WebcamSettings {
    pub fn clamped(mut self) -> Self {
        self.camera = self.camera.min(WEBCAM_CAMERAS - 1);
        self
    }

    /// The GIF Studio settings that turn one camera picture into the 128 × 64 frame.
    pub fn studio_settings(&self) -> gxoled_studio::Settings {
        use gxoled_studio::settings::{Dither, Fit};
        gxoled_studio::Settings {
            fit: match self.scale {
                MirrorScale::Fit => Fit::Contain,
                MirrorScale::Fill => Fit::Cover,
                MirrorScale::Stretch => Fit::Stretch,
            },
            dither: match self.dither {
                WebcamDither::FloydSteinberg => Dither::FloydSteinberg,
                WebcamDither::Atkinson => Dither::Atkinson,
                WebcamDither::Ordered => Dither::Ordered,
                WebcamDither::Threshold => Dither::Threshold,
            },
            flip_h: self.mirror,
            normalize: self.auto_levels,
            ..gxoled_studio::Settings::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_mirror_profile_is_a_full_screen_128x64_steelclock_profile() {
        let json: serde_json::Value = serde_json::from_str(&ScreenMirrorSettings::default().profile_json()).unwrap();
        assert_eq!(json["display"]["width"], 128);
        assert_eq!(json["display"]["height"], 64);
        // 30 captures per second by default since v1.0.0 (15 before).
        assert_eq!(json["refresh_rate_ms"], 33);
        let w = &json["widgets"][0];
        assert_eq!(w["type"], "screen_mirror");
        assert_eq!(w["screen_mirror"]["fps"], 30);
        assert_eq!((w["position"]["w"].as_u64(), w["position"]["h"].as_u64()), (Some(128), Some(64)));
        assert_eq!(w["screen_mirror"]["scale_mode"], "fit");
        assert_eq!(w["screen_mirror"]["dither_mode"], "floyd_steinberg");
        assert!(w["screen_mirror"]["display"].is_null(), "the primary display");
    }

    #[test]
    fn every_choice_reaches_the_profile() {
        let s = ScreenMirrorSettings { scale: MirrorScale::Fill, dither: MirrorDither::None, all_displays: true, fps: 30 };
        let json: serde_json::Value = serde_json::from_str(&s.profile_json()).unwrap();
        let m = &json["widgets"][0]["screen_mirror"];
        assert_eq!((m["scale_mode"].as_str(), m["dither_mode"].as_str()), (Some("crop"), Some("none")));
        assert_eq!(m["display"], -1);
        assert_eq!(m["fps"], 30);
        assert_eq!(json["refresh_rate_ms"], 33);
        let odd = ScreenMirrorSettings { fps: 200, ..Default::default() };
        assert_eq!(odd.clamped().fps, 30);
        assert_eq!(ScreenMirrorSettings { fps: 0, ..Default::default() }.clamped().fps, 10);
    }

    #[test]
    fn webcam_choices_map_to_the_gif_studio_pipeline() {
        use gxoled_studio::settings::{Dither, Fit};
        let s = WebcamSettings::default().studio_settings();
        assert_eq!((s.fit, s.dither, s.flip_h, s.normalize), (Fit::Cover, Dither::FloydSteinberg, true, true));
        let s = WebcamSettings { scale: MirrorScale::Fit, dither: WebcamDither::Threshold, mirror: false, auto_levels: false, camera: 9 };
        assert_eq!(s.clamped().camera, WEBCAM_CAMERAS - 1);
        let st = s.studio_settings();
        assert_eq!((st.fit, st.dither, st.flip_h, st.normalize), (Fit::Contain, Dither::Threshold, false, false));
    }
}

/// Binding of the Widgets page (modern settings window) to these settings.
#[cfg(target_os = "windows")]
pub mod ui {
    use super::*;
    use gxoled_ui::ids;

    /// Chips that are on for these settings.
    pub fn checked_ids(screen: &ScreenMirrorSettings, webcam: &WebcamSettings, monitor: &MonitorSettings, calc: &CalculatorSettings) -> Vec<u32> {
        let screen = screen.clamped();
        let webcam = webcam.clamped();
        let mut on = vec![
            ids::SCREEN_SCALE_BASE + MirrorScale::ALL.iter().position(|s| *s == screen.scale).unwrap_or(0) as u32,
            ids::SCREEN_DITHER_BASE + MirrorDither::ALL.iter().position(|d| *d == screen.dither).unwrap_or(0) as u32,
            if screen.all_displays { ids::SCREEN_DISPLAY_ALL } else { ids::SCREEN_DISPLAY_PRIMARY },
            ids::SCREEN_FPS_BASE + SCREEN_FPS_CHOICES.iter().position(|f| *f == screen.fps).unwrap_or(2) as u32,
            ids::WEBCAM_SCALE_BASE + MirrorScale::ALL.iter().position(|s| *s == webcam.scale).unwrap_or(0) as u32,
            ids::WEBCAM_DITHER_BASE + WebcamDither::ALL.iter().position(|d| *d == webcam.dither).unwrap_or(0) as u32,
            ids::WEBCAM_CAMERA_BASE + webcam.camera as u32,
        ];
        if webcam.mirror {
            on.push(ids::WEBCAM_MIRROR);
        }
        if webcam.auto_levels {
            on.push(ids::WEBCAM_AUTO_LEVELS);
        }
        on.push(ids::MONITOR_STYLE_BASE + MonitorStyle::ALL.iter().position(|s| *s == monitor.style).unwrap_or(0) as u32);
        for (flag, id) in [
            (monitor.show_fps, ids::MONITOR_FPS),
            (monitor.hwinfo, ids::MONITOR_SRC_HWINFO),
            (monitor.aida64, ids::MONITOR_SRC_AIDA64),
            (monitor.lhm, ids::MONITOR_SRC_LHM),
            (monitor.rtss, ids::MONITOR_SRC_RTSS),
            (monitor.coretemp, ids::MONITOR_SRC_CORETEMP),
            (calc.capture_numpad, ids::CALC_CAPTURE),
            (calc.hotkey, ids::CALC_HOTKEY),
        ] {
            if flag {
                on.push(id);
            }
        }
        on
    }

    /// Apply a click on a chip / toggle of the Widgets page. `false` for an id that is not one of them.
    pub fn apply(screen: &mut ScreenMirrorSettings, webcam: &mut WebcamSettings, monitor: &mut MonitorSettings, calc: &mut CalculatorSettings, id: u32) -> bool {
        let pick = |base: u32, len: usize| (base..base + len as u32).contains(&id).then(|| (id - base) as usize);
        if let Some(i) = pick(ids::SCREEN_SCALE_BASE, MirrorScale::ALL.len()) {
            screen.scale = MirrorScale::ALL[i];
        } else if let Some(i) = pick(ids::SCREEN_DITHER_BASE, MirrorDither::ALL.len()) {
            screen.dither = MirrorDither::ALL[i];
        } else if id == ids::SCREEN_DISPLAY_PRIMARY || id == ids::SCREEN_DISPLAY_ALL {
            screen.all_displays = id == ids::SCREEN_DISPLAY_ALL;
        } else if let Some(i) = pick(ids::SCREEN_FPS_BASE, SCREEN_FPS_CHOICES.len()) {
            screen.fps = SCREEN_FPS_CHOICES[i];
        } else if let Some(i) = pick(ids::WEBCAM_SCALE_BASE, MirrorScale::ALL.len()) {
            webcam.scale = MirrorScale::ALL[i];
        } else if let Some(i) = pick(ids::WEBCAM_DITHER_BASE, WebcamDither::ALL.len()) {
            webcam.dither = WebcamDither::ALL[i];
        } else if id == ids::WEBCAM_MIRROR {
            webcam.mirror = !webcam.mirror;
        } else if id == ids::WEBCAM_AUTO_LEVELS {
            webcam.auto_levels = !webcam.auto_levels;
        } else if let Some(i) = pick(ids::WEBCAM_CAMERA_BASE, WEBCAM_CAMERAS as usize) {
            webcam.camera = i as u8;
        } else if let Some(i) = pick(ids::MONITOR_STYLE_BASE, MonitorStyle::ALL.len()) {
            monitor.style = MonitorStyle::ALL[i];
        } else if id == ids::MONITOR_FPS {
            monitor.show_fps = !monitor.show_fps;
        } else if id == ids::MONITOR_SRC_HWINFO {
            monitor.hwinfo = !monitor.hwinfo;
        } else if id == ids::MONITOR_SRC_AIDA64 {
            monitor.aida64 = !monitor.aida64;
        } else if id == ids::MONITOR_SRC_LHM {
            monitor.lhm = !monitor.lhm;
        } else if id == ids::MONITOR_SRC_RTSS {
            monitor.rtss = !monitor.rtss;
        } else if id == ids::MONITOR_SRC_CORETEMP {
            monitor.coretemp = !monitor.coretemp;
        } else if id == ids::CALC_CAPTURE {
            calc.capture_numpad = !calc.capture_numpad;
        } else if id == ids::CALC_HOTKEY {
            calc.hotkey = !calc.hotkey;
        } else {
            return false;
        }
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_setting_id_round_trips_through_the_chips() {
            let toggles_on_by_default = [
                ids::WEBCAM_MIRROR,
                ids::WEBCAM_AUTO_LEVELS,
                ids::MONITOR_FPS,
                ids::MONITOR_SRC_HWINFO,
                ids::MONITOR_SRC_AIDA64,
                ids::MONITOR_SRC_LHM,
                ids::MONITOR_SRC_RTSS,
                ids::MONITOR_SRC_CORETEMP,
                ids::CALC_CAPTURE,
            ];
            for id in (ids::SCREEN_SCALE_BASE..=ids::MONITOR_SRC_CORETEMP).filter(|id| ids::is_widget_setting(*id)) {
                let (mut s, mut w, mut m, mut c) =
                    (ScreenMirrorSettings::default(), WebcamSettings::default(), MonitorSettings::default(), CalculatorSettings::default());
                if !apply(&mut s, &mut w, &mut m, &mut c, id) {
                    continue; // a gap in the numbering
                }
                let on = checked_ids(&s, &w, &m, &c);
                if toggles_on_by_default.contains(&id) {
                    assert!(!on.contains(&id), "toggle {id} switched off");
                } else {
                    assert!(on.contains(&id), "chip {id} is shown as selected after clicking it");
                }
            }
            let (mut s, mut w, mut m, mut c) =
                (ScreenMirrorSettings::default(), WebcamSettings::default(), MonitorSettings::default(), CalculatorSettings::default());
            assert!(!apply(&mut s, &mut w, &mut m, &mut c, ids::STUDIO_LOOP));
            assert!(!apply(&mut s, &mut w, &mut m, &mut c, ids::CALC_KEY_BASE), "calculator keys are not settings");
        }

        #[test]
        fn the_defaults_select_one_chip_per_group() {
            let on = checked_ids(&ScreenMirrorSettings::default(), &WebcamSettings::default(), &MonitorSettings::default(), &CalculatorSettings::default());
            // 30 fps (the third chip) is the default since v1.0.0.
            assert!(on.contains(&ids::SCREEN_SCALE_BASE) && on.contains(&(ids::SCREEN_FPS_BASE + 2)));
            assert!(on.contains(&ids::SCREEN_DISPLAY_PRIMARY) && on.contains(&(ids::WEBCAM_SCALE_BASE + 1)));
            assert!(on.contains(&ids::WEBCAM_MIRROR) && on.contains(&ids::WEBCAM_AUTO_LEVELS) && on.contains(&ids::WEBCAM_CAMERA_BASE));
        }
    }
}
