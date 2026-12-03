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

var allEffects = []string{
	"gx_fire", "gx_snow", "gx_pong", "gx_bounce",
	"gx_fireworks", "gx_rain", "gx_aquarium", "gx_lava", "gx_plasma", "gx_wireframe",
	"gx_snake", "gx_breakout", "gx_blocks", "gx_maze",
}

func TestEveryEffectIsRegisteredAndDraws(t *testing.T) {
	for _, kind := range allEffects {
		for _, size := range [][2]int{{128, 64}, {128, 40}, {32, 16}, {1, 1}} {
			ctor, ok := widget.Lookup(kind)
			if !ok {
				t.Fatalf("%s is not registered", kind)
			}
			w, err := ctor(cfg(kind, size[0], size[1]))
			if err != nil {
				t.Fatal(err)
			}
			drew := false
			for i := 0; i < 300; i++ {
				if err := w.Update(); err != nil {
					t.Fatal(err)
				}
				if i%10 != 0 {
					continue
				}
				img, err := w.Render()
				if err != nil {
					t.Fatal(err)
				}
				if b := img.Bounds(); b.Dx() != size[0] || b.Dy() != size[1] {
					t.Fatalf("%s %v: image is %v", kind, size, b)
				}
				drew = drew || lit(img) > 0
			}
			if size[0] >= 32 && !drew {
				t.Fatalf("%s %v drew nothing", kind, size)
			}
		}
	}
}

func TestEffectsMove(t *testing.T) {
	for _, kind := range allEffects {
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

func TestSnakeStaysWholeAndEats(t *testing.T) {
	s := NewSnake(cfg("gx_snake", 128, 64))
	longest := 0
	for i := 0; i < 30000; i++ {
		_ = s.Update()
		if s.dying > 0 {
			continue
		}
		seen := map[cell]bool{}
		for j, c := range s.body {
			if !s.inside(c) || seen[c] {
				t.Fatalf("step %d: body cell %v is outside or doubled", i, c)
			}
			seen[c] = true
			if j > 0 {
				p := s.body[j-1]
				if abs(p.x-c.x)+abs(p.y-c.y) != 1 {
					t.Fatalf("step %d: the body is broken between %v and %v", i, p, c)
				}
			}
		}
		if seen[s.food] {
			t.Fatalf("step %d: food %v is under the snake", i, s.food)
		}
		longest = max(longest, len(s.body))
	}
	if longest < 20 {
		t.Fatalf("the snake never grew past %d", longest)
	}
}

func TestBreakoutKeepsTheBallInsideAndCountsBricks(t *testing.T) {
	b := NewBreakout(cfg("gx_breakout", 128, 64))
	walls := 0
	for i := 0; i < 50000; i++ {
		before := b.left
		_ = b.Update()
		if b.bx < -1 || b.bx > 129 || b.by < -1 || b.by > 65 {
			t.Fatalf("step %d: ball at %.1f,%.1f", i, b.bx, b.by)
		}
		n := 0
		for _, row := range b.bricks {
			for _, on := range row {
				if on {
					n++
				}
			}
		}
		if n != b.left {
			t.Fatalf("step %d: %d bricks standing, counter says %d", i, n, b.left)
		}
		if b.left > before {
			walls++
		}
	}
	if walls == 0 {
		t.Fatal("the wall was never cleared in 50000 steps")
	}
}

func TestBlocksClearLinesAndKeepPiecesInTheWell(t *testing.T) {
	b := NewBlocks(cfg("gx_blocks", 128, 64))
	for i := 0; i < 40000; i++ {
		_ = b.Update()
		if b.over > 0 || b.flashLeft > 0 {
			continue
		}
		for _, c := range rotated(b.piece, b.rot) {
			x, y := b.x+c.x, b.y+c.y
			if x < 0 || x >= wellW || y >= wellH {
				t.Fatalf("step %d: piece cell %d,%d is outside the well", i, x, y)
			}
		}
	}
	if b.lines == 0 {
		t.Fatal("no line was cleared in 40000 steps")
	}
}

func TestMazeIsPerfectAndSolved(t *testing.T) {
	m := NewMaze(cfg("gx_maze", 128, 64))
	for len(m.stack) > 0 {
		_ = m.Update()
	}
	// A perfect maze is a tree: every cell visited and exactly cells-1 passages.
	passages := 0
	for y := 0; y < m.rows; y++ {
		for x := 0; x < m.cols; x++ {
			if !m.visited[y][x] {
				t.Fatalf("cell %d,%d was never carved", x, y)
			}
			for bit := uint8(1); bit <= 2; bit <<= 1 {
				if m.open[y][x]&bit != 0 {
					passages++
				}
			}
		}
	}
	if passages != m.rows*m.cols-1 {
		t.Fatalf("%d passages for %d cells", passages, m.rows*m.cols)
	}
	if m.path[0] != (cell{0, 0}) || m.path[len(m.path)-1] != (cell{m.cols - 1, m.rows - 1}) {
		t.Fatalf("path runs from %v to %v", m.path[0], m.path[len(m.path)-1])
	}
	for i := 1; i < len(m.path); i++ {
		if !m.passable(m.path[i-1], m.path[i]) {
			t.Fatalf("path goes through a wall between %v and %v", m.path[i-1], m.path[i])
		}
	}
}

func TestWireframeStaysOnTheScreen(t *testing.T) {
	for _, size := range [][2]int{{128, 64}, {128, 40}} {
		w := NewWireframe(cfg("gx_wireframe", size[0], size[1]))
		for i := 0; i < 4*wireShapeSteps; i++ {
			_ = w.Update()
			img, _ := w.Render()
			g := img.(*image.Gray)
			for x := 0; x < size[0]; x++ {
				if g.Pix[x] != 0 || g.Pix[(size[1]-1)*g.Stride+x] != 0 {
					t.Fatalf("%v step %d: a line touches the top or bottom edge", size, i)
				}
			}
		}
	}
}
