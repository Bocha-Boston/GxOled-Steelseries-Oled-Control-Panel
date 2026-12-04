//! The battery indicator: the headset's battery and the spare one in the base station's charging slot, drawn as
//! the base station's own screen draws them and laid over every GxOled screen.
//!
//! The icons were read pixel by pixel from macro photos of the stock screen of an Arctis Nova Pro Wireless: the
//! headset and the bolt are 8 × 9, a battery is 16 × 9 with four 2 × 5 segments, one per two gauge steps; an odd
//! step is a checkered segment; a headset that charges over its cable shows the bolt in its battery instead of the
//! segments. Like the stock screen, nothing is shown for a headset that is off or for an empty charging slot, and
//! the parts sit in the top corners where the stock screen draws them.

use crate::gfx::Canvas;
use gxoled_lib::Bitmap;

/// What the headset reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Headset {
    /// On its battery: gauge steps, 0 to 8.
    Battery(u8),
    /// Charging over its USB cable.
    CableCharging,
}

/// What the indicator shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Batteries {
    /// `None` while the headset is off.
    pub headset: Option<Headset>,
    /// Gauge steps of the spare battery in the base station, 0 to 8; 0 is an empty slot.
    pub spare: u8,
}

const HEADSET: [&str; 9] = [
    ".######.", "#......#", "#......#", "#......#", "#......#", "##....##", "###..###", "###..###", ".##..##.",
];
const BOLT: [&str; 9] = [
    "...#....", "...##...", "...###..", "...####.", "##.##.##", ".####...", "..###...", "...##...", "....#...",
];
const BATTERY: [&str; 9] = [
    ".#############..",
    "#.............#.",
    "#.............#.",
    "#.............##",
    "#.............##",
    "#.............##",
    "#.............#.",
    "#.............#.",
    ".#############..",
];

/// Width of an icon with its battery: 8 + 1 + 16.
const PART_W: i32 = 25;
const H: i32 = 9;

fn battery(c: &mut Bitmap, x: i32, y: i32, headset: Headset) {
    c.art(x, y, &BATTERY, true);
    match headset {
        // The bolt without its tips, which would fall on the outline.
        Headset::CableCharging => c.art(x + 3, y + 1, &BOLT[1..8], true),
        Headset::Battery(steps) => {
            let steps = steps.min(8);
            for segment in 0..4u8 {
                let sx = x + 2 + 3 * i32::from(segment);
                for row in 0..5 {
                    let sy = y + 2 + row;
                    if steps >= 2 * (segment + 1) {
                        c.pixel(sx, sy, true);
                        c.pixel(sx + 1, sy, true);
                    } else if steps == 2 * segment + 1 {
                        c.pixel(if row % 2 == 0 { sx } else { sx + 1 }, sy, true);
                    }
                }
            }
        }
    }
}

