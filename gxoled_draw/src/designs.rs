//! Clock styles of v0.8.0, recreated from the clock views of OLED_Customizer by 0z-zy
//! (<https://github.com/0z-zy/OLED_Customizer>, MIT licence, `src/oled/views/clock.rs`): Clean Digital, Big Bold,
//! Split Tech, Right Calendar, Modern Analog (plus a square variant of it) and Minimal Pill.
//!
//! Those designs are made for 128 × 40 keyboard screens. Every element keeps its size, font and distance to its
//! neighbours; the battery of the original is left out (the designs use their no-battery layout). Each style is
//! rendered as one block, full screen width and only as tall as its content, which the clock placement centres
//! on the 128 × 64 screen (and the burn-in protection may move). Minimal Pill frames the whole screen and is
//! therefore 128 × 64; its bottom bar shows the progress of the playing media (seconds when nothing plays).
//!
//! Fonts: the original uses DS-Digital, Verdana Bold and Munro Small. Those files cannot be shipped with GxOled,
//! so the same sizes are drawn with look-alikes under free licences: seven-segment digits drawn by `faces::Seg`,
//! DSEG14 for the small segment text, DejaVu Sans Bold at Verdana's pixel sizes (11 and 9 px: 8 and 7 px capitals)
//! and Tiny5 for Munro (see `faces.rs`). The text positions are chosen so that the ink lands on the rows of the
//! original's preview (checked against OLED_Customizer's `preview_sheet.png`); widths differ by a pixel or two
//! where DejaVu's letters are narrower or wider than Verdana's.

use crate::faces::{Align, PIX5, SANS9, SANS11, SEG_BIG, SEG_HUGE, SEG_MED, SEG14};
use crate::gfx::{Canvas, Clip};
use chrono::{DateTime, Datelike, Local, Timelike, Weekday};
use gxoled_lib::Bitmap;
use std::f32::consts::{FRAC_PI_2, PI};

/// Which of the v0.8.0 designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Design {
    CleanDigital,
    BigBold,
    SplitTech,
    RightCalendar,
    ModernAnalog,
    ModernSquare,
    MinimalPill,
}

/// Progress of the playing media for Minimal Pill.
#[derive(Clone, Debug, PartialEq)]
pub struct PillMedia {
    /// 0.0 ..= 1.0; `None` when the player reports no timeline (the bar then counts the seconds).
    pub fraction: Option<f32>,
    /// Shown small between the time and the bar; scrolls when it is too long.
    pub title: String,
    /// Milliseconds since the title appeared (drives the scrolling).
    pub elapsed_ms: u64,
}

const W: i32 = 128;

pub fn day_abbrev(weekday: Weekday, turkish: bool) -> &'static str {
    let i = weekday.num_days_from_monday() as usize;
    if turkish {
        ["PZT", "SAL", "ÇAR", "PER", "CUM", "CMT", "PAZ"][i]
    } else {
        ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"][i]
    }
}

pub fn month_abbrev(month: u32, turkish: bool) -> &'static str {
    let i = (month.clamp(1, 12) - 1) as usize;
    if turkish {
        [
            "OCA", "ŞUB", "MAR", "NİS", "MAY", "HAZ", "TEM", "AĞU", "EYL", "EKİ", "KAS", "ARA",
        ][i]
    } else {
        [
            "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
        ][i]
    }
}

struct Time {
    hh_mm: String,
    hh_mm_ss: String,
    am_pm: Option<&'static str>,
}

fn time_strings(now: &DateTime<Local>, twelve_hour: bool, turkish: bool) -> Time {
    let h24 = now.hour();
    let (h, am_pm) = if twelve_hour {
        let suffix = match (turkish, h24 < 12) {
            (true, true) => "ÖÖ",
            (true, false) => "ÖS",
            (false, true) => "AM",
            (false, false) => "PM",
        };
        ((h24 + 11) % 12 + 1, Some(suffix))
    } else {
        (h24, None)
    };
    let hh_mm = format!("{h:02}:{:02}", now.minute());
    let hh_mm_ss = format!("{hh_mm}:{:02}", now.second());
    Time { hh_mm, hh_mm_ss, am_pm }
}

