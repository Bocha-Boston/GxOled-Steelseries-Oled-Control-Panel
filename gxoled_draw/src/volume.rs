//! Volume widget (v0.9.0): the Windows master volume and a live stereo level meter on one screen. It replaces the
//! separate "Volume" and "Volume Meter" animations of v0.8.0.
//!
//! Everything stays 4 px away from the edges: the OLED pixel shift moves whole frames up to 4 px.

use crate::faces::{Align, PIX5, SANS9, SEG_MED};
use crate::gfx::Canvas;
use gxoled_lib::Bitmap;

const W: i32 = 128;

/// What the screen shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VolumeView {
    /// Master volume 0..=1; `None` when there is no output device.
    pub level: Option<f32>,
    pub muted: bool,
    /// Per channel (at most two are drawn): the meter level and its peak hold, both 0..=1.
    pub channels: Vec<(f32, f32)>,
}

/// Meter ballistics: instant attack, a steady fall, and a peak mark that holds for a second.
#[derive(Clone, Debug, Default)]
pub struct Meter {
    level: Vec<f32>,
    hold: Vec<f32>,
    held_for: Vec<f32>,
}

/// The meter shows 48 dB: quiet music still moves it, as on a mixing desk.
const RANGE_DB: f32 = 48.0;
/// Full scale per second.
const FALL: f32 = 1.5;
const HOLD_FALL: f32 = 0.6;
const HOLD_SECONDS: f32 = 1.0;

/// A linear peak (0..=1) on the meter's scale (0..=1).
pub fn meter_scale(peak: f32) -> f32 {
    if !peak.is_finite() || peak <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * peak.min(1.0).log10();
    ((db + RANGE_DB) / RANGE_DB).clamp(0.0, 1.0)
}

impl Meter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Take the peaks measured since the last call (linear, one per channel), `dt` seconds later.
    pub fn update(&mut self, peaks: &[f32], dt: f32) {
        let n = peaks.len().min(2);
        if self.level.len() != n {
            self.level = vec![0.0; n];
            self.hold = vec![0.0; n];
            self.held_for = vec![0.0; n];
        }
        let dt = dt.clamp(0.0, 1.0);
        for (i, peak) in peaks.iter().take(n).enumerate() {
            let target = meter_scale(*peak);
            self.level[i] = if target >= self.level[i] { target } else { (self.level[i] - FALL * dt).max(target) };
            if self.level[i] >= self.hold[i] {
                self.hold[i] = self.level[i];
                self.held_for[i] = 0.0;
            } else {
                self.held_for[i] += dt;
                if self.held_for[i] > HOLD_SECONDS {
                    self.hold[i] = (self.hold[i] - HOLD_FALL * dt).max(self.level[i]);
                }
            }
        }
    }

    /// (level, hold) per channel.
    pub fn channels(&self) -> Vec<(f32, f32)> {
        self.level.iter().copied().zip(self.hold.iter().copied()).collect()
    }
}

const SPEAKER: &[&str] = &[
    "......#....",
    ".....##....",
    "....###....",
    "#######....",
    "#######....",
    "#######....",
    "#######....",
    "....###....",
    ".....##....",
    "......#....",
];
/// Sound waves, drawn right of the speaker by volume (one to three).
const WAVES: [&[&str]; 3] = [
    &["", "", "", "........#", ".........#", ".........#", "........#"],
    &["", "", "..........#", "...........#", "...........#", "...........#", "...........#", "..........#"],
    &["", ".............#", "..............#", "..............#", "..............#", "..............#", "..............#", "..............#", ".............#"],
];
const CROSS: &[&str] = &["", "", "", "#...#", ".#.#.", "..#..", ".#.#.", "#...#"];

