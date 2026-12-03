//! System monitor screens of v0.8.0. Three are recreated from the hardware view of OLED_Customizer by 0z-zy
//! (<https://github.com/0z-zy/OLED_Customizer>, MIT licence, `src/oled/views/hw_monitor.rs`, icons from `icons.rs`):
//! 3-Column, Meter Bars and Compact Split (128 × 40 designs, centred on the 128 × 64 screen). The fourth,
//! History, is GxOled's own: the load of the last two minutes as two graphs, in the manner of SteelClock's graph
//! mode.
//!
//! Every value is optional. A value the PC does not provide (no temperature sensor app running, no FPS source)
//! is shown as `--`, never as a made-up number.

use crate::faces::{Align, PIX5, SANS9, SANS11};
use crate::gfx::Canvas;
use gxoled_lib::Bitmap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MonitorStyle {
    ThreeColumn,
    MeterBars,
    CompactSplit,
    History,
}

/// One reading of the monitored values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HwStats {
    /// Percent.
    pub cpu_load: Option<f32>,
    /// °C.
    pub cpu_temp: Option<f32>,
    pub gpu_load: Option<f32>,
    pub gpu_temp: Option<f32>,
    /// GB of 1024³ bytes, like the original (`hardware.rs` divides by 1024³).
    pub ram_used_gb: Option<f32>,
    pub ram_total_gb: Option<f32>,
    pub ram_load: Option<f32>,
    pub fps: Option<f32>,
    /// The third column shows the frame rate instead of the installed memory.
    pub show_fps: bool,
    /// Load history (percent, oldest first) for the History style.
    pub cpu_history: Vec<f32>,
    pub gpu_history: Vec<f32>,
}

const W: i32 = 128;

const ICON_CPU: &[&str] = &[
    "...#.##.#...",
    "...#.##.#...",
    "..########..",
    "##........##",
    "..#.####.#..",
    "##..####..##",
    "##..####..##",
    "..#.####.#..",
    "##........##",
    "..########..",
    "...#.##.#...",
    "...#.##.#...",
];
const ICON_GPU: &[&str] = &[
    "............",
    ".##########.",
    "#..........#",
    "#.##..###..#",
    "#.##.#...#.#",
    "#.##.#.#.#.#",
    "#.##.#...#.#",
    "#.##..###..#",
    "#..........#",
    ".##########.",
    "..###..##...",
    "............",
];
const ICON_RAM: &[&str] = &[
    "............",
    "............",
    ".##########.",
    "#..........#",
    "#.##.##.##.#",
    "#.##.##.##.#",
    "#.##.##.##.#",
    "#..........#",
    ".##########.",
    "..##.##.##..",
    "............",
    "............",
];

/// A value that can be shown: finite and within `-limit..=limit` (a sensor can report NaN or garbage).
fn shown(v: Option<f32>, limit: f32) -> Option<f32> {
    v.filter(|v| v.is_finite() && v.abs() <= limit)
}

fn temp(t: Option<f32>) -> String {
    shown(t, 999.0)
        .map(|t| format!("{}°", t.round() as i32))
        .unwrap_or_else(|| "--".into())
}

fn pct(v: Option<f32>) -> String {
    shown(v, 1000.0)
        .map(|v| format!("{}%", v.round().clamp(0.0, 100.0) as i32))
        .unwrap_or_else(|| "--".into())
}

fn ram_used(s: &HwStats) -> String {
    shown(s.ram_used_gb, 99_999.0)
        .map(|g| format!("{g:.1}G"))
        .unwrap_or_else(|| "--".into())
}

/// Frame rate, or the installed memory, for the third column.
fn ram_sub(s: &HwStats) -> String {
    if s.show_fps {
        match shown(s.fps, 99_999.0) {
            Some(f) if f >= 1.0 => format!("{} FPS", f.round() as i32),
            _ => "-- FPS".into(),
        }
    } else {
        shown(s.ram_total_gb, 99_999.0)
            .map(|g| format!("{}GB", g.round() as i32))
            .unwrap_or_else(|| "--".into())
    }
}

fn meter(c: &mut Bitmap, x: i32, y: i32, w: i32, h: i32, percent: Option<f32>) {
    c.rounded_rect(x, y, w, h, true);
    let p = percent.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
    let inner = ((w - 4) as f32 * p).round() as i32;
    if inner > 0 {
        c.fill_rect(x + 2, y + 2, inner, (h - 4).max(1), true);
    }
}