/// Height of the block a design draws (the full screen for Minimal Pill).
pub fn height(design: Design) -> usize {
    match design {
        Design::CleanDigital => 33,
        Design::BigBold => 15,
        Design::SplitTech => 34,
        // From row 2: the accents of the top-left text (Turkish ÖÖ, ŞUB, NİS) sit above the card.
        Design::RightCalendar => 35,
        Design::ModernAnalog | Design::ModernSquare => 35,
        Design::MinimalPill => 64,
    }
}

/// Draw one design for `now`. The result is 128 px wide and [`height`] tall.
pub fn render(
    design: Design,
    now: DateTime<Local>,
    twelve_hour: bool,
    turkish: bool,
    media: Option<&PillMedia>,
) -> Bitmap {
    if design == Design::MinimalPill {
        return minimal_pill(now, twelve_hour, turkish, media);
    }
    // Drawn in the original 128 × 40 coordinates, then the rows of the block are cut out.
    let mut c = Bitmap::new(W as usize, 40, false);
    let t = time_strings(&now, twelve_hour, turkish);
    let day = day_abbrev(now.weekday(), turkish);
    let mon = month_abbrev(now.month(), turkish);
    let top = match design {
        Design::CleanDigital => {
            let left = SEG_BIG.draw(&mut c, 64, 4, &t.hh_mm_ss, Align::Center, true);
            if let Some(ap) = t.am_pm {
                // The original shows AM / PM only without seconds (Munro at y 14, right of the time); GxOled always
                // shows the seconds, so it goes there anyway: in 12-hour mode the time is ambiguous without it.
                let right = left + SEG_BIG.width(&t.hh_mm_ss);
                PIX5.draw(&mut c, (right + 3).min(W - 1 - PIX5.width(ap)), 14, ap, Align::Left, true);
            }
            // Hairline rule with 2 px end caps.
            c.hline(12, 115, 23, true);
            c.fill_rect(10, 22, 2, 3, true);
            c.fill_rect(116, 22, 2, 3, true);
            let date = format!("{day} {:02}/{:02}/{:04}", now.day(), now.month(), now.year());
            SEG14.draw(&mut c, 64, 27, &date, Align::Center, true);
            4
        }
        Design::BigBold => {
            let left = SEG_BIG.draw(&mut c, 64, 12, &t.hh_mm_ss, Align::Center, true);
            if let Some(ap) = t.am_pm {
                let right = left + SEG_BIG.width(&t.hh_mm_ss);
                PIX5.draw(
                    &mut c,
                    (right + 3).min(W - 1 - PIX5.width(ap)),
                    22,
                    ap,
                    Align::Left,
                    true,
                );
            }
            12
        }
        Design::SplitTech => {
            calendar_card(&mut c, 3, day, now.day(), None);
            let sub = match t.am_pm {
                Some(ap) => format!("{mon} {} {ap}", now.year()),
                None => format!("{mon} {:04}", now.year()),
            };
            SEG_MED.draw(&mut c, 83, 11, &t.hh_mm_ss, Align::Center, true);
            SANS9.draw(&mut c, 83, 29, &sub, Align::Center, true);
            3
        }
        Design::RightCalendar => {
            calendar_card(&mut c, 92, day, now.day(), Some(mon));
            let top_left = match t.am_pm {
                Some(ap) => format!("{mon} {:04} {ap}", now.year()),
                None => format!("{mon} {:04}", now.year()),
            };
            SANS9.draw(&mut c, 3, 4, &top_left, Align::Left, true);
            c.hline(3, 87, 14, true);
            SEG_BIG.draw(&mut c, 45, 20, &t.hh_mm_ss, Align::Center, true);
            2
        }
        Design::ModernAnalog | Design::ModernSquare => {
            dial(&mut c, 22, 20, 17, design == Design::ModernSquare, &now);
            SEG_MED.draw(&mut c, 46, 8, &t.hh_mm, Align::Left, true);
            if let Some(ap) = t.am_pm {
                PIX5.draw(&mut c, 46 + SEG_MED.width(&t.hh_mm) + 4, 16, ap, Align::Left, true);
            }
            let date = format!("{day} {:02}/{:02}", now.day(), now.month());
            SEG14.draw(&mut c, 46, 25, &date, Align::Left, true);
            3
        }
        Design::MinimalPill => unreachable!(),
    };
    c.crop(0, top, W as usize, height(design))
}

