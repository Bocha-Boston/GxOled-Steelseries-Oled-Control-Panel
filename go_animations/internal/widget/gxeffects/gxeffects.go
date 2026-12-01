// Package gxeffects holds GxOled's own animation widgets (v0.8.0), written for the 128 × 64 base-station
// screen in the manner of the SteelClock effects: Fire ("gx_fire"), Snowfall ("gx_snow"), Pong ("gx_pong") and
// Bounce ("gx_bounce"). They draw procedurally, read nothing from the system and keep no files.
//
// Every effect advances one step per Update (the profile's refresh_rate_ms sets the speed, as for the SteelClock
// effects) and draws grey levels; the renderer dithers them to black and white.
package gxeffects

import (
	"image"
	"image/color"
	"math"
	"math/rand"
	"sync"
	"time"

	"github.com/pozitronik/steelclock-go/internal/bitmap/glyphs"
	"github.com/pozitronik/steelclock-go/internal/config"
	"github.com/pozitronik/steelclock-go/internal/widget"
)

func init() {
	widget.Register("gx_fire", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewFire(cfg), nil })
	widget.Register("gx_snow", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewSnow(cfg), nil })
	widget.Register("gx_pong", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewPong(cfg), nil })
	widget.Register("gx_bounce", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewBounce(cfg), nil })
}

func newRand() *rand.Rand {
	return rand.New(rand.NewSource(time.Now().UnixNano()))
}

func size(base *widget.BaseWidget) (int, int) {
	p := base.GetPosition()
	return max(p.W, 1), max(p.H, 1)
}

// ───────────────────────── Fire ─────────────────────────

// fireLevels is the number of heat steps (the classic PSX DOOM fire uses 37).
const fireLevels = 36

// Fire is the classic DOOM fire: the bottom row burns at full heat; every step each cell takes the heat of the
// cell below it, a little cooler and blown a little sideways.
type Fire struct {
	*widget.BaseWidget
	mu   sync.Mutex
	w, h int
	heat []uint8
	rng  *rand.Rand
}

func NewFire(cfg config.WidgetConfig) *Fire {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	f := &Fire{BaseWidget: base, w: w, h: h, heat: make([]uint8, w*h), rng: newRand()}
	for x := 0; x < w; x++ {
		f.heat[(h-1)*w+x] = fireLevels
	}
	return f
}

func (f *Fire) Update() error {
	f.mu.Lock()
	defer f.mu.Unlock()
	for x := 0; x < f.w; x++ {
		for y := 1; y < f.h; y++ {
			src := f.heat[y*f.w+x]
			r := f.rng.Intn(4)
			dx := x - r + 1
			if dx < 0 {
				dx = 0
			} else if dx >= f.w {
				dx = f.w - 1
			}
			cool := uint8(r & 1)
			// Taller screens need the flames to cool a bit faster to stay inside the picture.
			if f.h > 48 && f.rng.Intn(5) == 0 {
				cool++
			}
			if src > cool {
				f.heat[(y-1)*f.w+dx] = src - cool
			} else {
				f.heat[(y-1)*f.w+dx] = 0
			}
		}
	}
	return nil
}

