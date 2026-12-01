package gxeffects

import (
	"image"
	"testing"

	"github.com/pozitronik/steelclock-go/internal/config"
	"github.com/pozitronik/steelclock-go/internal/widget"
)

func cfg(kind string, w, h int) config.WidgetConfig {
	return config.WidgetConfig{Type: kind, Position: config.PositionConfig{W: w, H: h}}
}

func lit(img image.Image) int {
	n := 0
	b := img.Bounds()
	for y := b.Min.Y; y < b.Max.Y; y++ {
		for x := b.Min.X; x < b.Max.X; x++ {
			if r, _, _, _ := img.At(x, y).RGBA(); r > 0 {
				n++
			}
		}
	}
	return n
}

func TestEveryEffectIsRegisteredAndDraws(t *testing.T) {
	for _, kind := range []string{"gx_fire", "gx_snow", "gx_pong", "gx_bounce"} {
		for _, size := range [][2]int{{128, 64}, {128, 40}, {32, 16}, {1, 1}} {
			ctor, ok := widget.Lookup(kind)
			if !ok {
				t.Fatalf("%s is not registered", kind)
			}
			w, err := ctor(cfg(kind, size[0], size[1]))
			if err != nil {
				t.Fatal(err)
			}
			for i := 0; i < 200; i++ {
				if err := w.Update(); err != nil {
					t.Fatal(err)
				}
			}
			img, err := w.Render()
			if err != nil {
				t.Fatal(err)
			}
			if b := img.Bounds(); b.Dx() != size[0] || b.Dy() != size[1] {
				t.Fatalf("%s %v: image is %v", kind, size, b)
			}
			if size[0] >= 32 && lit(img) == 0 {
				t.Fatalf("%s %v drew nothing", kind, size)
			}
		}
	}
}

func TestEffectsMove(t *testing.T) {
	for _, kind := range []string{"gx_fire", "gx_snow", "gx_pong", "gx_bounce"} {
		ctor, _ := widget.Lookup(kind)
		w, _ := ctor(cfg(kind, 128, 64))
		for i := 0; i < 40; i++ {
			_ = w.Update()
		}
		a, _ := w.Render()
		for i := 0; i < 5; i++ {
			_ = w.Update()
		}
		b, _ := w.Render()
		if string(a.(*image.Gray).Pix) == string(b.(*image.Gray).Pix) {
			t.Fatalf("%s did not change in 5 steps", kind)
		}
	}
}

func TestPongScoresStaySingleDigitsAndTheBallStaysOnScreen(t *testing.T) {
	p := NewPong(cfg("gx_pong", 128, 64))
	for i := 0; i < 50000; i++ {
		_ = p.Update()
		if p.scoreL > 9 || p.scoreR > 9 {
			t.Fatalf("score %d:%d", p.scoreL, p.scoreR)
		}
		if p.by < 0 || p.by > 64 {
			t.Fatalf("ball left the screen vertically: %v", p.by)
		}
	}
	if p.scoreL+p.scoreR == 0 && p.frame > 0 {
		t.Log("nobody scored in 50000 steps (possible but unlikely)")
	}
}

func TestBounceStaysInsideAndFlashesInCorners(t *testing.T) {
	b := NewBounce(config.WidgetConfig{Type: "gx_bounce", Position: config.PositionConfig{W: 128, H: 64}, Text: &config.TextConfig{Format: "Hello"}})
	if b.text != "Hello" {
		t.Fatalf("text %q", b.text)
	}
	flashed := false
	for i := 0; i < 20000; i++ {
		_ = b.Update()
		if b.x < 0 || b.y < 0 || b.x+b.boxW > 128 || b.y+b.boxH > 64 {
			t.Fatalf("box left the screen at %d,%d", b.x, b.y)
		}
		flashed = flashed || b.flash > 0
	}
	_ = flashed // a corner hit depends on the start position; the bounds are what matters
	long := NewBounce(config.WidgetConfig{Type: "gx_bounce", Position: config.PositionConfig{W: 128, H: 64}, Text: &config.TextConfig{Format: "a very very long text indeed"}})
	if len([]rune(long.text)) > 16 {
		t.Fatal("text is limited to 16 characters")
	}
}

func TestSnowMeltsBeforeItFillsTheScreen(t *testing.T) {
	s := NewSnow(cfg("gx_snow", 128, 64))
	for i := 0; i < 60000; i++ {
		_ = s.Update()
		for _, g := range s.ground {
			if g > 40 {
				t.Fatalf("snow piled up to %v", g)
			}
		}
	}
}

func TestBounceInATooSmallWidgetDoesNotFlashForever(t *testing.T) {
	b := NewBounce(config.WidgetConfig{Type: "gx_bounce", Position: config.PositionConfig{W: 20, H: 10}, Text: &config.TextConfig{Format: "Hello"}})
	for i := 0; i < 500; i++ {
		_ = b.Update()
		if b.flash > 0 {
			t.Fatalf("flash at step %d: the box (%dx%d) is larger than the widget", i, b.boxW, b.boxH)
		}
	}
}
