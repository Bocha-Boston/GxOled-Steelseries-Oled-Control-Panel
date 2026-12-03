package gxeffects

import (
	"image"
	"math"
	"math/rand"
	"sync"

	"github.com/pozitronik/steelclock-go/internal/config"
	"github.com/pozitronik/steelclock-go/internal/widget"
)

// Scenes (v0.9.0): Fireworks, Rain, Aquarium and Lava Lamp; and two demo effects, Plasma and 3D Wireframe.

func init() {
	widget.Register("gx_fireworks", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewFireworks(cfg), nil })
	widget.Register("gx_rain", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewRain(cfg), nil })
	widget.Register("gx_aquarium", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewAquarium(cfg), nil })
	widget.Register("gx_lava", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewLava(cfg), nil })
	widget.Register("gx_plasma", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewPlasma(cfg), nil })
	widget.Register("gx_wireframe", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewWireframe(cfg), nil })
}

// scale of a widget against the 64 px tall screen the speeds are made for.
func scaleOf(h int) float64 { return math.Max(float64(h)/64, 0.25) }

// ───────────────────────── Fireworks ─────────────────────────

type spark struct {
	x, y, vx, vy, life, decay float64
}

type rocket struct {
	x, y, vx, vy float64
	kind         int
}

// Fireworks launches rockets that burst into a peony, a ring, a willow or a double ring; the sparks slow down,
// fall and twinkle out.
type Fireworks struct {
	*widget.BaseWidget
	mu      sync.Mutex
	w, h    int
	s       float64
	rockets []rocket
	sparks  []spark
	frame   int
	next    int
	rng     *rand.Rand
}

func NewFireworks(cfg config.WidgetConfig) *Fireworks {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	return &Fireworks{BaseWidget: base, w: w, h: h, s: scaleOf(h), rng: newRand()}
}

const fireworkGravity = 0.05

func (f *Fireworks) launch() {
	apex := float64(f.h) * (0.45 + f.rng.Float64()*0.35)
	f.rockets = append(f.rockets, rocket{
		x:    float64(f.w) * (0.15 + f.rng.Float64()*0.7),
		y:    float64(f.h),
		vx:   (f.rng.Float64() - 0.5) * 0.4 * f.s,
		vy:   -math.Sqrt(2 * fireworkGravity * f.s * apex),
		kind: f.rng.Intn(4),
	})
}

func (f *Fireworks) burst(r rocket) {
	n := 44
	for i := 0; i < n; i++ {
		ang := 2 * math.Pi * float64(i) / float64(n)
		speed, decay := 0.4+f.rng.Float64(), 0.012+f.rng.Float64()*0.008
		switch r.kind {
		case 1: // ring
			speed = 1.2
		case 2: // willow: slow, long-lived, falls far
			speed, decay = 0.3+f.rng.Float64()*0.7, 0.006
		case 3: // double ring
			if i%2 == 0 {
				speed = 1.3
			} else {
				speed = 0.65
			}
		}
		speed *= f.s
		f.sparks = append(f.sparks, spark{x: r.x, y: r.y, vx: speed * math.Cos(ang), vy: speed * math.Sin(ang), life: 1, decay: decay})
	}
}

func (f *Fireworks) Update() error {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.frame++
	if f.frame >= f.next && len(f.rockets) < 3 {
		f.launch()
		f.next = f.frame + 12 + f.rng.Intn(36)
	}
	g := fireworkGravity * f.s
	rockets := f.rockets[:0]
	for _, r := range f.rockets {
		r.x += r.vx
		r.y += r.vy
		r.vy += g
		// A short trail behind the rocket.
		f.sparks = append(f.sparks, spark{x: r.x, y: r.y + 1, life: 0.3, decay: 0.1})
		if r.vy >= -0.15*f.s {
			f.burst(r)
		} else {
			rockets = append(rockets, r)
		}
	}
	f.rockets = rockets
	sparks := f.sparks[:0]
	for _, s := range f.sparks {
		s.x += s.vx
		s.y += s.vy
		s.vx *= 0.985
		s.vy = s.vy*0.985 + g*0.5
		s.life -= s.decay
		if s.life > 0 && s.y < float64(f.h+2) && len(sparks) < 2000 {
			sparks = append(sparks, s)
		}
	}
	f.sparks = sparks
	return nil
}

