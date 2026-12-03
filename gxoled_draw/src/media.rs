//! Media styles: what the OLED shows for the playing media (title, artist, progress). Recreated from the player
//! views of OLED_Customizer by 0z-zy (<https://github.com/0z-zy/OLED_Customizer>, MIT licence,
//! `src/oled/views/player.rs` and `icons.rs`): Modern Card and Centered Studio.
//!
//! The designs are 128 × 40; they keep their sizes and are centred on the 128 × 64 screen. Brand logos of the
//! original (Spotify) are not used: music shows a note, video and browsers a play button.

use crate::designs::scrolling_text;
use crate::faces::{Align, PIX5, SANS11};
use crate::gfx::Canvas;
use gxoled_lib::Bitmap;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaStyle {
    ModernCard,
    CenteredStudio,
}

/// Picks the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Music,
    Video,
}

/// One frame's worth of media information. Positions are already extrapolated to "now" by the caller.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaFrame {
    pub title: String,
    pub artist: String,
    pub kind: MediaKind,
    /// Elapsed and total time; `None` when the player does not report a timeline (live streams, some players).
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub playing: bool,
    /// Milliseconds since this title appeared (drives the scrolling).
    pub elapsed_ms: u64,
}

impl MediaFrame {
    /// 0.0 ..= 1.0, or `None` without a timeline.
    pub fn progress(&self) -> Option<f32> {
        match (self.position_ms, self.duration_ms) {
            (Some(p), Some(d)) if d > 0 => Some((p as f32 / d as f32).clamp(0.0, 1.0)),
            _ => None,
        }
    }
}

/// What the media session reported at `sampled`. The render thread turns it into a [`MediaFrame`] every frame,
/// moving the position on by the time that passed (at the reported playback rate) while it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub kind: MediaKind,
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    /// Playback rate (1.0 = normal speed).
    pub rate: f32,
    pub playing: bool,
    /// When `position_ms` was true.
    pub sampled: Instant,
    /// When this title appeared (the scrolling starts over for a new title).
    pub since: Instant,
}

impl MediaSnapshot {
    pub fn position_at(&self, now: Instant) -> Option<u64> {
        let p = self.position_ms?;
        let moved = if self.playing {
            // A rate of 0 (buffering) stands still; NaN counts as 0.
            let rate = if self.rate > 0.0 { self.rate.clamp(0.25, 4.0) } else { 0.0 };
            (now.saturating_duration_since(self.sampled).as_millis() as f64 * rate as f64) as u64
        } else {
            0
        };
        let p = p.saturating_add(moved);
        Some(match self.duration_ms {
            Some(d) if d > 0 => p.min(d),
            _ => p,
        })
    }

    pub fn frame(&self, now: Instant) -> MediaFrame {
        MediaFrame {
            title: self.title.clone(),
            artist: self.artist.clone(),
            kind: self.kind,
            position_ms: self.position_at(now),
            duration_ms: self.duration_ms,
            playing: self.playing,
            elapsed_ms: now.saturating_duration_since(self.since).as_millis() as u64,
        }
    }
}

const W: i32 = 128;

