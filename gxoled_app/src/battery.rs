//! The battery indicator: what the base station reports about the batteries, and when the indicator is shown
//! over the other screens (drawing: `gxoled_draw::battery`).

use gxoled_draw::battery::{Batteries, Headset};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// When the indicator is shown.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BatteryOverlayMode {
    #[default]
    Off,
    /// For `SHOW_FOR` after a battery or the headset changes (a gauge step, a battery put in the base station, the
    /// headset switched on or plugged in).
    OnChange,
    /// While the headset runs on its battery at `LOW` steps or fewer.
    WhenLow,
    /// All the time (lit pixels that never move: burn-in risk).
    Always,
}

/// How long a change keeps the indicator up in `OnChange`.
pub const SHOW_FOR: Duration = Duration::from_secs(5);
/// Headset gauge steps (of 8) at or below which `WhenLow` shows the indicator.
pub const LOW: u8 = 2;

/// The last state the base station reported.
#[derive(Default)]
pub struct BatteryWatch {
    headset_on: bool,
    cable_charging: bool,
    headset_steps: Option<u8>,
    spare: u8,
    changed: Option<Instant>,
}

impl BatteryWatch {
    /// The headset's state (`DeviceEvent::HeadsetConnection`).
    pub fn connection(&mut self, wireless: bool, cable_charging: bool, now: Instant) {
        let before = self.batteries();
        self.headset_on = wireless;
        self.cable_charging = cable_charging;
        self.note(before, now);
    }

    /// Gauge steps of the headset and of the spare battery (`DeviceEvent::Battery`).
    pub fn battery(&mut self, headset: u8, spare: u8, now: Instant) {
        let before = self.batteries();
        self.headset_steps = Some(headset);
        self.spare = spare;
        self.note(before, now);
    }

    fn note(&mut self, before: Batteries, now: Instant) {
        if self.batteries() != before {
            self.changed = Some(now);
        }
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

    /// What the indicator shows in `mode` at `now`; `None` when it is hidden.
    pub fn shown(&self, mode: BatteryOverlayMode, now: Instant) -> Option<Batteries> {
        let b = self.batteries();
        let show = match mode {
            BatteryOverlayMode::Off => false,
            BatteryOverlayMode::Always => true,
            BatteryOverlayMode::OnChange => self.changed.is_some_and(|at| now.duration_since(at) < SHOW_FOR),
            BatteryOverlayMode::WhenLow => matches!(b.headset, Some(Headset::Battery(steps)) if steps <= LOW),
        };
        (show && b != Batteries::default()).then_some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(
            on,
            Batteries {
                headset: Some(Headset::Battery(7)),
                spare: 8
            }
        );
        let cable = watch(false, true, 5, 8, t).batteries();
        assert_eq!(
            cable.headset,
            Some(Headset::CableCharging),
            "the cable wins over the gauge"
        );
        let off = watch(false, false, 7, 0, t).batteries();
        assert_eq!(off, Batteries::default(), "headset off and empty slot: nothing");
        let mut early = BatteryWatch::default();
        early.connection(true, false, t);
        assert_eq!(
            early.batteries().headset,
            None,
            "no gauge before the first battery report"
        );
    }

    #[test]
    fn each_mode_shows_it_when_it_should() {
        let t = Instant::now();
        let w = watch(true, false, 7, 8, t);
        assert_eq!(w.shown(BatteryOverlayMode::Off, t), None);
        assert!(
            w.shown(BatteryOverlayMode::Always, t + Duration::from_secs(3600))
                .is_some()
        );
        assert!(
            w.shown(BatteryOverlayMode::OnChange, t + Duration::from_secs(4))
                .is_some()
        );
        assert_eq!(
            w.shown(BatteryOverlayMode::OnChange, t + SHOW_FOR),
            None,
            "gone after SHOW_FOR"
        );
        assert_eq!(w.shown(BatteryOverlayMode::WhenLow, t), None, "7 of 8 is not low");
        let low = watch(true, false, LOW, 8, t);
        assert!(
            low.shown(BatteryOverlayMode::WhenLow, t + Duration::from_secs(3600))
                .is_some()
        );
        let charging = watch(false, true, LOW, 8, t);
        assert_eq!(
            charging.shown(BatteryOverlayMode::WhenLow, t),
            None,
            "charging is not low"
        );
        let nothing = watch(false, false, 0, 0, t);
        assert_eq!(nothing.shown(BatteryOverlayMode::Always, t), None, "nothing to show");
    }

    #[test]
    fn only_a_real_change_shows_it_again() {
        let t = Instant::now();
        let mut w = watch(true, false, 7, 8, t);
        let later = t + Duration::from_secs(60);
        w.battery(7, 8, later);
        w.connection(true, false, later);
        assert_eq!(
            w.shown(BatteryOverlayMode::OnChange, later),
            None,
            "the same report again"
        );
        w.battery(7, 0, later);
        assert!(
            w.shown(BatteryOverlayMode::OnChange, later).is_some(),
            "spare battery taken out"
        );
        let much_later = later + Duration::from_secs(60);
        w.battery(6, 0, much_later);
        assert!(
            w.shown(BatteryOverlayMode::OnChange, much_later + Duration::from_secs(1))
                .is_some()
        );
    }
}