func (f *Fire) Render() (image.Image, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	img := f.CreateCanvas()
	for y := 0; y < f.h; y++ {
		for x := 0; x < f.w; x++ {
			v := f.heat[y*f.w+x]
			if v > 0 {
				img.SetGray(x, y, color.Gray{Y: uint8(int(v) * 255 / fireLevels)})
			}
		}
	}
	f.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Snowfall ─────────────────────────

type flake struct {
	x, y, speed, phase float64
	big                bool
}

// Snow lets flakes of three depths fall with a slow wind; they settle on the ground, which melts away again
// when it has grown high.
type Snow struct {
	*widget.BaseWidget
	mu      sync.Mutex
	w, h    int
	flakes  []flake
	ground  []float64
	melting bool
	t       float64
	rng     *rand.Rand
}

func NewSnow(cfg config.WidgetConfig) *Snow {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	s := &Snow{BaseWidget: base, w: w, h: h, ground: make([]float64, w), rng: newRand()}
	n := max(w*h/90, 8)
	for i := 0; i < n; i++ {
		s.flakes = append(s.flakes, s.newFlake(float64(s.rng.Intn(h))))
	}
	return s
}

func (s *Snow) newFlake(y float64) flake {
	depth := s.rng.Intn(3)
	return flake{
		x:     s.rng.Float64() * float64(s.w),
		y:     y,
		speed: 0.25 + 0.25*float64(depth) + s.rng.Float64()*0.1,
		phase: s.rng.Float64() * 6.28,
		big:   depth == 2,
	}
}

func (s *Snow) Update() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.t += 0.02
	wind := 0.35 * math.Sin(s.t)
	for i := range s.flakes {
		f := &s.flakes[i]
		f.y += f.speed
		f.x += wind*f.speed + 0.2*math.Sin(s.t*3+f.phase)
		if f.x < 0 {
			f.x += float64(s.w)
		} else if f.x >= float64(s.w) {
			f.x -= float64(s.w)
		}
		// f.x just below 0 can wrap to exactly w after rounding: keep the column on the screen.
		col := min(max(int(f.x), 0), s.w-1)
		if f.y >= float64(s.h)-s.ground[col] {
			if !s.melting {
				amount := 0.3
				if f.big {
					amount = 0.6
				}
				s.settle(col, amount)
			}
			*f = s.newFlake(-float64(s.rng.Intn(8)))
		}
	}
	// A deep layer melts away, then snow starts to pile up again.
	total := 0.0
	for _, g := range s.ground {
		total += g
	}
	avg := total / float64(s.w)
	if avg > float64(s.h)/4 {
		s.melting = true
	}
	if s.melting {
		for i := range s.ground {
			s.ground[i] = maxf(s.ground[i]-0.05, 0)
		}
		if avg < 0.5 {
			s.melting = false
		}
	}
	return nil
}

// settle adds snow at col and lets it slide down to lower neighbours so the ground stays smooth.
func (s *Snow) settle(col int, amount float64) {
	s.ground[col] += amount
	for pass := 0; pass < 2; pass++ {
		for x := 0; x < s.w; x++ {
			for _, n := range []int{x - 1, x + 1} {
				if n >= 0 && n < s.w && s.ground[x]-s.ground[n] > 1.5 {
					s.ground[x] -= 0.5
					s.ground[n] += 0.5
				}
			}
		}
	}
}