/// The 128 × 64 screen of `style` for `s`.
pub fn render(style: MonitorStyle, s: &HwStats) -> Bitmap {
    if style == MonitorStyle::History {
        return history(s);
    }
    let mut c = Bitmap::new(W as usize, 40, false);
    let (cpu_t, gpu_t) = (temp(s.cpu_temp), temp(s.gpu_temp));
    let (cpu_l, gpu_l) = (pct(s.cpu_load), pct(s.gpu_load));
    let (ram_u, sub) = (ram_used(s), ram_sub(s));
    match style {
        MonitorStyle::ThreeColumn => {
            let col = W / 3;
            let centres = [col / 2, col + col / 2, 2 * col + col / 2];
            for x in [col, 2 * col] {
                for y in (4..36).step_by(3) {
                    c.pixel(x, y, true);
                }
            }
            for (i, (icon, top, bottom)) in [
                (ICON_CPU, &cpu_t, &cpu_l),
                (ICON_GPU, &gpu_t, &gpu_l),
                (ICON_RAM, &ram_u, &sub),
            ]
            .into_iter()
            .enumerate()
            {
                let cx = centres[i];
                c.art(cx - 6, 1, icon, true);
                SANS11.draw(&mut c, cx, 16, top, Align::Center, true);
                // A long third value (e.g. "144 FPS") steps down to the smaller faces, as in the original; the
                // outer columns keep 4 px from the screen edges (OLED pixel shift).
                let room = col - 8;
                if SANS11.width(bottom) <= room {
                    SANS11.draw(&mut c, cx, 29, bottom, Align::Center, true);
                } else if SANS9.width(bottom) <= room {
                    SANS9.draw(&mut c, cx, 28, bottom, Align::Center, true);
                } else {
                    PIX5.draw(&mut c, cx, 28, bottom, Align::Center, true);
                }
            }
        }
        MonitorStyle::MeterBars => {
            let rows = [
                (1, ICON_CPU, cpu_t, s.cpu_load, cpu_l),
                (14, ICON_GPU, gpu_t, s.gpu_load, gpu_l),
                (27, ICON_RAM, ram_u, s.ram_load, sub),
            ];
            for (y, icon, mid, load, right) in rows {
                c.art(4, y, icon, true);
                SANS9.draw(&mut c, 19, y + 2, &mid, Align::Left, true);
                meter(&mut c, 51, y + 2, 32, 8, load);
                if SANS9.width(&right) > 38 {
                    PIX5.draw(&mut c, W - 4, y + 2, &right, Align::Right, true);
                } else {
                    SANS9.draw(&mut c, W - 4, y + 2, &right, Align::Right, true);
                }
            }
        }
        MonitorStyle::CompactSplit => {
            c.rounded_rect(4, 1, 72, 38, true);
            c.art(7, 4, ICON_CPU, true);
            SANS9.draw(&mut c, 22, 6, &cpu_t, Align::Left, true);
            SANS9.draw(&mut c, 72, 6, &cpu_l, Align::Right, true);
            c.hline(7, 72, 19, true);
            c.art(7, 22, ICON_GPU, true);
            SANS9.draw(&mut c, 22, 24, &gpu_t, Align::Left, true);
            SANS9.draw(&mut c, 72, 24, &gpu_l, Align::Right, true);
            c.rounded_rect(78, 1, 46, 38, true);
            c.art(81, 4, ICON_RAM, true);
            PIX5.draw(&mut c, 96, 7, &ram_u, Align::Left, true);
            meter(&mut c, 81, 18, 40, 7, s.ram_load);
            PIX5.draw(&mut c, 101, 29, &sub, Align::Center, true);
        }
        MonitorStyle::History => unreachable!(),
    }
    let mut screen = Bitmap::new(W as usize, 64, false);
    screen.blit(&c, 0, 12, false);
    screen
}

