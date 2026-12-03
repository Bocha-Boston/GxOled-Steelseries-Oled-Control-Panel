package gxeffects

import (
	"image"
	"image/color"
	"math"
	"math/rand"
	"sync"

	"github.com/pozitronik/steelclock-go/internal/bitmap/glyphs"
	"github.com/pozitronik/steelclock-go/internal/config"
	"github.com/pozitronik/steelclock-go/internal/widget"
)

// Games that play themselves (v0.9.0): Snake, Breakout, Falling Blocks and Maze. Each step of Update is one move.

func init() {
	widget.Register("gx_snake", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewSnake(cfg), nil })
	widget.Register("gx_breakout", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewBreakout(cfg), nil })
	widget.Register("gx_blocks", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewBlocks(cfg), nil })
	widget.Register("gx_maze", func(cfg config.WidgetConfig) (widget.Widget, error) { return NewMaze(cfg), nil })
}

type cell struct{ x, y int }

var dirs4 = [4]cell{{1, 0}, {0, 1}, {-1, 0}, {0, -1}}

// ───────────────────────── Snake ─────────────────────────

const snakePitch = 4 // a 3 × 3 block and a 1 px gap

// Snake plays itself: it takes the shortest way to the food that leaves it room, and otherwise the move with the
// most room. When it is stuck it blinks and starts over.
type Snake struct {
	*widget.BaseWidget
	mu         sync.Mutex
	w, h       int
	cols, rows int
	body       []cell // head first
	food       cell
	dying      int
	rng        *rand.Rand
}

func NewSnake(cfg config.WidgetConfig) *Snake {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	s := &Snake{BaseWidget: base, w: w, h: h, cols: max(w/snakePitch, 4), rows: max(h/snakePitch, 4), rng: newRand()}
	s.reset()
	return s
}

func (s *Snake) reset() {
	y := s.rows / 2
	s.body = []cell{{3, y}, {2, y}, {1, y}}
	s.dying = 0
	s.placeFood()
}

func (s *Snake) occupied() []bool {
	occ := make([]bool, s.cols*s.rows)
	for _, c := range s.body {
		occ[c.y*s.cols+c.x] = true
	}
	return occ
}

func (s *Snake) placeFood() {
	occ := s.occupied()
	free := make([]cell, 0, len(occ))
	for i, o := range occ {
		if !o {
			free = append(free, cell{i % s.cols, i / s.cols})
		}
	}
	if len(free) == 0 {
		s.dying = 12
		return
	}
	s.food = free[s.rng.Intn(len(free))]
}

func (s *Snake) inside(c cell) bool { return c.x >= 0 && c.y >= 0 && c.x < s.cols && c.y < s.rows }

// reach counts the cells reachable from `from` over free cells (the tail moves away, so it counts as free).
func (s *Snake) reach(from cell, occ []bool) int {
	seen := make([]bool, len(occ))
	queue := []cell{from}
	seen[from.y*s.cols+from.x] = true
	n := 0
	for len(queue) > 0 {
		c := queue[0]
		queue = queue[1:]
		n++
		for _, d := range dirs4 {
			nc := cell{c.x + d.x, c.y + d.y}
			if s.inside(nc) && !seen[nc.y*s.cols+nc.x] && !occ[nc.y*s.cols+nc.x] {
				seen[nc.y*s.cols+nc.x] = true
				queue = append(queue, nc)
			}
		}
	}
	return n
}

// firstStepTo returns the first move of a shortest free path from the head to the food.
func (s *Snake) firstStepTo(occ []bool) (cell, bool) {
	head := s.body[0]
	prev := make([]int, len(occ))
	for i := range prev {
		prev[i] = -1
	}
	start := head.y*s.cols + head.x
	prev[start] = start
	queue := []cell{head}
	for len(queue) > 0 {
		c := queue[0]
		queue = queue[1:]
		if c == s.food {
			i := c.y*s.cols + c.x
			for prev[i] != start {
				i = prev[i]
			}
			return cell{i % s.cols, i / s.cols}, true
		}
		for _, d := range dirs4 {
			nc := cell{c.x + d.x, c.y + d.y}
			if !s.inside(nc) {
				continue
			}
			ni := nc.y*s.cols + nc.x
			if prev[ni] == -1 && !occ[ni] {
				prev[ni] = c.y*s.cols + c.x
				queue = append(queue, nc)
			}
		}
	}
	return cell{}, false
}

