//! Pixel primitives for the widget designs of v0.8.0 (clock styles, media styles, system monitor, calculator).
//! Everything is drawn straight into a [`Bitmap`]; pixels outside the bitmap (or outside a clip rectangle) are
//! ignored, so callers never have to clip by hand.

use gxoled_lib::Bitmap;

/// A clip rectangle in bitmap coordinates (`x..x+w`, `y..y+h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Clip {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub const ALL: Clip = Clip::new(i32::MIN / 4, i32::MIN / 4, i32::MAX / 2, i32::MAX / 2);
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// Drawing helpers on a monochrome bitmap. `on = false` erases.
pub trait Canvas {
    fn pixel(&mut self, x: i32, y: i32, on: bool);
    fn pixel_clipped(&mut self, x: i32, y: i32, on: bool, clip: Clip);
    fn get(&self, x: i32, y: i32) -> bool;

    fn hline(&mut self, x0: i32, x1: i32, y: i32, on: bool) {
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for x in a..=b {
            self.pixel(x, y, on);
        }
    }
    fn vline(&mut self, x: i32, y0: i32, y1: i32, on: bool) {
        let (a, b) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for y in a..=b {
            self.pixel(x, y, on);
        }
    }
    /// Bresenham line, both ends included.
    fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, on: bool) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.pixel(x0, y0, on);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.hline(x, x + w - 1, y, on);
        self.hline(x, x + w - 1, y + h - 1, on);
        self.vline(x, y, y + h - 1, on);
        self.vline(x + w - 1, y, y + h - 1, on);
    }
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        for py in y..y + h.max(0) {
            for px in x..x + w.max(0) {
                self.pixel(px, py, on);
            }
        }
    }
    /// Rectangle outline whose four corner pixels are left out (a 1 px rounded corner).
    fn rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        if w < 3 || h < 3 {
            self.rect(x, y, w, h, on);
            return;
        }
        self.hline(x + 1, x + w - 2, y, on);
        self.hline(x + 1, x + w - 2, y + h - 1, on);
        self.vline(x, y + 1, y + h - 2, on);
        self.vline(x + w - 1, y + 1, y + h - 2, on);
    }
    fn fill_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        if w < 3 || h < 3 {
            self.fill_rect(x, y, w, h, on);
            return;
        }
        self.hline(x + 1, x + w - 2, y, on);
        for py in y + 1..y + h - 1 {
            self.hline(x, x + w - 1, py, on);
        }
        self.hline(x + 1, x + w - 2, y + h - 1, on);
    }
    /// Midpoint circle outline.
    fn circle(&mut self, cx: i32, cy: i32, r: i32, on: bool) {
        if r <= 0 {
            self.pixel(cx, cy, on);
            return;
        }
        let (mut x, mut y, mut err) = (r, 0, 1 - r);
        while x >= y {
            for (px, py) in [(x, y), (y, x), (-y, x), (-x, y), (-x, -y), (-y, -x), (y, -x), (x, -y)] {
                self.pixel(cx + px, cy + py, on);
            }
            y += 1;
            if err < 0 {
                err += 2 * y + 1;
            } else {
                x -= 1;
                err += 2 * (y - x) + 1;
            }
        }
    }
    fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, on: bool) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    self.pixel(cx + dx, cy + dy, on);
                }
            }
        }
    }
    /// A picture given as rows of `#` (on) and anything else (left alone).
    fn art(&mut self, x: i32, y: i32, rows: &[&str], on: bool) {
        for (ry, row) in rows.iter().enumerate() {
            for (rx, ch) in row.bytes().enumerate() {
                if ch == b'#' {
                    self.pixel(x + rx as i32, y + ry as i32, on);
                }
            }
        }
    }
}

impl Canvas for Bitmap {
    fn pixel(&mut self, x: i32, y: i32, on: bool) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.data.set(y as usize * self.w + x as usize, on);
        }
    }
    fn pixel_clipped(&mut self, x: i32, y: i32, on: bool, clip: Clip) {
        if clip.contains(x, y) {
            self.pixel(x, y, on);
        }
    }
    fn get(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && (x as usize) < self.w
            && (y as usize) < self.h
            && self.data[y as usize * self.w + x as usize]
    }
}

/// Rows of `#`/`.` for tests and debugging.
pub fn ascii(bitmap: &Bitmap) -> String {
    let mut out = String::with_capacity((bitmap.w + 1) * bitmap.h);
    for y in 0..bitmap.h {
        for x in 0..bitmap.w {
            out.push(if bitmap.data[y * bitmap.w + x] { '#' } else { '.' });
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_stay_inside_the_bitmap() {
        let mut b = Bitmap::new(8, 4, false);
        b.line(-10, -10, 20, 20, true);
        b.fill_circle(0, 0, 9, true);
        b.rect(-3, -3, 30, 30, true);
        assert_eq!(b.w * b.h, b.data.len());
    }

    #[test]
    fn rounded_rect_leaves_the_corners_out() {
        let mut b = Bitmap::new(5, 4, false);
        b.rounded_rect(0, 0, 5, 4, true);
        assert_eq!(ascii(&b), ".###.\n#...#\n#...#\n.###.\n");
    }
}