/// The 128 × 64 screen.
pub fn render(v: &VolumeView, turkish: bool) -> Bitmap {
    let mut c = Bitmap::new(W as usize, 64, false);
    let Some(level) = v.level.map(|l| if l.is_finite() { l.clamp(0.0, 1.0) } else { 0.0 }) else {
        let text = if turkish { "Ses aygıtı yok" } else { "No audio device" };
        SANS9.draw(&mut c, W / 2, 28, text, Align::Center, true);
        return c;
    };
    let percent = (level * 100.0).round() as i32;

    // Header: speaker, waves or a cross, and the volume in segment digits.
    c.art(5, 6, SPEAKER, true);
    if v.muted {
        c.art(5 + 9, 6, CROSS, true);
    } else {
        let waves = match percent {
            0 => 0,
            1..=33 => 1,
            34..=66 => 2,
            _ => 3,
        };
        for wave in &WAVES[..waves] {
            c.art(5, 6, wave, true);
        }
    }
    let label = if turkish { "SES" } else { "VOLUME" };
    SANS9.draw(&mut c, 25, 8, label, Align::Left, true);
    if v.muted {
        let text = if turkish { "KAPALI" } else { "MUTED" };
        SANS9.draw(&mut c, W - 5, 8, text, Align::Right, true);
    } else {
        let right = W - 5 - SANS9.width("%");
        SANS9.draw(&mut c, W - 5, 8, "%", Align::Right, true);
        SEG_MED.draw_mono(&mut c, right - 2, 4, &percent.to_string(), Align::Right, true);
    }

    // Master volume bar, in ten blocks; a muted volume is drawn hatched.
    let (bx, by, bw, bh) = (4, 22, W - 8, 10);
    c.rounded_rect(bx, by, bw, bh, true);
    let inner = bw - 4;
    let fill = (inner as f32 * level).round() as i32;
    for px in 0..fill {
        let x = bx + 2 + px;
        // A dark notch every tenth.
        if px > 0 && (px * 10) % inner < 10 && px < inner - 1 {
            continue;
        }
        for py in by + 2..by + bh - 2 {
            if !v.muted || (x + py) % 2 == 0 {
                c.pixel(x, py, true);
            }
        }
    }

    // Live level meter: one row per channel (L / R), thin segments, with a peak mark.
    let rows: Vec<(&str, (f32, f32))> = match v.channels.len() {
        0 => Vec::new(),
        1 => vec![("", v.channels[0])],
        _ => vec![("L", v.channels[0]), ("R", v.channels[1])],
    };
    let first_y = if rows.len() == 1 { 43 } else { 38 };
    let (mx, mw) = (13, W - 4 - 13);
    for (i, (name, (lvl, hold))) in rows.iter().enumerate() {
        let y = first_y + i as i32 * 11;
        PIX5.draw(&mut c, 4, y + 1, name, Align::Left, true);
        // The scale: a dotted base line.
        for x in (mx..mx + mw).step_by(2) {
            c.pixel(x, y + 8, true);
        }
        let lit = (mw as f32 * lvl.clamp(0.0, 1.0)).round() as i32;
        for x in (mx..mx + lit).step_by(3) {
            c.vline(x, y, y + 6, true);
            c.vline(x + 1, y, y + 6, true);
        }
        let hx = mx + ((mw - 2) as f32 * hold.clamp(0.0, 1.0)).round() as i32;
        if *hold > 0.02 {
            c.vline(hx, y - 1, y + 7, true);
            c.vline(hx + 1, y - 1, y + 7, true);
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit_rows(b: &Bitmap) -> (usize, usize) {
        let rows: Vec<usize> = (0..b.h).filter(|y| (0..b.w).any(|x| b.data[y * b.w + x])).collect();
        (*rows.first().unwrap(), *rows.last().unwrap())
    }

    fn lit_cols(b: &Bitmap) -> (usize, usize) {
        let cols: Vec<usize> = (0..b.w).filter(|x| (0..b.h).any(|y| b.data[y * b.w + x])).collect();
        (*cols.first().unwrap(), *cols.last().unwrap())
    }

    #[test]
    fn everything_stays_clear_of_the_pixel_shift() {
        for level in [0.0, 0.07, 0.5, 1.0] {
            for muted in [false, true] {
                for channels in [vec![], vec![(1.0, 1.0)], vec![(1.0, 1.0), (1.0, 1.0)]] {
                    let b = render(&VolumeView { level: Some(level), muted, channels }, false);
                    let (top, bottom) = lit_rows(&b);
                    let (left, right) = lit_cols(&b);
                    assert!(top >= 4 && bottom <= 59 && left >= 4 && right <= 123, "{level} {muted}: {top}..{bottom} {left}..{right}");
                }
            }
        }
    }

    #[test]
    fn the_bar_follows_the_volume_and_mute_hatches_it() {
        let count = |b: &Bitmap| (24..30).map(|y| (0..128).filter(|x| b.data[y * 128 + x]).count()).sum::<usize>();
        let quiet = render(&VolumeView { level: Some(0.2), ..Default::default() }, false);
        let loud = render(&VolumeView { level: Some(0.8), ..Default::default() }, false);
        let muted = render(&VolumeView { level: Some(0.8), muted: true, ..Default::default() }, false);
        assert!(count(&loud) > count(&quiet) * 3);
        assert!(count(&muted) < count(&loud) * 2 / 3 && count(&muted) > count(&quiet));
        // NaN or out-of-range values from the driver do not panic or overflow.
        render(&VolumeView { level: Some(f32::NAN), muted: false, channels: vec![(f32::NAN, 7.0), (-1.0, f32::INFINITY)] }, true);
        render(&VolumeView { level: Some(5.0), ..Default::default() }, true);
    }

    #[test]
    fn no_device_is_said_in_words() {
        let b = render(&VolumeView::default(), false);
        assert!(b.data.iter().any(|p| p));
    }

    #[test]
    fn the_meter_rises_at_once_falls_slowly_and_holds_its_peak() {
        assert_eq!(meter_scale(1.0), 1.0);
        assert_eq!(meter_scale(0.0), 0.0);
        assert!((meter_scale(10f32.powf(-24.0 / 20.0)) - 0.5).abs() < 1e-4, "-24 dB is the middle");
        assert_eq!(meter_scale(f32::NAN), 0.0);
        let mut m = Meter::new();
        m.update(&[1.0, 0.0], 0.033);
        assert_eq!(m.channels(), vec![(1.0, 1.0), (0.0, 0.0)]);
        m.update(&[0.0, 0.0], 0.1);
        let (level, hold) = m.channels()[0];
        assert!((level - 0.85).abs() < 1e-4 && hold == 1.0, "{level} {hold}");
        for _ in 0..10 {
            m.update(&[0.0, 0.0], 0.1);
        }
        let (level, hold) = m.channels()[0];
        assert_eq!(level, 0.0);
        assert!(hold < 1.0 && hold > 0.0, "the hold starts falling after a second: {hold}");
        // Four channels: two are shown; a change of the channel count starts afresh.
        m.update(&[0.5, 0.5, 0.5, 0.5], 0.03);
        assert_eq!(m.channels().len(), 2);
        m.update(&[0.5], 0.03);
        assert_eq!(m.channels().len(), 1);
    }
}