/// A 34 × 34 calendar card: inverted day header, day of the month, optionally the month below it.
fn calendar_card(c: &mut Bitmap, x: i32, day: &str, dom: u32, month: Option<&str>) {
    c.rounded_rect(x, 3, 34, 34, true);
    c.fill_rect(x + 1, 4, 32, 10, true);
    SANS9.draw(c, x + 17, 5, day, Align::Center, false);
    let dom = format!("{dom:02}");
    match month {
        None => {
            SANS11.draw(c, x + 17, 22, &dom, Align::Center, true);
        }
        Some(mon) => {
            SANS11.draw(c, x + 17, 18, &dom, Align::Center, true);
            PIX5.draw(c, x + 17, 29, mon, Align::Center, true);
        }
    }
}

/// The analog dial of Modern Analog: radius `r` around (`cx`, `cy`), 12 ticks (longer at 12, 3, 6 and 9), hour
/// hand 2 px wide, minute hand, second hand. `square` frames it with a rounded square instead of a circle and puts
/// the ticks on the square's edge, like GxOled's square analog clock.
fn dial(c: &mut Bitmap, cx: i32, cy: i32, r: i32, square: bool, now: &DateTime<Local>) {
    if square {
        c.rounded_rect(cx - r, cy - r, 2 * r + 1, 2 * r + 1, true);
    } else {
        c.circle(cx, cy, r, true);
    }
    for i in 0..12 {
        let ang = i as f32 * PI / 6.0 - FRAC_PI_2;
        let (ux, uy) = (ang.cos(), ang.sin());
        // Distance from the centre to the frame along this direction.
        let edge = if square {
            (r as f32) / ux.abs().max(uy.abs())
        } else {
            r as f32
        };
        let inner = edge - if i % 3 == 0 { 4.0 } else { 2.0 };
        let outer = edge - 1.0;
        c.line(
            cx + (inner * ux).round() as i32,
            cy + (inner * uy).round() as i32,
            cx + (outer * ux).round() as i32,
            cy + (outer * uy).round() as i32,
            true,
        );
    }
    let h_ang = ((now.hour() % 12) as f32 + now.minute() as f32 / 60.0) * PI / 6.0 - FRAC_PI_2;
    let m_ang = now.minute() as f32 * PI / 30.0 - FRAC_PI_2;
    let s_ang = now.second() as f32 * PI / 30.0 - FRAC_PI_2;
    let hand = |ang: f32, len: f32| {
        (
            cx + (len * ang.cos()).round() as i32,
            cy + (len * ang.sin()).round() as i32,
        )
    };
    let (hx, hy) = hand(h_ang, 9.0);
    c.line(cx, cy, hx, hy, true);
    c.line(cx + 1, cy, hx + 1, hy, true);
    let (mx, my) = hand(m_ang, 13.0);
    c.line(cx, cy, mx, my, true);
    let (sx, sy) = hand(s_ang, 14.0);
    c.line(cx, cy, sx, sy, true);
    c.fill_circle(cx, cy, 1, true);
}

