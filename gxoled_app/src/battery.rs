//! The battery indicator: what the base station reports about the batteries, and when the indicator is shown
//! over the other screens (drawing: `gxoled_draw::battery`).
//!
//! The first reports after GxOled starts or the base station comes back are the state, not a change: they do not
//! show the indicator in `OnChange` (it would pop up at every start and every USB reconnect). Choosing `OnChange`
//! or one of its times shows it once, as a preview.

use gxoled_draw::battery::{Batteries, Headset};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// When the indicator is shown.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BatteryOverlayMode {
    #[default]
    Off,
    /// For a few seconds (`SHOW_FOR_CHOICES`) after a battery or the headset changes (a gauge step, a battery put in
    /// the base station, the headset switched on or plugged in).
    OnChange,
    /// While the headset runs on its battery at `LOW` steps or fewer.
    WhenLow,
    /// All the time (lit pixels that never move: burn-in risk).
    Always,
}

/// How long a change keeps the indicator up in `OnChange`, in seconds: the choices and the default.
pub const SHOW_FOR_CHOICES: [u8; 4] = [2, 3, 4, 5];
pub const DEFAULT_SHOW_FOR_SECS: u8 = 5;

/// A time of `SHOW_FOR_CHOICES`; anything else (a hand-edited settings file) is the default.
pub fn normalize_show_for(secs: u8) -> u8 {
    if SHOW_FOR_CHOICES.contains(&secs) { secs } else { DEFAULT_SHOW_FOR_SECS }
}

pub fn show_for(secs: u8) -> Duration {
    Duration::from_secs(u64::from(normalize_show_for(secs)))
}
/// Headset gauge steps (of 8) at or below which `WhenLow` shows the indicator.
pub const LOW: u8 = 2;

/// One entry of the tray's indicator menu: a mode, with its time for `OnChange` (0 for the other modes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MenuChoice {
    pub mode: BatteryOverlayMode,
    pub secs: u8,
}

impl MenuChoice {
    /// The entry of a setting.
    pub fn of(mode: BatteryOverlayMode, secs: u8) -> Self {
        let secs = if mode == BatteryOverlayMode::OnChange { normalize_show_for(secs) } else { 0 };
        Self { mode, secs }
    }

    /// Every entry, in the menu's order.
    pub fn all() -> Vec<Self> {
        let mut all = vec![Self::of(BatteryOverlayMode::Off, 0)];
        all.extend(SHOW_FOR_CHOICES.iter().map(|secs| Self::of(BatteryOverlayMode::OnChange, *secs)));
        all.extend([Self::of(BatteryOverlayMode::WhenLow, 0), Self::of(BatteryOverlayMode::Always, 0)]);
        all
    }

    /// The caption, in English and in Turkish (the tray is translated on Windows only).
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn labels(self) -> (String, String) {
        match self.mode {
            BatteryOverlayMode::Off => ("Off (default)".into(), "Kapalı (varsayılan)".into()),
            BatteryOverlayMode::OnChange => (format!("On change ({} s)", self.secs), format!("Değişince ({} sn)", self.secs)),
            BatteryOverlayMode::WhenLow => {
                (format!("When the headset is low ({LOW} of 8 or less)"), format!("Kulaklık pili azalınca (8'de {LOW} ve altı)"))
            }
            BatteryOverlayMode::Always => ("Always (high burn-in risk)".into(), "Her zaman (yüksek yanık izi riski)".into()),
        }
    }
}

/// The last state the base station reported.
#[derive(Default)]
pub struct BatteryWatch {
    headset_on: bool,
    cable_charging: bool,
    headset_steps: Option<u8>,
    spare: u8,
    changed: Option<Instant>,
    /// A connection / a battery report arrived since the start or the last `forget`.
    connection_known: bool,
    battery_known: bool,
}

impl BatteryWatch {
    /// The headset's state (`DeviceEvent::HeadsetConnection`).
    pub fn connection(&mut self, wireless: bool, cable_charging: bool, now: Instant) {
        let before = self.batteries();
        self.headset_on = wireless;
        self.cable_charging = cable_charging;
        let first = !std::mem::replace(&mut self.connection_known, true);
        self.note(before, first, now);
    }