/// The indicator's parts where the base station's own screen draws them (measured on a macro photo): the headset at
/// the top-left corner (x 0, y 0), the spare battery at the top-right one (its tip on the last column). Each part has
/// one black pixel around it, cut off by the screen's edges, so it stays readable over any screen. Empty when there is
/// nothing to show.
pub fn render(b: &Batteries, screen_w: usize) -> Vec<(Bitmap, isize, isize)> {
    let part = |icon: &[&str], battery_fill: Headset| {
        let mut c = Bitmap::new(PART_W as usize + 2, H as usize + 2, false);
        c.art(1, 1, icon, true);
        battery(&mut c, 10, 1, battery_fill);
        c
    };
    let mut parts = Vec::new();
    if let Some(headset) = b.headset {
        parts.push((part(&HEADSET, headset), -1, -1));
    }
    if b.spare > 0 {
        let x = screen_w as isize - PART_W as isize - 1;
        parts.push((part(&BOLT, Headset::Battery(b.spare)), x, -1));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The top 10 rows of a 128-wide screen that is all lit (`lit`) or dark, with the indicator drawn over it.
    fn screen(b: &Batteries, lit: bool) -> Vec<String> {
        let mut s = Bitmap::new(128, 12, lit);
        for (part, x, y) in render(b, 128) {
            s.blit(&part, x, y, true);
        }
        (0..10)
            .map(|y| (0..128).map(|x| if s.data[y * 128 + x] { '#' } else { '.' }).collect())
            .collect()
    }

    // Read from macro photos of the stock screen (Arctis Nova Pro Wireless).
    const STOCK_HEADSET_7: [&str; 9] = [
        ".######...#############..",
        "#......#.#.............#.",
        "#......#.#.##.##.##.#..#.",
        "#......#.#.##.##.##..#.##",
        "#......#.#.##.##.##.#..##",
        "##....##.#.##.##.##..#.##",
        "###..###.#.##.##.##.#..#.",
        "###..###.#.............#.",
        ".##..##...#############..",
    ];
    const STOCK_SPARE_8: [&str; 9] = [
        "...#......#############..",
        "...##....#.............#.",
        "...###...#.##.##.##.##.#.",
        "...####..#.##.##.##.##.##",
        "##.##.##.#.##.##.##.##.##",
        ".####....#.##.##.##.##.##",
        "..###....#.##.##.##.##.#.",
        "...##....#.............#.",
        "....#.....#############..",
    ];
    const STOCK_CABLE: [&str; 9] = [
        ".######...#############..",
        "#......#.#.....##......#.",
        "#......#.#.....###.....#.",
        "#......#.#.....####....##",
        "#......#.#..##.##.##...##",
        "##....##.#...####......##",
        "###..###.#....###......#.",
        "###..###.#.....##......#.",
        ".##..##...#############..",
    ];

    #[test]
    fn the_parts_match_the_stock_screen_pixel_for_pixel_and_place() {
        let headset = screen(
            &Batteries {
                headset: Some(Headset::Battery(7)),
                spare: 0,
            },
            false,
        );
        let spare = screen(
            &Batteries {
                headset: None,
                spare: 8,
            },
            false,
        );
        let cable = screen(
            &Batteries {
                headset: Some(Headset::CableCharging),
                spare: 0,
            },
            false,
        );
        let both = screen(
            &Batteries {
                headset: Some(Headset::Battery(7)),
                spare: 8,
            },
            false,
        );
        let gap = ".".repeat(128 - 2 * 25);
        for y in 0..9 {
            assert_eq!(
                headset[y],
                format!("{}{}", STOCK_HEADSET_7[y], ".".repeat(103)),
                "headset 7/8, row {y}"
            );
            assert_eq!(
                spare[y],
                format!("{}{}", ".".repeat(103), STOCK_SPARE_8[y]),
                "spare full, row {y}"
            );
            assert_eq!(
                cable[y],
                format!("{}{}", STOCK_CABLE[y], ".".repeat(103)),
                "cable, row {y}"
            );
            assert_eq!(
                both[y],
                format!("{}{gap}{}", STOCK_HEADSET_7[y], STOCK_SPARE_8[y]),
                "both, row {y}"
            );
        }
        assert!(both[9].chars().all(|c| c == '.'), "nothing below row 8");
    }

    #[test]
    fn a_black_frame_keeps_it_readable_over_a_lit_screen() {
        let s = screen(
            &Batteries {
                headset: Some(Headset::Battery(8)),
                spare: 8,
            },
            true,
        );
        for y in 0..10 {
            assert_eq!(&s[y][25..26], ".", "black column after the headset's battery, row {y}");
            assert_eq!(&s[y][102..103], ".", "black column before the bolt, row {y}");
            assert_eq!(
                &s[y][26..102],
                "#".repeat(76),
                "the screen between the parts stays as it was, row {y}"
            );
        }
        assert_eq!(&s[9][..26], ".".repeat(26), "black row under the headset");
        assert_eq!(&s[9][102..], ".".repeat(26), "black row under the spare battery");
    }

    #[test]
    fn nothing_is_shown_for_an_off_headset_or_an_empty_slot() {
        assert!(render(&Batteries::default(), 128).is_empty());
        assert_eq!(
            render(
                &Batteries {
                    headset: None,
                    spare: 1
                },
                128
            )
            .len(),
            1
        );
        assert_eq!(
            render(
                &Batteries {
                    headset: Some(Headset::Battery(0)),
                    spare: 0
                },
                128
            )
            .len(),
            1
        );
    }

    #[test]
    fn each_two_steps_fill_one_segment() {
        // The spare battery's segments: columns 114..126 of rows 2..7.
        let lit = |steps| {
            screen(
                &Batteries {
                    headset: None,
                    spare: steps,
                },
                false,
            )[2..7]
                .iter()
                .map(|row| row[114..126].matches('#').count())
                .sum::<usize>()
        };
        assert_eq!(lit(1), 5, "one step: a checkered segment, one pixel per row");
        assert_eq!(lit(2), 10);
        assert_eq!(lit(8), 40);
        assert_eq!(lit(200), 40, "a reading over 8 is a full gauge");
        let empty = screen(
            &Batteries {
                headset: Some(Headset::Battery(0)),
                spare: 0,
            },
            false,
        );
        assert!(
            empty[2..7].iter().all(|row| row[11..23].chars().all(|c| c == '.')),
            "0 steps: an empty gauge"
        );
    }
}