func (s *Snow) Render() (image.Image, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	img := s.CreateCanvas()
	white := color.Gray{Y: 255}
	for x, g := range s.ground {
		top := s.h - int(g+0.5)
		for y := max(top, 0); y < s.h; y++ {
			img.SetGray(x, y, white)
		}
	}
	for _, f := range s.flakes {
		x, y := int(f.x), int(f.y)
		if f.big {
			img.SetGray(x, y, white)
			img.SetGray(x-1, y, white)
			img.SetGray(x+1, y, white)
			img.SetGray(x, y-1, white)
			img.SetGray(x, y+1, white)
		} else {
			img.SetGray(x, y, color.Gray{Y: uint8(150 + 50*f.speed)})
		}
	}
	s.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Pong ─────────────────────────

// Pong is a game between two computer players with a little reaction time, so both miss now and then.
type Pong struct {
	*widget.BaseWidget
	mu                 sync.Mutex
	w, h               int
	bx, by, vx, vy     float64
	left, right        float64
	scoreL, scoreR     int
	serveIn            int
	paddleH            int
	errorL, errorR     float64
	rng                *rand.Rand
	frame              int
	leftAim, rightAim  float64
	aimEvery           int
	paddleSpeed, speed float64
}

func NewPong(cfg config.WidgetConfig) *Pong {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	p := &Pong{BaseWidget: base, w: w, h: h, rng: newRand(), paddleH: max(h/5, 6), aimEvery: 6, paddleSpeed: 1.3, speed: 1.6}
	p.left = float64(h) / 2
	p.right = float64(h) / 2
	p.leftAim, p.rightAim = p.left, p.right
	p.serve(1)
	return p
}

func (p *Pong) serve(dir float64) {
	p.bx, p.by = float64(p.w)/2, float64(p.h)/2
	p.vx = dir * p.speed
	p.vy = (p.rng.Float64()*2 - 1) * p.speed * 0.7
	p.serveIn = 30
}

func (p *Pong) Update() error {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.frame++
	if p.frame%p.aimEvery == 0 {
		// Each player aims at the ball with a small error; the error decides who misses.
		p.leftAim = p.by + (p.rng.Float64()*2-1)*float64(p.paddleH)*0.8
		p.rightAim = p.by + (p.rng.Float64()*2-1)*float64(p.paddleH)*0.8
	}
	move := func(pos, aim float64) float64 {
		d := aim - pos
		if d > p.paddleSpeed {
			d = p.paddleSpeed
		} else if d < -p.paddleSpeed {
			d = -p.paddleSpeed
		}
		half := float64(p.paddleH) / 2
		return clampf(pos+d, half, float64(p.h)-half)
	}
	if p.vx < 0 {
		p.left = move(p.left, p.leftAim)
	} else {
		p.right = move(p.right, p.rightAim)
	}
	if p.serveIn > 0 {
		p.serveIn--
		return nil
	}
	p.bx += p.vx
	p.by += p.vy
	if p.by < 1 || p.by > float64(p.h)-2 {
		p.vy = -p.vy
		p.by = clampf(p.by, 1, float64(p.h)-2)
	}
	half := float64(p.paddleH) / 2
	hit := func(paddle float64) bool { return p.by >= paddle-half-1 && p.by <= paddle+half+1 }
	switch {
	case p.vx < 0 && p.bx <= 4:
		if hit(p.left) {
			p.vx = -p.vx
			p.vy += (p.by - p.left) / half * 0.6
			p.bx = 4
		} else if p.bx < 0 {
			p.scoreR++
			p.serve(-1)
		}
	case p.vx > 0 && p.bx >= float64(p.w)-5:
		if hit(p.right) {
			p.vx = -p.vx
			p.vy += (p.by - p.right) / half * 0.6
			p.bx = float64(p.w) - 5
		} else if p.bx > float64(p.w) {
			p.scoreL++
			p.serve(1)
		}
	}
	p.vy = clampf(p.vy, -p.speed, p.speed)
	if p.scoreL > 9 || p.scoreR > 9 {
		p.scoreL, p.scoreR = 0, 0
	}
	return nil
}

func (p *Pong) Render() (image.Image, error) {
	p.mu.Lock()
	defer p.mu.Unlock()
	img := p.CreateCanvas()
	white := color.Gray{Y: 255}
	for y := 0; y < p.h; y += 4 {
		img.SetGray(p.w/2, y, white)
		img.SetGray(p.w/2, y+1, white)
	}
	digits := glyphs.Font3x5
	glyphs.DrawText(img, string(rune('0'+p.scoreL)), p.w/2-8, 2, digits, white)
	glyphs.DrawText(img, string(rune('0'+p.scoreR)), p.w/2+6, 2, digits, white)
	half := p.paddleH / 2
	fill(img, 1, int(p.left)-half, 2, p.paddleH, white)
	fill(img, p.w-3, int(p.right)-half, 2, p.paddleH, white)
	fill(img, int(p.bx), int(p.by), 2, 2, white)
	p.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Bounce ─────────────────────────

// Bounce moves a framed word around the screen like the old DVD logo and lights up briefly when it lands
// exactly in a corner. A moving picture is kind to an OLED. The word is the widget's "text.format" (default
// "GxOled").
type Bounce struct {
	*widget.BaseWidget
	mu        sync.Mutex
	w, h      int
	text      string
	x, y      int
	dx, dy    int
	flash     int
	boxW      int
	boxH      int
	stepEvery int
	frame     int
}

func NewBounce(cfg config.WidgetConfig) *Bounce {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	text := "GxOled"
	if cfg.Text != nil && cfg.Text.Format != "" {
		text = cfg.Text.Format
	}
	if len([]rune(text)) > 16 {
		text = string([]rune(text)[:16])
	}
	b := &Bounce{BaseWidget: base, w: w, h: h, text: text, dx: 1, dy: 1, stepEvery: 1}
	b.boxW = textWidth(text, glyphs.Font5x7) + 8
	b.boxH = 7 + 6
	rng := newRand()
	b.x = rng.Intn(max(w-b.boxW, 1))
	b.y = rng.Intn(max(h-b.boxH, 1))
	return b
}

func (b *Bounce) Update() error {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.frame++
	if b.flash > 0 {
		b.flash--
	}
	if b.frame%b.stepEvery != 0 {
		return nil
	}
	b.x += b.dx
	b.y += b.dy
	hitX := b.x <= 0 || b.x+b.boxW >= b.w
	hitY := b.y <= 0 || b.y+b.boxH >= b.h
	if hitX {
		b.dx = -b.dx
		b.x = clampi(b.x, 0, max(b.w-b.boxW, 0))
	}
	if hitY {
		b.dy = -b.dy
		b.y = clampi(b.y, 0, max(b.h-b.boxH, 0))
	}
	// A corner hit flashes; a box that does not fit the widget touches both sides all the time and does not.
	if hitX && hitY && b.boxW < b.w && b.boxH < b.h {
		b.flash = 20
	}
	return nil
}

func (b *Bounce) Render() (image.Image, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	img := b.CreateCanvas()
	white := color.Gray{Y: 255}
	black := color.Gray{Y: 0}
	if b.flash > 0 && b.flash%4 < 2 {
		fill(img, b.x, b.y, b.boxW, b.boxH, white)
		glyphs.DrawText(img, b.text, b.x+4, b.y+3, glyphs.Font5x7, black)
	} else {
		frame(img, b.x, b.y, b.boxW, b.boxH, white)
		glyphs.DrawText(img, b.text, b.x+4, b.y+3, glyphs.Font5x7, white)
	}
	b.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── helpers ─────────────────────────

func textWidth(text string, set *glyphs.GlyphSet) int {
	w := 0
	for i, r := range text {
		g := set.Glyphs[r]
		if g == nil {
			g = set.Glyphs['?']
		}
		if g != nil {
			w += g.Width
		}
		if i > 0 {
			w++
		}
	}
	return w
}

func fill(img *image.Gray, x, y, w, h int, c color.Gray) {
	for yy := y; yy < y+h; yy++ {
		for xx := x; xx < x+w; xx++ {
			img.SetGray(xx, yy, c)
		}
	}
}

// frame draws a rectangle outline with its four corner pixels left out.
func frame(img *image.Gray, x, y, w, h int, c color.Gray) {
	for xx := x + 1; xx < x+w-1; xx++ {
		img.SetGray(xx, y, c)
		img.SetGray(xx, y+h-1, c)
	}
	for yy := y + 1; yy < y+h-1; yy++ {
		img.SetGray(x, yy, c)
		img.SetGray(x+w-1, yy, c)
	}
}

func clampf(v, lo, hi float64) float64 {
	if v < lo {
		return lo
	}
	if v > hi {
		return hi
	}
	return v
}

func clampi(v, lo, hi int) int {
	if v < lo {
		return lo
	}
	if v > hi {
		return hi
	}
	return v
}

func maxf(a, b float64) float64 {
	if a > b {
		return a
	}
	return b
}