/// Text that scrolls when it does not fit `w`: a pause, a slow scroll to the end, a pause, back to the start.
pub fn scrolling_text(
    c: &mut Bitmap,
    face: &crate::faces::Face,
    x: i32,
    y: i32,
    w: i32,
    text: &str,
    centre: bool,
    elapsed_ms: u64,
) {
    let text_w = face.width(text);
    let clip = Clip::new(x, 0, w, c.h as i32);
    let offset = if text_w <= w {
        if centre { (w - text_w) / 2 } else { 0 }
    } else {
        // As OLED_Customizer: one pixel per 100 ms tick, 20 ticks of pause at each end.
        const PAUSE_MS: u64 = 2000;
        const PX_PER_S: u64 = 10;
        let overflow = (text_w - w + 2) as u64;
        let travel_ms = overflow * 1000 / PX_PER_S;
        let cycle = 2 * PAUSE_MS + travel_ms;
        let s = elapsed_ms % cycle;
        if s <= PAUSE_MS {
            0
        } else if s >= PAUSE_MS + travel_ms {
            -(overflow as i32)
        } else {
            -(((s - PAUSE_MS) * PX_PER_S / 1000) as i32)
        }
    };
    face.draw_clipped(c, x + offset, y, text, Align::Left, true, clip);
}

/// Minimal Pill on the whole screen: corner brackets, the time in the middle and a thin bar at the bottom. The bar
/// shows the playing media's progress (and its title appears above the bar), otherwise the seconds of the minute.
fn minimal_pill(now: DateTime<Local>, twelve_hour: bool, turkish: bool, media: Option<&PillMedia>) -> Bitmap {
    const H: i32 = 64;
    let mut c = Bitmap::new(W as usize, H as usize, false);
    // Viewfinder brackets in the four corners.
    c.hline(3, 10, 3, true);
    c.vline(3, 3, 10, true);
    c.hline(W - 11, W - 4, 3, true);
    c.vline(W - 4, 3, 10, true);
    c.hline(3, 10, H - 6, true);
    c.vline(3, H - 13, H - 6, true);
    c.hline(W - 11, W - 4, H - 6, true);
    c.vline(W - 4, H - 13, H - 6, true);

    let t = time_strings(&now, twelve_hour, turkish);
    let time_y = if media.is_some() { 20 } else { 24 };
    let left = SEG_BIG.draw(&mut c, 64, time_y, &t.hh_mm_ss, Align::Center, true);
    if let Some(ap) = t.am_pm {
        // The original shows AM / PM only without seconds; GxOled always shows the seconds, so it goes under them.
        let right = left + SEG_BIG.width(&t.hh_mm_ss);
        PIX5.draw(&mut c, right, time_y + 18, ap, Align::Right, true);
    }

    let seconds = (now.second() + 1) as f32 / 60.0;
    let fraction = match media {
        Some(m) => {
            scrolling_text(&mut c, &PIX5, 14, 44, W - 28, &m.title, true, m.elapsed_ms);
            m.fraction.map_or(seconds, |f| f.clamp(0.0, 1.0))
        }
        None => seconds,
    };
    let bar_w = ((fraction * 108.0).round() as i32).clamp(2, 108);
    c.hline(10, 117, H - 2, true);
    c.fill_rect(10, H - 3, bar_w, 2, true);
    c
}