/// Two load graphs side by side (CPU left, GPU right) with their current values above them. Everything stays
/// 4 px away from the edges, where the OLED pixel shift would cut it off (the labels did in v0.8.0).
fn history(s: &HwStats) -> Bitmap {
    let mut c = Bitmap::new(W as usize, 64, false);
    let panels = [
        (4, "CPU", s.cpu_load, s.cpu_temp, &s.cpu_history),
        (66, "GPU", s.gpu_load, s.gpu_temp, &s.gpu_history),
    ];
    for (x, name, load, t, hist) in panels {
        PIX5.draw(&mut c, x, 4, name, Align::Left, true);
        let value = match t {
            Some(_) => format!("{} {}", pct(load), temp(t)),
            None => pct(load),
        };
        PIX5.draw(&mut c, x + 57, 4, &value, Align::Right, true);
        // Graph box 58 × 48 from y = 12 to 59; 56 columns of history inside.
        let top = 12;
        c.rect(x, top, 58, 48, true);
        let inner_h = 46;
        let cols = 56usize;
        let start = hist.len().saturating_sub(cols);
        // A line (not a filled area: a large lit block wears an OLED and draws power).
        let mut prev: Option<(i32, i32)> = None;
        for (i, v) in hist[start..].iter().enumerate() {
            let px = x + 1 + (cols - (hist.len() - start)) as i32 + i as i32;
            let py = top + inner_h - ((v.clamp(0.0, 100.0) / 100.0) * (inner_h - 1) as f32).round() as i32;
            match prev {
                Some((qx, qy)) => c.line(qx, qy, px, py, true),
                None => c.pixel(px, py, true),
            }
            prev = Some((px, py));
        }
        // Dotted 50 % line.
        for px in (x + 2..x + 57).step_by(4) {
            if !c.get(px, top + inner_h / 2 + 1) {
                c.pixel(px, top + inner_h / 2 + 1, true);
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::ascii;

    fn stats() -> HwStats {
        HwStats {
            cpu_load: Some(38.0),
            cpu_temp: Some(56.0),
            gpu_load: Some(84.0),
            gpu_temp: Some(62.0),
            ram_used_gb: Some(18.4),
            ram_total_gb: Some(32.0),
            ram_load: Some(57.0),
            fps: Some(144.0),
            show_fps: true,
            cpu_history: (0..80).map(|i| (i % 50) as f32 * 2.0).collect(),
            gpu_history: vec![10.0; 5],
        }
    }

    const ALL: [MonitorStyle; 4] = [
        MonitorStyle::ThreeColumn,
        MonitorStyle::MeterBars,
        MonitorStyle::CompactSplit,
        MonitorStyle::History,
    ];

    #[test]
    fn values_are_formatted_like_the_original() {
        let s = stats();
        assert_eq!(temp(s.cpu_temp), "56°");
        assert_eq!(pct(s.gpu_load), "84%");
        assert_eq!(ram_used(&s), "18.4G");
        assert_eq!(ram_sub(&s), "144 FPS");
        let mut no_fps = s.clone();
        no_fps.fps = None;
        assert_eq!(ram_sub(&no_fps), "-- FPS");
        no_fps.show_fps = false;
        assert_eq!(ram_sub(&no_fps), "32GB");
        assert_eq!(temp(None), "--", "a missing sensor is never shown as a number");
        // NaN, infinities and absurd values from a sensor app are not numbers either.
        assert_eq!(temp(Some(f32::NAN)), "--");
        assert_eq!(temp(Some(-1e30)), "--");
        assert_eq!(pct(Some(f32::INFINITY)), "--");
        let mut odd = s.clone();
        odd.fps = Some(f32::NAN);
        odd.ram_used_gb = Some(f32::NAN);
        assert_eq!((ram_sub(&odd), ram_used(&odd)), ("-- FPS".to_owned(), "--".to_owned()));
    }

    #[test]
    fn nothing_is_drawn_where_the_pixel_shift_cuts_it_off() {
        // The OLED shift moves frames up to 4 px each way; the 128 × 40 designs sit at y 12..52 anyway.
        let mut long = stats();
        long.cpu_load = Some(100.0);
        long.gpu_load = Some(100.0);
        long.cpu_temp = Some(100.0);
        long.gpu_temp = Some(100.0);
        long.fps = Some(999.0);
        for style in ALL {
            for s in [stats(), long.clone(), HwStats::default()] {
                let b = render(style, &s);
                for y in 0..64 {
                    for x in 0..128 {
                        if b.data[y * 128 + x] {
                            assert!((4..124).contains(&x) && (4..60).contains(&y), "{style:?} pixel at {x},{y}:\n{}", ascii(&b));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_style_renders_and_changes_with_the_values() {
        for style in ALL {
            let a = render(style, &stats());
            assert_eq!((a.w, a.h), (128, 64));
            assert!(a.data.iter().filter(|p| *p).count() > 150, "{style:?}:\n{}", ascii(&a));
            let mut b = stats();
            b.cpu_load = Some(5.0);
            b.cpu_history.push(5.0);
            assert_ne!(a, render(style, &b), "{style:?}");
            // Nothing known at all still draws the frame and dashes.
            let empty = render(style, &HwStats::default());
            assert!(empty.data.iter().filter(|p| *p).count() > 60, "{style:?}");
        }
    }
}