func (s *Snake) Update() error {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.dying > 0 {
		s.dying--
		if s.dying == 0 {
			s.reset()
		}
		return nil
	}
	occ := s.occupied()
	tail := s.body[len(s.body)-1]
	occ[tail.y*s.cols+tail.x] = false
	head := s.body[0]
	next, ok := s.firstStepTo(occ)
	// Going for the food must leave room for the body; otherwise take the move with the most room.
	if ok {
		occ[next.y*s.cols+next.x] = true
		if s.reach(next, occ) < len(s.body) {
			ok = false
		}
		occ[next.y*s.cols+next.x] = false
	}
	if !ok {
		best := -1
		for _, d := range dirs4 {
			nc := cell{head.x + d.x, head.y + d.y}
			if !s.inside(nc) || occ[nc.y*s.cols+nc.x] {
				continue
			}
			occ[nc.y*s.cols+nc.x] = true
			room := s.reach(nc, occ)
			occ[nc.y*s.cols+nc.x] = false
			if room > best {
				best, next = room, nc
			}
		}
		if best < 0 {
			s.dying = 12
			return nil
		}
	}
	s.body = append([]cell{next}, s.body...)
	if next == s.food {
		s.placeFood()
	} else {
		s.body = s.body[:len(s.body)-1]
	}
	return nil
}