/// A big `HH:MM` for previews of the huge digits (used by tests to keep the face in use).
pub fn huge_time(now: &DateTime<Local>) -> Bitmap {
    let mut c = Bitmap::new(W as usize, 24, false);
    SEG_HUGE.draw(
        &mut c,
        64,
        0,
        &time_strings(now, false, false).hh_mm,
        Align::Center,
        true,
    );
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::ascii;
    use chrono::TimeZone;

    fn at(h: u32, m: u32, s: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 11, 24, h, m, s).single().unwrap()
    }

    const ALL: [Design; 7] = [
        Design::CleanDigital,
        Design::BigBold,
        Design::SplitTech,
        Design::RightCalendar,
        Design::ModernAnalog,
        Design::ModernSquare,
        Design::MinimalPill,
    ];

    fn lit(b: &Bitmap) -> usize {
        b.data.iter().filter(|p| *p).count()
    }

    #[test]
    fn every_design_has_its_size_and_ink() {
        for d in ALL {
            for twelve in [false, true] {
                for tr in [false, true] {
                    let b = render(d, at(19, 2, 34), twelve, tr, None);
                    assert_eq!((b.w, b.h), (128, height(d)), "{d:?}");
                    assert!(lit(&b) > 150, "{d:?} draws something:\n{}", ascii(&b));
                }
            }
        }
    }

    #[test]
    fn nothing_is_cut_off_at_the_block_edges() {
        // The rows next to the cut must be empty in the 40-row original, i.e. the block holds all the ink.
        for d in ALL.into_iter().filter(|d| *d != Design::MinimalPill) {
            let b = render(d, at(23, 59, 59), true, true, None);
            let first_row_lit = (0..128).any(|x| b.data[x]);
            let last = b.h - 1;
            let last_row_lit = (0..128).any(|x| b.data[last * 128 + x]);
            assert!(first_row_lit && last_row_lit, "{d:?} block is tight:\n{}", ascii(&b));
        }
    }

    #[test]
    fn designs_differ_and_follow_the_time() {
        let pictures: Vec<_> = ALL
            .iter()
            .map(|d| ascii(&render(*d, at(19, 2, 34), false, false, None)))
            .collect();
        for i in 0..pictures.len() {
            for j in i + 1..pictures.len() {
                assert_ne!(pictures[i], pictures[j], "{:?} vs {:?}", ALL[i], ALL[j]);
            }
        }
        for d in ALL {
            assert_ne!(
                render(d, at(19, 2, 34), false, false, None),
                render(d, at(19, 2, 35), false, false, None),
                "{d:?}"
            );
        }
    }

    #[test]
    fn the_pill_bar_shows_media_progress() {
        let half = PillMedia {
            fraction: Some(0.5),
            title: "Midnight City".into(),
            elapsed_ms: 0,
        };
        let b = render(Design::MinimalPill, at(19, 2, 34), false, false, Some(&half));
        let bar_end = (10..118).rev().find(|&x| b.get(x, 61)).unwrap();
        assert_eq!(bar_end, 10 + 54 - 1, "{}", ascii(&b));
        let none = render(Design::MinimalPill, at(19, 2, 59), false, false, None);
        assert!((10..118).all(|x| none.get(x, 61)), "a full minute fills the bar");
    }

    #[test]
    fn long_titles_scroll_and_short_ones_stay() {
        let mut a = Bitmap::new(60, 8, false);
        let mut b = Bitmap::new(60, 8, false);
        scrolling_text(&mut a, &PIX5, 0, 1, 60, "A very long title that does not fit", false, 0);
        scrolling_text(
            &mut b,
            &PIX5,
            0,
            1,
            60,
            "A very long title that does not fit",
            false,
            4000,
        );
        assert_ne!(a, b);
        let mut c = Bitmap::new(60, 8, false);
        let mut d = Bitmap::new(60, 8, false);
        scrolling_text(&mut c, &PIX5, 0, 1, 60, "M83", true, 0);
        scrolling_text(&mut d, &PIX5, 0, 1, 60, "M83", true, 9000);
        assert_eq!(c, d);
        assert!(lit(&huge_time(&at(19, 2, 0))) > 100);
    }

    #[test]
    fn the_accents_of_the_top_line_are_not_cut_off() {
        // Right Calendar, Turkish, 12-hour, August: "AĞU 2026 ÖS" — the breve and the dots are above the capitals.
        let aug = Local.with_ymd_and_hms(2026, 8, 19, 15, 4, 5).single().unwrap();
        let b = render(Design::RightCalendar, aug, true, true, None);
        assert_eq!(b.h, height(Design::RightCalendar));
        let lit_in_row = |y: i32| (0..90).any(|x| b.get(x, y));
        assert!(lit_in_row(0), "accents in the first row of the block:\n{}", ascii(&b));
        let english = render(Design::RightCalendar, aug, true, false, None);
        assert!(!(0..90).any(|x| english.get(x, 0)), "no accents in English");
    }
}
