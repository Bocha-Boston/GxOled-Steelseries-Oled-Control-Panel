package gxeffects

import "image"

// pen draws white pixels on a widget's canvas; everything outside the canvas is ignored.
type pen struct {
	img  *image.Gray
	w, h int
}

func newPen(img *image.Gray) pen {
	b := img.Bounds()
	return pen{img: img, w: b.Dx(), h: b.Dy()}
}

func (p pen) set(x, y int) {
	if x >= 0 && y >= 0 && x < p.w && y < p.h {
		p.img.Pix[y*p.img.Stride+x] = 255
	}
}

func (p pen) unset(x, y int) {
	if x >= 0 && y >= 0 && x < p.w && y < p.h {
		p.img.Pix[y*p.img.Stride+x] = 0
	}
}

func (p pen) line(x0, y0, x1, y1 int) {
	dx, dy := abs(x1-x0), -abs(y1-y0)
	sx, sy := sign(x1-x0), sign(y1-y0)
	e := dx + dy
	for n := 0; n < 4096; n++ {
		p.set(x0, y0)
		if x0 == x1 && y0 == y1 {
			return
		}
		e2 := 2 * e
		if e2 >= dy {
			e += dy
			x0 += sx
		}
		if e2 <= dx {
			e += dx
			y0 += sy
		}
	}
}

func (p pen) fill(x, y, w, h int) {
	for yy := y; yy < y+h; yy++ {
		for xx := x; xx < x+w; xx++ {
			p.set(xx, yy)
		}
	}
}

func (p pen) rect(x, y, w, h int) {
	if w <= 0 || h <= 0 {
		return
	}
	p.line(x, y, x+w-1, y)
	p.line(x, y+h-1, x+w-1, y+h-1)
	p.line(x, y, x, y+h-1)
	p.line(x+w-1, y, x+w-1, y+h-1)
}

// sprite draws rows of '#' at (x, y); mirrored draws it facing the other way.
func (p pen) sprite(x, y int, rows []string, mirrored bool) {
	for r, row := range rows {
		n := len(row)
		for c := 0; c < n; c++ {
			if row[c] != '#' {
				continue
			}
			if mirrored {
				p.set(x+n-1-c, y+r)
			} else {
				p.set(x+c, y+r)
			}
		}
	}
}

// bayer4 is the 4 × 4 ordered-dither matrix: a shade drawn with it stays still from frame to frame (the renderer's
// error diffusion would make a moving grey surface shimmer).
var bayer4 = [4][4]float64{
	{0, 8, 2, 10},
	{12, 4, 14, 6},
	{3, 11, 1, 9},
	{15, 7, 13, 5},
}

// shade lights (x, y) for a grey level 0..1.
func (p pen) shade(x, y int, level float64) {
	if level > (bayer4[y&3][x&3]+0.5)/16 {
		p.set(x, y)
	}
}

func abs(v int) int {
	if v < 0 {
		return -v
	}
	return v
}

func sign(v int) int {
	switch {
	case v > 0:
		return 1
	case v < 0:
		return -1
	}
	return 0
}