const NOTE_18: &[&str] = &[
    "..................",
    ".........########.",
    "......###########.",
    "......###########.",
    "......##.......##.",
    "......##.......##.",
    "......##.......##.",
    "......##.......##.",
    "......##.......##.",
    "......##.......##.",
    "....####.....####.",
    "..######...######.",
    ".#######..#######.",
    ".#######..#######.",
    "..#####....#####..",
];
const PLAY_18: &[&str] = &[
    "..................",
    "..................",
    "..##############..",
    ".#..............#.",
    "#................#",
    "#.....#..........#",
    "#.....###........#",
    "#.....#####......#",
    "#.....#######....#",
    "#.....#######....#",
    "#.....#####......#",
    "#.....###........#",
    "#.....#..........#",
    "#................#",
    ".#..............#.",
    "..##############..",
];
/// `m:ss`, or `h:mm:ss` from one hour on.
pub fn format_time(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The scrub bar: dotted rail, solid played part, a small knob with a 1 px black outline, end ticks. Without a
/// timeline only the rail and its ends are drawn.
fn scrub_bar(c: &mut Bitmap, x: i32, y: i32, w: i32, progress: Option<f32>) {
    if w < 10 {
        return;
    }
    let x1 = x + w - 1;
    c.vline(x, y - 1, y + 1, true);
    c.vline(x1, y - 1, y + 1, true);
    for px in (x + 2..x1 - 1).step_by(2) {
        c.pixel(px, y, true);
    }
    let Some(p) = progress else { return };
    let usable = (w - 4).max(1);
    let knob_x = x + 2 + (usable as f32 * p).round() as i32;
    if knob_x > x + 1 {
        c.fill_rect(x + 1, y, knob_x - (x + 1), 2, true);
    }
    let (kw, kh) = (3, 5);
    let ky = y - kh / 2;
    c.fill_rect(knob_x - 1, ky, kw + 2, kh, false);
    c.fill_rounded_rect(knob_x, ky, kw, kh, true);
}

fn play_pause(c: &mut Bitmap, cx: i32, y: i32, playing: bool) {
    if playing {
        c.vline(cx - 2, y, y + 4, true);
        c.vline(cx - 1, y + 1, y + 3, true);
        c.pixel(cx, y + 2, true);
    } else {
        c.fill_rect(cx - 2, y, 2, 5, true);
        c.fill_rect(cx + 1, y, 2, 5, true);
    }
}

/// The 128 × 64 screen of `style` for `m`.
pub fn render(style: MediaStyle, m: &MediaFrame) -> Bitmap {
    let mut c = Bitmap::new(W as usize, 40, false);
    let progress = m.progress();
    let pos = m.position_ms.filter(|_| progress.is_some()).map(format_time);
    let dur = m.duration_ms.filter(|_| progress.is_some()).map(format_time);
    match style {
        MediaStyle::ModernCard => {
            c.art(2, 2, if m.kind == MediaKind::Music { NOTE_18 } else { PLAY_18 }, true);
            scrolling_text(&mut c, &SANS11, 24, 3, W - 26, &m.title, false, m.elapsed_ms);
            scrolling_text(&mut c, &PIX5, 24, 16, W - 26, &m.artist, false, m.elapsed_ms);
            scrub_bar(&mut c, 2, 27, W - 4, progress);
            if let (Some(p), Some(d)) = (&pos, &dur) {
                PIX5.draw(&mut c, 2, 33, p, Align::Left, true);
                PIX5.draw(&mut c, W - 3, 33, d, Align::Right, true);
            }
            play_pause(&mut c, W / 2, 33, m.playing);
        }
        MediaStyle::CenteredStudio => {
            // Accent rule with a small diamond in the middle.
            c.hline(14, 58, 2, true);
            c.hline(69, W - 15, 2, true);
            c.pixel(63, 1, true);
            c.fill_rect(62, 2, 3, 1, true);
            c.pixel(63, 3, true);
            scrolling_text(&mut c, &SANS11, 4, 7, W - 8, &m.title, true, m.elapsed_ms);
            scrolling_text(&mut c, &PIX5, 4, 20, W - 8, &m.artist, true, m.elapsed_ms);
            if let (Some(p), Some(d)) = (&pos, &dur) {
                PIX5.draw(&mut c, 2, 32, p, Align::Left, true);
                PIX5.draw(&mut c, W - 3, 32, d, Align::Right, true);
            }
            scrub_bar(&mut c, 26, 34, W - 52, progress);
        }
    }
    let mut screen = Bitmap::new(W as usize, 64, false);
    screen.blit(&c, 0, 12, false);
    screen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::ascii;

    fn frame() -> MediaFrame {
        MediaFrame {
            title: "Midnight City".into(),
            artist: "M83".into(),
            kind: MediaKind::Music,
            position_ms: Some(84_000),
            duration_ms: Some(215_000),
            playing: true,
            elapsed_ms: 0,
        }
    }

    const ALL: [MediaStyle; 2] = [MediaStyle::ModernCard, MediaStyle::CenteredStudio];

    #[test]
    fn times_are_formatted_like_a_player() {
        assert_eq!(format_time(84_000), "1:24");
        assert_eq!(format_time(215_999), "3:35");
        assert_eq!(format_time(3_725_000), "1:02:05");
    }

    #[test]
    fn every_style_draws_a_full_screen_and_follows_the_position() {
        for s in ALL {
            let a = render(s, &frame());
            assert_eq!((a.w, a.h), (128, 64));
            assert!(a.data.iter().filter(|p| *p).count() > 120, "{s:?}:\n{}", ascii(&a));
            let mut later = frame();
            later.position_ms = Some(150_000);
            assert_ne!(a, render(s, &later), "{s:?} moves its bar");
        }
    }

    #[test]
    fn without_a_timeline_there_is_no_knob_and_no_time() {
        let mut m = frame();
        m.duration_ms = None;
        assert_eq!(m.progress(), None);
        for s in ALL {
            let b = render(s, &m);
            assert!(b.data.iter().filter(|p| *p).count() > 60, "{s:?}");
        }
        m.duration_ms = Some(0);
        assert_eq!(m.progress(), None, "a zero duration is no timeline");
    }

    #[test]
    fn the_position_moves_on_while_playing_and_stops_at_the_end() {
        let t0 = Instant::now();
        let mut snap = MediaSnapshot {
            title: "T".into(),
            artist: String::new(),
            kind: MediaKind::Video,
            position_ms: Some(10_000),
            duration_ms: Some(12_000),
            rate: 1.0,
            playing: true,
            sampled: t0,
            since: t0,
        };
        assert_eq!(
            snap.position_at(t0 + std::time::Duration::from_millis(1500)),
            Some(11_500)
        );
        assert_eq!(
            snap.position_at(t0 + std::time::Duration::from_secs(60)),
            Some(12_000),
            "never past the end"
        );
        snap.playing = false;
        assert_eq!(
            snap.position_at(t0 + std::time::Duration::from_secs(5)),
            Some(10_000),
            "paused stays"
        );
        snap.rate = 2.0;
        snap.playing = true;
        assert_eq!(
            snap.position_at(t0 + std::time::Duration::from_millis(500)),
            Some(11_000)
        );
    }

    #[test]
    fn music_and_video_have_different_icons() {
        let mut v = frame();
        v.kind = MediaKind::Video;
        assert_ne!(
            render(MediaStyle::ModernCard, &frame()),
            render(MediaStyle::ModernCard, &v)
        );
    }
}