func (s *Snake) Render() (image.Image, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	img := s.CreateCanvas()
	p := newPen(img)
	ox := (s.w - s.cols*snakePitch + 1) / 2
	oy := (s.h - s.rows*snakePitch + 1) / 2
	at := func(c cell) (int, int) { return ox + c.x*snakePitch, oy + c.y*snakePitch }
	if s.dying == 0 || s.dying%4 < 2 {
		for i, c := range s.body {
			x, y := at(c)
			if i == 0 {
				p.fill(x, y, 3, 3)
			} else {
				// Body segments are hollow, the head is solid.
				p.rect(x, y, 3, 3)
			}
		}
	}
	fx, fy := at(s.food)
	p.set(fx+1, fy)
	p.set(fx, fy+1)
	p.set(fx+2, fy+1)
	p.set(fx+1, fy+2)
	s.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Breakout ─────────────────────────

const (
	brickCols = 12
	brickRows = 5
)

// Breakout plays itself: the paddle follows the ball with a little delay and hits it at a different point every
// time, so the ball goes everywhere. A cleared wall comes back.
type Breakout struct {
	*widget.BaseWidget
	mu             sync.Mutex
	w, h           int
	bricks         [brickRows][brickCols]bool
	left           int
	bx, by, vx, vy float64
	paddle         float64
	aim            float64
	pause          int
	rng            *rand.Rand
}

func NewBreakout(cfg config.WidgetConfig) *Breakout {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	b := &Breakout{BaseWidget: base, w: w, h: h, rng: newRand()}
	b.newWall()
	return b
}

func (b *Breakout) brickW() int { return max((b.w-8)/brickCols, 2) }

func (b *Breakout) newWall() {
	for r := range b.bricks {
		for c := range b.bricks[r] {
			b.bricks[r][c] = true
		}
	}
	b.left = brickRows * brickCols
	b.serve()
}

func (b *Breakout) serve() {
	b.paddle = float64(b.w) / 2
	b.bx, b.by = b.paddle, float64(b.h-8)
	speed := 1.6 * math.Max(float64(b.h)/64, 0.5)
	ang := -math.Pi/2 + (b.rng.Float64()-0.5)*1.2
	b.vx, b.vy = speed*math.Cos(ang), speed*math.Sin(ang)
	b.aim = (b.rng.Float64() - 0.5) * 10
	b.pause = 20
}

func (b *Breakout) brickAt(x, y float64) (int, int, bool) {
	bw := b.brickW()
	ox := (b.w - bw*brickCols) / 2
	c := int(math.Floor((x - float64(ox)) / float64(bw)))
	r := int(math.Floor((y - 6) / 4))
	if r < 0 || r >= brickRows || c < 0 || c >= brickCols {
		return 0, 0, false
	}
	return r, c, b.bricks[r][c]
}

func (b *Breakout) Update() error {
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.pause > 0 {
		b.pause--
		return nil
	}
	paddleY := float64(b.h - 4)
	// The paddle moves at a limited speed towards where it wants to hit the ball.
	target := b.bx + b.aim
	step := 2.2 * math.Max(float64(b.h)/64, 0.5)
	b.paddle += clampf(target-b.paddle, -step, step)
	b.paddle = clampf(b.paddle, 8, float64(b.w-8))

	nx, ny := b.bx+b.vx, b.by+b.vy
	if nx < 1 || nx > float64(b.w-2) {
		b.vx = -b.vx
		nx = b.bx + b.vx
	}
	if ny < 1 {
		b.vy = -b.vy
		ny = b.by + b.vy
	}
	if r, c, hit := b.brickAt(nx, ny); hit {
		b.bricks[r][c] = false
		b.left--
		// Coming in from the side flips the horizontal direction, otherwise the vertical one.
		if _, _, fromSide := b.brickAt(nx, b.by); !fromSide {
			b.vy = -b.vy
		} else {
			b.vx = -b.vx
		}
		nx, ny = b.bx+b.vx, b.by+b.vy
	}
	if b.vy > 0 && ny >= paddleY-1 && ny <= paddleY+1 && math.Abs(nx-b.paddle) <= 9 {
		// The farther from the middle the paddle is hit, the flatter the ball leaves.
		off := clampf((nx-b.paddle)/9, -1, 1)
		speed := math.Hypot(b.vx, b.vy)
		ang := -math.Pi/2 + off*1.0
		b.vx, b.vy = speed*math.Cos(ang), speed*math.Sin(ang)
		ny = paddleY - 1
		b.aim = (b.rng.Float64() - 0.5) * 14
	}
	b.bx, b.by = nx, ny
	if b.by > float64(b.h+2) {
		b.serve()
	}
	if b.left == 0 {
		b.newWall()
	}
	return nil
}

func (b *Breakout) Render() (image.Image, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	img := b.CreateCanvas()
	p := newPen(img)
	bw := b.brickW()
	ox := (b.w - bw*brickCols) / 2
	for r := 0; r < brickRows; r++ {
		for c := 0; c < brickCols; c++ {
			if b.bricks[r][c] {
				p.fill(ox+c*bw, 6+r*4, bw-1, 3)
			}
		}
	}
	p.fill(int(b.paddle)-8, b.h-4, 17, 2)
	p.fill(int(math.Round(b.bx)), int(math.Round(b.by)), 2, 2)
	b.ApplyBorder(img)
	return img, nil
}

// ───────────────────────── Falling Blocks ─────────────────────────

const (
	wellW = 10
	wellH = 20
)

// The seven pieces, each as four cells in its spawn rotation; rotations are computed.
var pieces = [7][4]cell{
	{{0, 1}, {1, 1}, {2, 1}, {3, 1}}, // I
	{{0, 0}, {1, 0}, {0, 1}, {1, 1}}, // O
	{{1, 0}, {0, 1}, {1, 1}, {2, 1}}, // T
	{{1, 0}, {2, 0}, {0, 1}, {1, 1}}, // S
	{{0, 0}, {1, 0}, {1, 1}, {2, 1}}, // Z
	{{0, 0}, {0, 1}, {1, 1}, {2, 1}}, // J
	{{2, 0}, {0, 1}, {1, 1}, {2, 1}}, // L
}

func rotated(p int, rot int) [4]cell {
	cells := pieces[p]
	for r := 0; r < rot%4; r++ {
		for i, c := range cells {
			cells[i] = cell{-c.y, c.x}
		}
	}
	// Move to the top-left corner.
	minX, minY := 9, 9
	for _, c := range cells {
		minX, minY = min(minX, c.x), min(minY, c.y)
	}
	for i := range cells {
		cells[i].x -= minX
		cells[i].y -= minY
	}
	return cells
}

// Blocks plays the falling-blocks game by itself: for every piece it tries each rotation and column and takes the
// one that leaves the well lowest, flattest and without holes. A full well empties and the game starts again.
type Blocks struct {
	*widget.BaseWidget
	mu                sync.Mutex
	w, h              int
	well              [wellH][wellW]bool
	piece, next       int
	rot, x, y         int
	targetRot, target int
	lines             int
	flash             []int
	flashLeft         int
	over              int
	rng               *rand.Rand
}

func NewBlocks(cfg config.WidgetConfig) *Blocks {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	b := &Blocks{BaseWidget: base, w: w, h: h, rng: newRand()}
	b.next = b.rng.Intn(7)
	b.spawn()
	return b
}

func (b *Blocks) fits(cells [4]cell, x, y int) bool {
	for _, c := range cells {
		cx, cy := c.x+x, c.y+y
		if cx < 0 || cx >= wellW || cy >= wellH || (cy >= 0 && b.well[cy][cx]) {
			return false
		}
	}
	return true
}

// score rates the well after dropping a piece (weights after Yiyuan Lee's well-known tuned heuristic).
func score(well *[wellH][wellW]bool) float64 {
	heights := [wellW]int{}
	holes, lines := 0, 0
	for x := 0; x < wellW; x++ {
		for y := 0; y < wellH; y++ {
			if well[y][x] {
				if heights[x] == 0 {
					heights[x] = wellH - y
				}
			} else if heights[x] > 0 {
				holes++
			}
		}
	}
	for y := 0; y < wellH; y++ {
		full := true
		for x := 0; x < wellW; x++ {
			full = full && well[y][x]
		}
		if full {
			lines++
		}
	}
	agg, bump := 0, 0
	for x := 0; x < wellW; x++ {
		agg += heights[x]
		if x > 0 {
			bump += abs(heights[x] - heights[x-1])
		}
	}
	return -0.51*float64(agg) + 0.76*float64(lines) - 0.36*float64(holes) - 0.18*float64(bump)
}

func (b *Blocks) plan() {
	best := math.Inf(-1)
	for rot := 0; rot < 4; rot++ {
		cells := rotated(b.piece, rot)
		for x := -2; x < wellW; x++ {
			if !b.fits(cells, x, 0) {
				continue
			}
			y := 0
			for b.fits(cells, x, y+1) {
				y++
			}
			trial := b.well
			for _, c := range cells {
				if c.y+y >= 0 {
					trial[c.y+y][c.x+x] = true
				}
			}
			if s := score(&trial); s > best {
				best, b.targetRot, b.target = s, rot, x
			}
		}
	}
}

func (b *Blocks) spawn() {
	b.piece, b.next = b.next, b.rng.Intn(7)
	b.rot, b.x, b.y = 0, wellW/2-1, 0
	if !b.fits(rotated(b.piece, 0), b.x, b.y) {
		b.over = wellH
		return
	}
	b.plan()
}

func (b *Blocks) lock() {
	for _, c := range rotated(b.piece, b.rot) {
		if c.y+b.y >= 0 {
			b.well[c.y+b.y][c.x+b.x] = true
		}
	}
	b.flash = b.flash[:0]
	for y := 0; y < wellH; y++ {
		full := true
		for x := 0; x < wellW; x++ {
			full = full && b.well[y][x]
		}
		if full {
			b.flash = append(b.flash, y)
		}
	}
	if len(b.flash) > 0 {
		b.flashLeft = 6
		return
	}
	b.spawn()
}

func (b *Blocks) clearLines() {
	for _, row := range b.flash {
		for y := row; y > 0; y-- {
			b.well[y] = b.well[y-1]
		}
		b.well[0] = [wellW]bool{}
	}
	b.lines += len(b.flash)
	b.flash = b.flash[:0]
	b.spawn()
}

func (b *Blocks) Update() error {
	b.mu.Lock()
	defer b.mu.Unlock()
	switch {
	case b.over > 0:
		// Game over: the well empties row by row from the top, then a new game starts.
		b.well[wellH-b.over] = [wellW]bool{}
		b.over--
		if b.over == 0 {
			b.lines = 0
			b.spawn()
		}
	case b.flashLeft > 0:
		b.flashLeft--
		if b.flashLeft == 0 {
			b.clearLines()
		}
	case b.rot != b.targetRot && b.fits(rotated(b.piece, b.rot+1), b.x, b.y):
		b.rot = (b.rot + 1) % 4
	case b.x != b.target && b.fits(rotated(b.piece, b.rot), b.x+sign(b.target-b.x), b.y):
		b.x += sign(b.target - b.x)
	case b.fits(rotated(b.piece, b.rot), b.x, b.y+1):
		b.y++
	default:
		b.lock()
	}
	return nil
}

func (b *Blocks) Render() (image.Image, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	img := b.CreateCanvas()
	p := newPen(img)
	cellPx := max(min((b.h-4)/wellH, (b.w-4)/wellW), 1)
	ox := (b.w - wellW*cellPx) / 2
	oy := (b.h - wellH*cellPx) / 2
	block := func(x, y int) {
		if cellPx >= 3 {
			// A hollow centre makes the blocks read as blocks.
			p.fill(ox+x*cellPx, oy+y*cellPx, cellPx, cellPx)
			p.unset(ox+x*cellPx+cellPx/2, oy+y*cellPx+cellPx/2)
		} else {
			p.fill(ox+x*cellPx, oy+y*cellPx, cellPx, cellPx)
		}
	}
	p.line(ox-2, oy-1, ox-2, oy+wellH*cellPx)
	p.line(ox+wellW*cellPx+1, oy-1, ox+wellW*cellPx+1, oy+wellH*cellPx)
	p.line(ox-2, oy+wellH*cellPx+1, ox+wellW*cellPx+1, oy+wellH*cellPx+1)
	flashing := map[int]bool{}
	for _, row := range b.flash {
		flashing[row] = true
	}
	for y := 0; y < wellH; y++ {
		if flashing[y] && b.flashLeft%2 == 1 {
			continue
		}
		for x := 0; x < wellW; x++ {
			if b.well[y][x] {
				block(x, y)
			}
		}
	}
	if b.over == 0 && b.flashLeft == 0 {
		for _, c := range rotated(b.piece, b.rot) {
			if c.y+b.y >= 0 {
				block(c.x+b.x, c.y+b.y)
			}
		}
	}
	// The next piece on the right, the cleared lines on the left.
	nx := ox + wellW*cellPx + 8
	for _, c := range rotated(b.next, 0) {
		p.fill(nx+c.x*cellPx, oy+4+c.y*cellPx, cellPx, cellPx)
	}
	white := color.Gray{Y: 255}
	text := itoa(b.lines)
	glyphs.DrawText(img, text, ox-6-glyphs.MeasureText(text, glyphs.Font3x5), oy+2, glyphs.Font3x5, white)
	b.ApplyBorder(img)
	return img, nil
}

func itoa(v int) string {
	if v == 0 {
		return "0"
	}
	var buf [20]byte
	i := len(buf)
	for v > 0 {
		i--
		buf[i] = byte('0' + v%10)
		v /= 10
	}
	return string(buf[i:])
}

// ───────────────────────── Maze ─────────────────────────

const mazePitch = 4 // a 3 px corridor and a 1 px wall

// Maze carves a maze before your eyes (depth first, a few steps per frame), then a runner finds the way from the
// top-left to the bottom-right corner, and after a pause it starts over.
type Maze struct {
	*widget.BaseWidget
	mu         sync.Mutex
	w, h       int
	cols, rows int
	// open[y][x] bit 0: east wall removed, bit 1: south wall removed.
	open    [][]uint8
	visited [][]bool
	stack   []cell
	path    []cell
	shown   int
	hold    int
	rng     *rand.Rand
}

func NewMaze(cfg config.WidgetConfig) *Maze {
	base := widget.NewBaseWidget(cfg)
	w, h := size(base)
	m := &Maze{BaseWidget: base, w: w, h: h, cols: max((w-1)/mazePitch, 2), rows: max((h-1)/mazePitch, 2), rng: newRand()}
	m.reset()
	return m
}

func (m *Maze) reset() {
	m.open = make([][]uint8, m.rows)
	m.visited = make([][]bool, m.rows)
	for y := range m.open {
		m.open[y] = make([]uint8, m.cols)
		m.visited[y] = make([]bool, m.cols)
	}
	m.visited[0][0] = true
	m.stack = []cell{{0, 0}}
	m.path = nil
	m.shown = 0
	m.hold = 0
}

func (m *Maze) carve() {
	c := m.stack[len(m.stack)-1]
	var options []cell
	for _, d := range dirs4 {
		n := cell{c.x + d.x, c.y + d.y}
		if n.x >= 0 && n.y >= 0 && n.x < m.cols && n.y < m.rows && !m.visited[n.y][n.x] {
			options = append(options, n)
		}
	}
	if len(options) == 0 {
		m.stack = m.stack[:len(m.stack)-1]
		return
	}
	n := options[m.rng.Intn(len(options))]
	switch {
	case n.x > c.x:
		m.open[c.y][c.x] |= 1
	case n.x < c.x:
		m.open[n.y][n.x] |= 1
	case n.y > c.y:
		m.open[c.y][c.x] |= 2
	default:
		m.open[n.y][n.x] |= 2
	}
	m.visited[n.y][n.x] = true
	m.stack = append(m.stack, n)
}

func (m *Maze) passable(a, b cell) bool {
	switch {
	case b.x == a.x+1:
		return m.open[a.y][a.x]&1 != 0
	case b.x == a.x-1:
		return m.open[b.y][b.x]&1 != 0
	case b.y == a.y+1:
		return m.open[a.y][a.x]&2 != 0
	default:
		return m.open[b.y][b.x]&2 != 0
	}
}

func (m *Maze) solve() {
	goal := cell{m.cols - 1, m.rows - 1}
	prev := map[cell]cell{{0, 0}: {-1, -1}}
	queue := []cell{{0, 0}}
	for len(queue) > 0 {
		c := queue[0]
		queue = queue[1:]
		if c == goal {
			break
		}
		for _, d := range dirs4 {
			n := cell{c.x + d.x, c.y + d.y}
			if n.x < 0 || n.y < 0 || n.x >= m.cols || n.y >= m.rows {
				continue
			}
			if _, seen := prev[n]; !seen && m.passable(c, n) {
				prev[n] = c
				queue = append(queue, n)
			}
		}
	}
	for c := goal; c.x >= 0; c = prev[c] {
		m.path = append([]cell{c}, m.path...)
	}
}

func (m *Maze) Update() error {
	m.mu.Lock()
	defer m.mu.Unlock()
	switch {
	case len(m.stack) > 0:
		for i := 0; i < 3 && len(m.stack) > 0; i++ {
			m.carve()
		}
		if len(m.stack) == 0 {
			m.solve()
			m.hold = 25
		}
	case m.hold > 0 && m.shown == 0:
		m.hold--
		if m.hold == 0 {
			m.shown = 1
		}
	case m.shown < len(m.path):
		m.shown++
		if m.shown == len(m.path) {
			m.hold = 60
		}
	case m.hold > 0:
		m.hold--
		if m.hold == 0 {
			m.reset()
		}
	}
	return nil
}

func (m *Maze) Render() (image.Image, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	img := m.CreateCanvas()
	p := newPen(img)
	ox := (m.w - (m.cols*mazePitch + 1)) / 2
	oy := (m.h - (m.rows*mazePitch + 1)) / 2
	// Walls: the outer frame, then every wall that is still standing between two cells.
	p.rect(ox, oy, m.cols*mazePitch+1, m.rows*mazePitch+1)
	for y := 0; y < m.rows; y++ {
		for x := 0; x < m.cols; x++ {
			px, py := ox+x*mazePitch, oy+y*mazePitch
			if x < m.cols-1 && m.open[y][x]&1 == 0 {
				p.line(px+mazePitch, py, px+mazePitch, py+mazePitch)
			}
			if y < m.rows-1 && m.open[y][x]&2 == 0 {
				p.line(px, py+mazePitch, px+mazePitch, py+mazePitch)
			}
		}
	}
	centre := func(c cell) (int, int) { return ox + c.x*mazePitch + 2, oy + c.y*mazePitch + 2 }
	if len(m.stack) > 0 {
		hx, hy := centre(m.stack[len(m.stack)-1])
		p.fill(hx-1, hy-1, 3, 3)
	}
	for i := 1; i < m.shown && i < len(m.path); i++ {
		x0, y0 := centre(m.path[i-1])
		x1, y1 := centre(m.path[i])
		p.line(x0, y0, x1, y1)
	}
	if m.shown > 0 && m.shown <= len(m.path) {
		hx, hy := centre(m.path[m.shown-1])
		p.fill(hx-1, hy-1, 3, 3)
	}
	m.ApplyBorder(img)
	return img, nil
}