func (f *Fireworks) Render() (image.Image, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	img := f.CreateCanvas()
	p := newPen(img)
	for _, r := range f.rockets {
		p.set(int(r.x), int(r.y))
		p.set(int(r.x), int(r.y)-1)
	}
	for i, s := range f.sparks {
		x, y := int(math.Round(s.x)), int(math.Round(s.y))
		switch {
		case s.life > 0.6 && (s.vx != 0 || s.vy != 0):
			// Young sparks are short streaks along their way.
			p.line(int(math.Round(s.x-s.vx*1.5)), int(math.Round(s.y-s.vy*1.5)), x, y)
		case s.life > 0.35 || (f.frame+i)%3 == 0:
			// Old ones are dots, and dying ones twinkle.
			p.set(x, y)
		}
	}
	f.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Rain ─────────────────────────

type drop struct {
	x, y, speed float64
	length      int
}

type splash struct {
	x, y, vx, vy float64
	life         int
}

// Rain: streaks of three depths in a slowly turning wind, splashes where they land, and now and then a lightning
// bolt (only the bolt: no white flash on the whole screen).
type Rain struct {
	*widget.BaseWidget
	mu       sync.Mutex
	w, h     int
	s        float64
	drops    []drop
	splashes []splash
	wind     float64
	t        float64
	bolt     [][2]int
	boltLife int
	nextBolt int
	frame    int
	rng      *rand.Rand
}

func NewRain(cfg config.WidgetConfig) *Rain {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	r := &Rain{BaseWidget: base, w: w, h: h, s: scaleOf(h), rng: newRand()}
	n := max(w*h/90, 4)
	for i := 0; i < n; i++ {
		r.drops = append(r.drops, r.newDrop(float64(r.rng.Intn(max(h, 1)))))
	}
	r.nextBolt = 200 + r.rng.Intn(400)
	return r
}

func (r *Rain) newDrop(y float64) drop {
	depth := r.rng.Intn(3)
	return drop{
		x:      r.rng.Float64() * float64(r.w+20),
		y:      y,
		speed:  (1.6 + float64(depth)*0.9) * r.s,
		length: 2 + depth*2,
	}
}

func (r *Rain) makeBolt() {
	r.bolt = r.bolt[:0]
	x := float64(r.w) * (0.2 + r.rng.Float64()*0.6)
	y := 0.0
	r.bolt = append(r.bolt, [2]int{int(x), 0})
	for y < float64(r.h)*0.85 {
		y += 3 + r.rng.Float64()*5
		x += (r.rng.Float64() - 0.5) * 8
		r.bolt = append(r.bolt, [2]int{int(x), int(y)})
	}
	r.boltLife = 6
}

func (r *Rain) Update() error {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.frame++
	r.t += 0.01
	r.wind = 0.6 * math.Sin(r.t)
	for i := range r.drops {
		d := &r.drops[i]
		d.y += d.speed
		d.x += r.wind * d.speed * 0.5
		if d.y >= float64(r.h-1) {
			if d.length >= 4 && len(r.splashes) < 200 {
				for k := 0; k < 2; k++ {
					r.splashes = append(r.splashes, splash{x: d.x, y: float64(r.h - 2), vx: (r.rng.Float64() - 0.5) * 1.2, vy: -0.6 - r.rng.Float64()*0.6, life: 5})
				}
			}
			*d = r.newDrop(-float64(r.rng.Intn(10)))
			d.x -= r.wind * 20
		}
	}
	kept := r.splashes[:0]
	for _, s := range r.splashes {
		s.x += s.vx
		s.y += s.vy
		s.vy += 0.25
		s.life--
		if s.life > 0 {
			kept = append(kept, s)
		}
	}
	r.splashes = kept
	if r.boltLife > 0 {
		r.boltLife--
	} else if r.frame >= r.nextBolt {
		r.makeBolt()
		r.nextBolt = r.frame + 300 + r.rng.Intn(600)
	}
	return nil
}

func (r *Rain) Render() (image.Image, error) {
	r.mu.Lock()
	defer r.mu.Unlock()
	img := r.CreateCanvas()
	p := newPen(img)
	for _, d := range r.drops {
		x0, y0 := int(d.x), int(d.y)
		x1 := int(d.x - r.wind*float64(d.length)*0.6)
		p.line(x0, y0, x1, y0-d.length)
	}
	for _, s := range r.splashes {
		p.set(int(s.x), int(s.y))
	}
	// The bolt flickers: on, off, on.
	if r.boltLife > 0 && r.boltLife != 3 {
		for i := 1; i < len(r.bolt); i++ {
			p.line(r.bolt[i-1][0], r.bolt[i-1][1], r.bolt[i][0], r.bolt[i][1])
		}
	}
	r.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Aquarium ─────────────────────────

// Fish, facing right (the head is on the right).
var fishShapes = [][]string{
	{
		"....####....",
		"#..######...",
		"##########.#",
		"###########.",
		"##########.#",
		"#..######...",
		"....####....",
	},
	{
		".....#.....",
		"....###....",
		"#..#####...",
		"##.######..",
		"##########.",
		"##.######..",
		"#..#####...",
		"....###....",
		".....#.....",
	},
	{
		"#...######...",
		"##.#########.",
		"#############",
		"##.#########.",
		"#...######...",
	},
}

// The dark eye of each fish (column, row in the right-facing shape).
var fishEyes = [][2]int{{9, 2}, {7, 3}, {10, 2}}

type fish struct {
	x, y, vx, phase float64
	kind            int
}

type bubble struct{ x, y, vy float64 }

// Aquarium: fish swim back and forth and blow a bubble now and then, a bubbler at the bottom, swaying seaweed and
// sand.
type Aquarium struct {
	*widget.BaseWidget
	mu      sync.Mutex
	w, h    int
	fish    []fish
	bubbles []bubble
	weeds   []int
	t       float64
	rng     *rand.Rand
}

func NewAquarium(cfg config.WidgetConfig) *Aquarium {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	a := &Aquarium{BaseWidget: base, w: w, h: h, rng: newRand()}
	n := max(min(w*h/1800, 6), 1)
	for i := 0; i < n; i++ {
		speed := 0.25 + a.rng.Float64()*0.5
		if a.rng.Intn(2) == 0 {
			speed = -speed
		}
		a.fish = append(a.fish, fish{
			x:     a.rng.Float64() * float64(w),
			y:     6 + a.rng.Float64()*math.Max(float64(h-24), 1),
			vx:    speed,
			phase: a.rng.Float64() * 6,
			kind:  i % len(fishShapes),
		})
	}
	for x := 6 + a.rng.Intn(8); x < w-4; x += 14 + a.rng.Intn(18) {
		a.weeds = append(a.weeds, x)
	}
	return a
}

func (a *Aquarium) Update() error {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.t += 0.05
	for i := range a.fish {
		f := &a.fish[i]
		f.x += f.vx
		f.phase += 0.04
		shapeW := float64(len(fishShapes[f.kind][0]))
		// Turn around after swimming out of the side, or now and then on the way.
		if (f.vx > 0 && f.x > float64(a.w)+4) || (f.vx < 0 && f.x < -shapeW-4) || a.rng.Intn(1500) == 0 {
			f.vx = -f.vx
			f.y = clampf(f.y+(a.rng.Float64()-0.5)*20, 4, math.Max(float64(a.h-22), 4))
		}
		if a.rng.Intn(140) == 0 && len(a.bubbles) < 60 {
			mouth := f.x + shapeW
			if f.vx < 0 {
				mouth = f.x
			}
			a.bubbles = append(a.bubbles, bubble{x: mouth, y: f.y + 2, vy: 0.3 + a.rng.Float64()*0.3})
		}
	}
	if a.rng.Intn(7) == 0 && len(a.bubbles) < 60 {
		a.bubbles = append(a.bubbles, bubble{x: float64(a.w) - 12 + a.rng.Float64()*2, y: float64(a.h - 4), vy: 0.5 + a.rng.Float64()*0.4})
	}
	kept := a.bubbles[:0]
	for _, b := range a.bubbles {
		b.y -= b.vy
		b.x += math.Sin(b.y*0.3) * 0.2
		if b.y > 1 {
			kept = append(kept, b)
		}
	}
	a.bubbles = kept
	return nil
}

func (a *Aquarium) Render() (image.Image, error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	img := a.CreateCanvas()
	p := newPen(img)
	// Sand: a dotted bottom.
	for x := 0; x < a.w; x++ {
		p.set(x, a.h-1)
		if (x*7)%5 == 0 {
			p.set(x, a.h-2)
		}
	}
	// Seaweed sways from the ground up.
	for i, wx := range a.weeds {
		tall := 10 + (i*7)%9
		for y := 0; y < tall; y++ {
			sway := math.Sin(a.t+float64(i)+float64(y)*0.35) * float64(y) * 0.12
			p.set(wx+int(math.Round(sway)), a.h-3-y)
		}
	}
	for _, f := range a.fish {
		shape := fishShapes[f.kind]
		y := int(math.Round(f.y + math.Sin(f.phase)*1.5))
		x := int(math.Round(f.x))
		mirrored := f.vx < 0
		p.sprite(x, y, shape, mirrored)
		ex, ey := fishEyes[f.kind][0], fishEyes[f.kind][1]
		if mirrored {
			ex = len(shape[0]) - 1 - ex
		}
		p.unset(x+ex, y+ey)
	}
	for i, b := range a.bubbles {
		bx, by := int(math.Round(b.x)), int(math.Round(b.y))
		if i%3 == 0 {
			// A bigger bubble is a ring of four pixels.
			p.set(bx, by-1)
			p.set(bx-1, by)
			p.set(bx+1, by)
			p.set(bx, by+1)
		} else {
			p.set(bx, by)
		}
	}
	// The bubbler.
	p.fill(a.w-13, a.h-4, 4, 2)
	a.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Lava Lamp ─────────────────────────

type blob struct{ x, y, r, vy, phase float64 }

// Lava is a lava lamp: blobs warm up at the bottom, rise, cool at the top and sink, merging where they meet.
// Their edges are solid lines, their insides a light dither (a big white area wears an OLED).
type Lava struct {
	*widget.BaseWidget
	mu    sync.Mutex
	w, h  int
	blobs []blob
	t     float64
	field []float64
	rng   *rand.Rand
}

func NewLava(cfg config.WidgetConfig) *Lava {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	l := &Lava{BaseWidget: base, w: w, h: h, rng: newRand(), field: make([]float64, w*h)}
	s := scaleOf(h)
	for i := 0; i < 6; i++ {
		l.blobs = append(l.blobs, blob{
			x:     float64(w) * (0.1 + 0.8*l.rng.Float64()),
			y:     l.rng.Float64() * float64(h),
			r:     (5 + l.rng.Float64()*6) * s,
			vy:    (l.rng.Float64() - 0.5) * 0.6 * s,
			phase: l.rng.Float64() * 6,
		})
	}
	return l
}

func (l *Lava) Update() error {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.t += 0.02
	s := scaleOf(l.h)
	for i := range l.blobs {
		b := &l.blobs[i]
		// Warm below the middle (rises), cool above it (sinks); stronger near the bottom and the top.
		warmth := (b.y - float64(l.h)/2) / float64(l.h)
		b.vy -= warmth * 0.004 * s
		if b.y > float64(l.h)*0.8 {
			b.vy -= 0.01 * s
		} else if b.y < float64(l.h)*0.2 {
			b.vy += 0.01 * s
		}
		b.vy = clampf(b.vy, -0.5*s, 0.5*s)
		b.y += b.vy
		b.x += math.Sin(l.t+b.phase) * 0.15 * s
		b.x = clampf(b.x, 0, float64(l.w))
	}
	return nil
}

func (l *Lava) Render() (image.Image, error) {
	l.mu.Lock()
	defer l.mu.Unlock()
	img := l.CreateCanvas()
	p := newPen(img)
	inside := func(i int) bool { return l.field[i] >= 1 }
	for y := 0; y < l.h; y++ {
		for x := 0; x < l.w; x++ {
			v := 0.0
			for _, b := range l.blobs {
				dx, dy := float64(x)-b.x, float64(y)-b.y
				v += b.r * b.r / (dx*dx + dy*dy + 1)
			}
			// The warm pool at the bottom of the lamp.
			v += 6 / (math.Max(float64(l.h-1-y), 0) + 1.5)
			l.field[y*l.w+x] = v
		}
	}
	for y := 0; y < l.h; y++ {
		for x := 0; x < l.w; x++ {
			i := y*l.w + x
			if !inside(i) {
				continue
			}
			edge := x == 0 || y == 0 || x == l.w-1 || y == l.h-1 ||
				!inside(i-1) || !inside(i+1) || !inside(i-l.w) || !inside(i+l.w)
			if edge {
				p.set(x, y)
			} else {
				p.shade(x, y, 0.25)
			}
		}
	}
	l.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Plasma ─────────────────────────

// Plasma is the demo-scene plasma drawn as moving contour lines: four sine fields added up, and a line wherever the
// sum crosses one of its levels. Lines stay crisp on a black-and-white screen where dithered shades would shimmer.
type Plasma struct {
	*widget.BaseWidget
	mu    sync.Mutex
	w, h  int
	t     float64
	level []int8
}

func NewPlasma(cfg config.WidgetConfig) *Plasma {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	return &Plasma{BaseWidget: base, w: w, h: h, level: make([]int8, w*h)}
}

func (p *Plasma) Update() error {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.t += 0.05
	return nil
}

func (p *Plasma) Render() (image.Image, error) {
	p.mu.Lock()
	defer p.mu.Unlock()
	img := p.CreateCanvas()
	pn := newPen(img)
	k := 64 / float64(max(p.h, 1))
	cx := float64(p.w)/2 + math.Sin(p.t*0.7)*float64(p.w)/3
	cy := float64(p.h)/2 + math.Cos(p.t*0.9)*float64(p.h)/3
	for y := 0; y < p.h; y++ {
		fy := float64(y) * k
		for x := 0; x < p.w; x++ {
			fx := float64(x) * k
			dx, dy := (float64(x)-cx)*k, (float64(y)-cy)*k
			v := math.Sin(fx*0.09+p.t) +
				math.Sin(fy*0.13-p.t*1.3) +
				math.Sin((fx+fy)*0.06+p.t*0.6) +
				math.Sin(math.Sqrt(dx*dx+dy*dy)*0.14-p.t*1.1)
			p.level[y*p.w+x] = int8(math.Floor((v + 4) * 1.6))
		}
	}
	for y := 0; y < p.h; y++ {
		for x := 0; x < p.w; x++ {
			l := p.level[y*p.w+x]
			if (x+1 < p.w && p.level[y*p.w+x+1] != l) || (y+1 < p.h && p.level[(y+1)*p.w+x] != l) {
				pn.set(x, y)
			}
		}
	}
	p.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── 3D Wireframe ─────────────────────────

type vec3 struct{ x, y, z float64 }

type shape3 struct {
	verts []vec3
	edges [][2]int
}

func wireShapes() []shape3 {
	cube := shape3{}
	for i := 0; i < 8; i++ {
		cube.verts = append(cube.verts, vec3{float64(i&1)*2 - 1, float64(i>>1&1)*2 - 1, float64(i>>2&1)*2 - 1})
	}
	for i := 0; i < 8; i++ {
		for b := 0; b < 3; b++ {
			if j := i ^ (1 << b); j > i {
				cube.edges = append(cube.edges, [2]int{i, j})
			}
		}
	}
	octa := shape3{verts: []vec3{{1.3, 0, 0}, {-1.3, 0, 0}, {0, 1.3, 0}, {0, -1.3, 0}, {0, 0, 1.3}, {0, 0, -1.3}}}
	for i := 0; i < 6; i++ {
		for j := i + 1; j < 6; j++ {
			if i/2 != j/2 {
				octa.edges = append(octa.edges, [2]int{i, j})
			}
		}
	}
	// Icosahedron: the corners of three golden rectangles; an edge joins corners at the shortest distance.
	phi := (1 + math.Sqrt(5)) / 2
	ico := shape3{}
	for _, a := range []float64{-1, 1} {
		for _, b := range []float64{-phi, phi} {
			ico.verts = append(ico.verts, vec3{0, a, b}, vec3{a, b, 0}, vec3{b, 0, a})
		}
	}
	for i := range ico.verts {
		ico.verts[i] = vec3{ico.verts[i].x * 0.75, ico.verts[i].y * 0.75, ico.verts[i].z * 0.75}
	}
	for i := 0; i < len(ico.verts); i++ {
		for j := i + 1; j < len(ico.verts); j++ {
			a, b := ico.verts[i], ico.verts[j]
			d := math.Sqrt((a.x-b.x)*(a.x-b.x) + (a.y-b.y)*(a.y-b.y) + (a.z-b.z)*(a.z-b.z))
			if math.Abs(d-1.5) < 0.01 {
				ico.edges = append(ico.edges, [2]int{i, j})
			}
		}
	}
	// Tesseract: a 4D cube turned in 4D and seen in 3D (built on the fly in project, 16 corners).
	tess := shape3{}
	for i := 0; i < 16; i++ {
		tess.verts = append(tess.verts, vec3{})
		for b := 0; b < 4; b++ {
			if j := i ^ (1 << b); j > i {
				tess.edges = append(tess.edges, [2]int{i, j})
			}
		}
	}
	return []shape3{cube, octa, ico, tess}
}

// Wireframe turns a cube, an octahedron, an icosahedron and a tesseract in perspective, one after the other.
type Wireframe struct {
	*widget.BaseWidget
	mu     sync.Mutex
	w, h   int
	shapes []shape3
	t      float64
}

func NewWireframe(cfg config.WidgetConfig) *Wireframe {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	return &Wireframe{BaseWidget: base, w: w, h: h, shapes: wireShapes()}
}

const wireShapeSteps = 300

func (wf *Wireframe) Update() error {
	wf.mu.Lock()
	defer wf.mu.Unlock()
	wf.t++
	return nil
}

func (wf *Wireframe) Render() (image.Image, error) {
	wf.mu.Lock()
	defer wf.mu.Unlock()
	img := wf.CreateCanvas()
	p := newPen(img)
	step := int(wf.t)
	idx := (step / wireShapeSteps) % len(wf.shapes)
	phase := float64(step%wireShapeSteps) / wireShapeSteps
	// Grow in, shrink out.
	zoom := math.Min(1, math.Min(phase*8, (1-phase)*8))
	sh := wf.shapes[idx]
	a, b, c := wf.t*0.021, wf.t*0.033, wf.t*0.013
	verts := sh.verts
	if idx == 3 {
		verts = make([]vec3, 16)
		w4 := wf.t * 0.025
		for i := 0; i < 16; i++ {
			x, y, z, w := float64(i&1)*2-1, float64(i>>1&1)*2-1, float64(i>>2&1)*2-1, float64(i>>3&1)*2-1
			// Turn in the x-w plane, then project 4D to 3D.
			x, w = x*math.Cos(w4)-w*math.Sin(w4), x*math.Sin(w4)+w*math.Cos(w4)
			k := 1 / (2.6 - w)
			verts[i] = vec3{x * k * 1.6, y * k * 1.6, z * k * 1.6}
		}
	}
	// Every shape is scaled to the same sphere, so even the nearest corner (drawn up to 4/3 larger) stays on the
	// screen.
	radius := 0.01
	for _, v := range verts {
		radius = math.Max(radius, math.Sqrt(v.x*v.x+v.y*v.y+v.z*v.z))
	}
	size := (float64(min(wf.w, wf.h))/2 - 1) * 0.75 / radius * zoom
	pts := make([][2]int, len(verts))
	for i, v := range verts {
		// Turn about x, y and z.
		y, z := v.y*math.Cos(a)-v.z*math.Sin(a), v.y*math.Sin(a)+v.z*math.Cos(a)
		x, z := v.x*math.Cos(b)+z*math.Sin(b), -v.x*math.Sin(b)+z*math.Cos(b)
		x, y = x*math.Cos(c)-y*math.Sin(c), x*math.Sin(c)+y*math.Cos(c)
		persp := 4 / (4 + z/radius)
		pts[i] = [2]int{int(math.Round(float64(wf.w)/2 + x*size*persp)), int(math.Round(float64(wf.h)/2 + y*size*persp))}
	}
	if zoom > 0.05 {
		for _, e := range sh.edges {
			p.line(pts[e[0]][0], pts[e[0]][1], pts[e[1]][0], pts[e[1]][1])
		}
	}
	wf.ApplyBorder(img)
	return img, nil
}