    /// Gauge steps of the headset and of the spare battery (`DeviceEvent::Battery`).
    pub fn battery(&mut self, headset: u8, spare: u8, now: Instant) {
        let before = self.batteries();
        self.headset_steps = Some(headset);
        self.spare = spare;
        let first = !std::mem::replace(&mut self.battery_known, true);
        self.note(before, first, now);
    }

    fn note(&mut self, before: Batteries, first: bool, now: Instant) {
        if !first && self.batteries() != before {
            self.changed = Some(now);
        }
    }

    /// The base station is gone: nothing is known until it reports again (and its first reports are not a change).
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Show the indicator now in `OnChange`, as if something had changed (the user just chose that mode).
    pub fn preview(&mut self, now: Instant) {
        self.changed = Some(now);
    }

    /// What the base station's own screen would show now.
    pub fn batteries(&self) -> Batteries {
        let headset = if self.cable_charging {
            Some(Headset::CableCharging)
        } else if self.headset_on {
            self.headset_steps.map(Headset::Battery)
        } else {
            None
        };
        Batteries {
            headset,
            spare: self.spare,
        }
    }

    /// What the indicator shows in `mode` at `now` (`show_for`: how long a change keeps it up in `OnChange`); `None`
    /// when it is hidden.
    pub fn shown(&self, mode: BatteryOverlayMode, show_for: Duration, now: Instant) -> Option<Batteries> {
        let b = self.batteries();
        let show = match mode {
            BatteryOverlayMode::Off => false,
            BatteryOverlayMode::Always => true,
            BatteryOverlayMode::OnChange => self.changed.is_some_and(|at| now.saturating_duration_since(at) < show_for),
            BatteryOverlayMode::WhenLow => matches!(b.headset, Some(Headset::Battery(steps)) if steps <= LOW),
        };
        (show && b != Batteries::default()).then_some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIVE: Duration = Duration::from_secs(5);
    const SEC: Duration = Duration::from_secs(1);

    /// A watch that had its first reports (the state at the start) at `t`.
    fn watch(on: bool, cable: bool, headset: u8, spare: u8, t: Instant) -> BatteryWatch {
        let mut w = BatteryWatch::default();
        w.connection(on, cable, t);
        w.battery(headset, spare, t);
        w
    }

    #[test]
    fn the_state_follows_the_stock_screen() {
        let t = Instant::now();
        let on = watch(true, false, 7, 8, t).batteries();
        assert_eq!(on, Batteries { headset: Some(Headset::Battery(7)), spare: 8 });
        let cable = watch(false, true, 5, 8, t).batteries();
        assert_eq!(cable.headset, Some(Headset::CableCharging), "the cable wins over the gauge");
        let off = watch(false, false, 7, 0, t).batteries();
        assert_eq!(off, Batteries::default(), "headset off and empty slot: nothing");
        let mut early = BatteryWatch::default();
        early.connection(true, false, t);
        assert_eq!(early.batteries().headset, None, "no gauge before the first battery report");
    }

    #[test]
    fn each_mode_shows_it_when_it_should() {
        let t = Instant::now();
        let mut w = watch(true, false, 7, 8, t);
        assert_eq!(w.shown(BatteryOverlayMode::OnChange, FIVE, t), None, "the first reports are not a change");
        w.battery(6, 8, t);
        assert_eq!(w.shown(BatteryOverlayMode::Off, FIVE, t), None);
        assert!(w.shown(BatteryOverlayMode::Always, FIVE, t + 3600 * SEC).is_some());
        assert!(w.shown(BatteryOverlayMode::OnChange, FIVE, t + 4 * SEC).is_some());
        assert_eq!(w.shown(BatteryOverlayMode::OnChange, FIVE, t + FIVE), None, "gone after its time");
        assert!(w.shown(BatteryOverlayMode::OnChange, 2 * SEC, t + SEC).is_some());
        assert_eq!(w.shown(BatteryOverlayMode::OnChange, 2 * SEC, t + 2 * SEC), None, "a shorter time");
        assert_eq!(w.shown(BatteryOverlayMode::WhenLow, FIVE, t), None, "6 of 8 is not low");
        let low = watch(true, false, LOW, 8, t);
        assert!(low.shown(BatteryOverlayMode::WhenLow, FIVE, t + 3600 * SEC).is_some());
        let charging = watch(false, true, LOW, 8, t);
        assert_eq!(charging.shown(BatteryOverlayMode::WhenLow, FIVE, t), None, "charging is not low");
        let nothing = watch(false, false, 0, 0, t);
        assert_eq!(nothing.shown(BatteryOverlayMode::Always, FIVE, t), None, "nothing to show");
    }

    #[test]
    fn only_a_real_change_shows_it_again() {
        let t = Instant::now();
        let mut w = watch(true, false, 7, 8, t);
        let later = t + 60 * SEC;
        w.battery(7, 8, later);
        w.connection(true, false, later);
        assert_eq!(w.shown(BatteryOverlayMode::OnChange, FIVE, later), None, "the same report again");
        w.battery(7, 0, later);
        assert!(w.shown(BatteryOverlayMode::OnChange, FIVE, later).is_some(), "spare battery taken out");
        let much_later = later + 60 * SEC;
        w.battery(6, 0, much_later);
        assert!(w.shown(BatteryOverlayMode::OnChange, FIVE, much_later + SEC).is_some());
        let mut off = watch(false, false, 7, 0, t);
        off.connection(true, false, later);
        assert!(off.shown(BatteryOverlayMode::OnChange, FIVE, later).is_some(), "the headset switched on");
    }

    #[test]
    fn a_reconnect_starts_over_and_a_preview_shows_it_once() {
        let t = Instant::now();
        let mut w = watch(true, false, 7, 8, t);
        w.forget();
        assert_eq!(w.batteries(), Batteries::default(), "nothing is known while the base station is gone");
        assert_eq!(w.shown(BatteryOverlayMode::Always, FIVE, t), None);
        let later = t + 10 * SEC;
        // The first reports after the reconnect are the state, even where it differs from the one before.
        w.connection(true, false, later);
        w.battery(5, 8, later);
        assert_eq!(w.shown(BatteryOverlayMode::OnChange, FIVE, later), None);
        assert!(w.shown(BatteryOverlayMode::Always, FIVE, later).is_some());
        w.preview(later);
        assert!(w.shown(BatteryOverlayMode::OnChange, FIVE, later + SEC).is_some(), "the preview");
        assert_eq!(w.shown(BatteryOverlayMode::OnChange, FIVE, later + FIVE), None);
        let mut unknown = BatteryWatch::default();
        unknown.preview(later);
        assert_eq!(unknown.shown(BatteryOverlayMode::OnChange, FIVE, later), None, "no preview of nothing");
    }

    #[test]
    fn the_menu_has_one_entry_per_mode_and_time() {
        let all = MenuChoice::all();
        assert_eq!(all.len(), 3 + SHOW_FOR_CHOICES.len());
        assert_eq!(all[0], MenuChoice::of(BatteryOverlayMode::Off, 5), "the time of a mode without one is not kept");
        for (i, secs) in SHOW_FOR_CHOICES.iter().enumerate() {
            assert_eq!(all[1 + i], MenuChoice { mode: BatteryOverlayMode::OnChange, secs: *secs });
        }
        assert_eq!(MenuChoice::of(BatteryOverlayMode::OnChange, 9), MenuChoice::of(BatteryOverlayMode::OnChange, DEFAULT_SHOW_FOR_SECS));
        let mut labels: Vec<String> = all.iter().map(|c| c.labels().0).collect();
        labels.extend(all.iter().map(|c| c.labels().1));
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), 2 * all.len(), "every caption differs");
        assert_eq!(MenuChoice::of(BatteryOverlayMode::OnChange, 3).labels().1, "Değişince (3 sn)");
    }

    #[test]
    fn the_times_are_the_choices_and_anything_else_is_the_default() {
        for secs in SHOW_FOR_CHOICES {
            assert_eq!(normalize_show_for(secs), secs);
            assert_eq!(show_for(secs), Duration::from_secs(u64::from(secs)));
        }
        assert!(SHOW_FOR_CHOICES.contains(&DEFAULT_SHOW_FOR_SECS));
        assert_eq!(normalize_show_for(0), DEFAULT_SHOW_FOR_SECS);
        assert_eq!(normalize_show_for(60), DEFAULT_SHOW_FOR_SECS);
    }
}
