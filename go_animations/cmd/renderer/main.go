// GxOled Go renderer. The upstream SteelClock widget implementations are retained as Go code and found
// through their registry (every widget package registers its type in init); this file only selects a
// profile, validates it, composites the widgets and writes frames. The process NEVER talks to the
// SteelSeries device: GxOled (Rust) owns the HID connection, brightness and the volume-screen handoff.
//
// Stdout is ONLY successive 1024-byte monochrome 128x64 frames in SteelClock's MSB-first pixel order
// (row-major, bit 7 of byte 0 is the top-left pixel). This is the helper's IPC format, not the device's
// HID report format: the host converts it. Stderr carries diagnostics.
package main

import (
	"bufio"
	"embed"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"image"
	"image/color"
	"image/draw"
	"io"
	"log"
	"os"
	"runtime"
	"sort"
	"sync"
	"time"

	"github.com/pozitronik/steelclock-go/internal/bitmap"
	"github.com/pozitronik/steelclock-go/internal/config"
	"github.com/pozitronik/steelclock-go/internal/widget"

	// Widget packages register their types in init.
	"github.com/pozitronik/steelclock-go/internal/widget/audiovisualizer"
	_ "github.com/pozitronik/steelclock-go/internal/widget/battery"
	_ "github.com/pozitronik/steelclock-go/internal/widget/clock"
	_ "github.com/pozitronik/steelclock-go/internal/widget/cpu"
	_ "github.com/pozitronik/steelclock-go/internal/widget/disk"
	_ "github.com/pozitronik/steelclock-go/internal/widget/fps"
	_ "github.com/pozitronik/steelclock-go/internal/widget/gameoflife"
	_ "github.com/pozitronik/steelclock-go/internal/widget/gpu"
	_ "github.com/pozitronik/steelclock-go/internal/widget/gxeffects"
	_ "github.com/pozitronik/steelclock-go/internal/widget/hackercode"
	_ "github.com/pozitronik/steelclock-go/internal/widget/hyperspace"
	_ "github.com/pozitronik/steelclock-go/internal/widget/keyboard"
	_ "github.com/pozitronik/steelclock-go/internal/widget/keyboardlayout"
	_ "github.com/pozitronik/steelclock-go/internal/widget/matrix"
	_ "github.com/pozitronik/steelclock-go/internal/widget/memory"
	_ "github.com/pozitronik/steelclock-go/internal/widget/network"
	_ "github.com/pozitronik/steelclock-go/internal/widget/screenmirror"
	_ "github.com/pozitronik/steelclock-go/internal/widget/starwarsintro"
	_ "github.com/pozitronik/steelclock-go/internal/widget/volume"
	_ "github.com/pozitronik/steelclock-go/internal/widget/volumemeter"
)

//go:embed profiles/*.json
var profiles embed.FS

const (
	displayWidth  = 128
	displayHeight = 64
	frameBytes    = displayWidth * displayHeight / 8
	// maxProfileBytes bounds every profile the helper reads (file or stdin).
	maxProfileBytes = 65536
	// maxWidgets bounds a layered profile.
	maxWidgets = 8
	// maxWidgetSide bounds the size of one widget (the canvas clips; this only limits allocations).
	maxWidgetSide = 512
	// maxDisplaySide bounds the display of a profile. Profiles made for other SteelSeries screens (128x40,
	// 128x36, 128x52, ...) are drawn at their size and centred on the 128x64 screen; larger ones are scaled down.
	maxDisplaySide = 512
)

// builtin is one name the host may pass with --animation.
type builtin struct {
	// file is the embedded default profile ("" for "custom": a profile file or stdin is required).
	file string
	// main is the widget type the profile's first widget must have ("" = any allowed type).
	main string
	// capture is true for the types that read the screen or the audio output. They run only when the host
	// asks for exactly that name, never because an imported animation profile mentions them.
	capture bool
}

var builtins = map[string]builtin{
	"matrix":       {file: "matrix.json", main: "matrix"},
	"hyperspace":   {file: "hyperspace.json", main: "hyperspace"},
	"starwars":     {file: "starwars_intro.json", main: "starwars_intro"},
	"life":         {file: "game_of_life.json", main: "game_of_life"},
	"hacker":       {file: "hacker_code.json", main: "hacker_code"},
	"visualizer":   {file: "audio_visualizer.json", main: "audio_visualizer", capture: true},
	"screenmirror": {file: "screen_mirror.json", main: "screen_mirror", capture: true},
	// GxOled's own effects (gxeffects).
	"fire":      {file: "gx_fire.json", main: "gx_fire"},
	"snow":      {file: "gx_snow.json", main: "gx_snow"},
	"pong":      {file: "gx_pong.json", main: "gx_pong"},
	"bounce":    {file: "gx_bounce.json", main: "gx_bounce"},
	"fireworks": {file: "gx_fireworks.json", main: "gx_fireworks"},
	"snake":     {file: "gx_snake.json", main: "gx_snake"},
	"breakout":  {file: "gx_breakout.json", main: "gx_breakout"},
	"blocks":    {file: "gx_blocks.json", main: "gx_blocks"},
	"plasma":    {file: "gx_plasma.json", main: "gx_plasma"},
	"wireframe": {file: "gx_wireframe.json", main: "gx_wireframe"},
	"rain":      {file: "gx_rain.json", main: "gx_rain"},
	"lava":      {file: "gx_lava.json", main: "gx_lava"},
	"maze":      {file: "gx_maze.json", main: "gx_maze"},
	"aquarium":  {file: "gx_aquarium.json", main: "gx_aquarium"},
	// Any profile the user made or imported (GxOled passes it with --profile-file).
	"custom": {},
}

// visualTypes may appear in any animation profile: they draw procedurally, or show local state of this PC (time,
// load, memory, disk and network counters, GPU load, the frame rate RTSS measures, battery, lock keys, keyboard
// layout, volume level; volume_meter reads the peak level per channel of what plays, from Windows'
// IAudioMeterInformation: a number, not the sound). None of them reads the screen, records the sound or reaches the
// network. The types that
// do (screen_mirror, audio_visualizer; weather, telegram, spotify, doom and the other upstream network widgets are
// not even compiled in) are refused.
var visualTypes = map[string]bool{
	"matrix":          true,
	"hyperspace":      true,
	"starwars_intro":  true,
	"game_of_life":    true,
	"hacker_code":     true,
	"gx_fire":         true,
	"gx_snow":         true,
	"gx_pong":         true,
	"gx_bounce":       true,
	"gx_fireworks":    true,
	"gx_snake":        true,
	"gx_breakout":     true,
	"gx_blocks":       true,
	"gx_plasma":       true,
	"gx_wireframe":    true,
	"gx_rain":         true,
	"gx_lava":         true,
	"gx_maze":         true,
	"gx_aquarium":     true,
	"clock":           true,
	"cpu":             true,
	"memory":          true,
	"disk":            true,
	"network":         true,
	"gpu":             true,
	"fps":             true,
	"battery":         true,
	"keyboard":        true,
	"keyboard_layout": true,
	"volume":          true,
	"volume_meter":    true,
}

// legacyTypes keep the exact behaviour of GxOled up to v0.6.2: their profiles are used as written, without
// the upstream defaults the newer types get.
var legacyTypes = map[string]bool{
	"matrix":         true,
	"hyperspace":     true,
	"starwars_intro": true,
	"game_of_life":   true,
}

// source says where the profile comes from.
type source struct {
	file  string    // --profile-file
	stdin io.Reader // --profile-stdin
}

func run(name string, maxFrames int, output io.Writer) error {
	return runWithProfile(name, maxFrames, output, "")
}

func runWithProfile(name string, maxFrames int, output io.Writer, file string) error {
	return runFrom(name, maxFrames, output, source{file: file})
}

// readLimited reads at most maxProfileBytes from r and fails on anything longer.
func readLimited(r io.Reader) ([]byte, error) {
	data, err := io.ReadAll(io.LimitReader(r, maxProfileBytes+1))
	if err != nil {
		return nil, err
	}
	if len(data) > maxProfileBytes {
		return nil, fmt.Errorf("profile file is too large")
	}
	return data, nil
}

// loadProfile returns the profile text for name from the chosen source.
func loadProfile(name string, src source) ([]byte, builtin, error) {
	b, exists := builtins[name]
	if !exists {
		return nil, b, fmt.Errorf("unknown animation %q", name)
	}
	switch {
	case src.stdin != nil:
		data, err := readLimited(src.stdin)
		return data, b, err
	case src.file != "":
		stat, err := os.Stat(src.file)
		if err != nil {
			return nil, b, err
		}
		if stat.Size() > maxProfileBytes {
			return nil, b, fmt.Errorf("profile file is too large")
		}
		f, err := os.Open(src.file)
		if err != nil {
			return nil, b, err
		}
		defer f.Close()
		data, err := readLimited(f)
		return data, b, err
	case b.file == "":
		return nil, b, fmt.Errorf("animation %q needs a profile file", name)
	default:
		data, err := profiles.ReadFile("profiles/" + b.file)
		return data, b, err
	}
}

// parseProfile decodes and validates a profile for the built-in name it is used with.
func parseProfile(data []byte, b builtin) (*config.Config, []config.WidgetConfig, error) {
	var conf config.Config
	if err := json.Unmarshal(data, &conf); err != nil {
		return nil, nil, err
	}
	if conf.Display.Width < 1 || conf.Display.Height < 1 || conf.Display.Width > maxDisplaySide || conf.Display.Height > maxDisplaySide ||
		conf.RefreshRateMs < 10 || conf.RefreshRateMs > 1000 {
		return nil, nil, fmt.Errorf("invalid profile: display 1-%d px, refresh_rate_ms 10-1000", maxDisplaySide)
	}
	if len(conf.Widgets) == 0 || len(conf.Widgets) > maxWidgets {
		return nil, nil, fmt.Errorf("a profile needs 1 to %d widgets", maxWidgets)
	}
	if b.main != "" && conf.Widgets[0].Type != b.main {
		return nil, nil, fmt.Errorf("invalid profile: the first widget must be %q", b.main)
	}
	var enabled []config.WidgetConfig
	for i := range conf.Widgets {
		w := conf.Widgets[i]
		if _, ok := widget.Lookup(w.Type); !ok {
			return nil, nil, fmt.Errorf("widget %d: unknown type %q", i+1, w.Type)
		}
		if !visualTypes[w.Type] && !(b.capture && w.Type == b.main) {
			return nil, nil, fmt.Errorf("widget %d: type %q is not allowed in this profile", i+1, w.Type)
		}
		p := w.Position
		if p.W < 1 || p.H < 1 || p.W > maxWidgetSide || p.H > maxWidgetSide ||
			p.X < -maxWidgetSide || p.Y < -maxWidgetSide || p.X > maxWidgetSide || p.Y > maxWidgetSide {
			return nil, nil, fmt.Errorf("widget %d: position out of range", i+1)
		}
		// Only internal font names and plain Windows font names: a path could reach another computer (UNC) or a
		// device; the font loader refuses them as well.
		if w.Text != nil && w.Text.Font != "" && !bitmap.IsInternalFont(w.Text.Font) && !bitmap.PlainFontName(w.Text.Font) {
			return nil, nil, fmt.Errorf("widget %d: font %q must be a font name, not a path", i+1, w.Text.Font)
		}
		if !w.IsEnabled() {
			continue
		}
		boundWidget(&w)
		if !legacyTypes[w.Type] {
			config.ApplyWidgetDefaults(&w)
		}
		w.ID = fmt.Sprintf("%s_%d", w.Type, i)
		enabled = append(enabled, w)
	}
	if len(enabled) == 0 {
		return nil, nil, fmt.Errorf("every widget of the profile is disabled")
	}
	return &conf, enabled, nil
}

// layer is one created widget in drawing order.
type layer struct {
	w     widget.Widget
	order int
	// scheduled: a SteelClock system widget, updated on its own goroutine at its update_interval (as SteelClock's
	// scheduler does); an effect or capture widget is updated by the render loop once per frame.
	scheduled bool
}

// systemTypes read the system (or the time) rather than animate. SteelClock updates them on their own goroutine at
// their update_interval and logs an update error instead of stopping: a drive that cannot be read for a moment,
// RTSS closing or a GPU counter that fails once must not end the animation.
var systemTypes = map[string]bool{
	"clock": true, "cpu": true, "memory": true, "disk": true, "network": true, "gpu": true, "fps": true,
	"battery": true, "keyboard": true, "keyboard_layout": true, "volume": true, "volume_meter": true,
}

// Bounds of profile values that decide memory or CPU use (an imported profile is not trusted).
const (
	maxGraphHistory  = 1024
	maxTextSize      = 128
	maxDrawingSide   = 512
	minUpdateSeconds = 0.05
	maxUpdateSeconds = 3600
	minPollSeconds   = 0.02
	maxPollSeconds   = 60
)

// clampInt limits *v to [0, hi] (0 keeps its meaning "default").
func clampInt(v *int, hi int) {
	*v = min(max(*v, 0), hi)
}

// boundWidget caps the values of w that allocate memory or set a pace.
func boundWidget(w *config.WidgetConfig) {
	if w.Graph != nil {
		clampInt(&w.Graph.History, maxGraphHistory)
	}
	if w.Text != nil {
		clampInt(&w.Text.Size, maxTextSize)
	}
	if w.Binary != nil {
		clampInt(&w.Binary.DotSize, maxDrawingSide)
		clampInt(&w.Binary.DotSpacing, maxDrawingSide)
	}
	if w.Segment != nil {
		clampInt(&w.Segment.DigitHeight, maxDrawingSide)
		clampInt(&w.Segment.SegmentThickness, maxDrawingSide)
		clampInt(&w.Segment.DigitSpacing, maxDrawingSide)
	}
	if w.PerCore != nil {
		clampInt(&w.PerCore.Margin, maxDrawingSide)
	}
	if w.Layout != nil {
		clampInt(&w.Layout.Spacing, maxDrawingSide)
	}
	if w.UpdateInterval != 0 {
		w.UpdateInterval = min(max(w.UpdateInterval, minUpdateSeconds), maxUpdateSeconds)
	}
	if w.PollInterval != 0 {
		w.PollInterval = min(max(w.PollInterval, minPollSeconds), maxPollSeconds)
	}
}

func createWidgets(cfgs []config.WidgetConfig) ([]layer, error) {
	layers := make([]layer, 0, len(cfgs))
	for i, cfg := range cfgs {
		constructor, _ := widget.Lookup(cfg.Type)
		w, err := constructor(cfg)
		if err != nil {
			stopAll(layers)
			return nil, fmt.Errorf("%s: %w", cfg.Type, err)
		}
		if w == nil {
			stopAll(layers)
			return nil, fmt.Errorf("%s: no widget was created", cfg.Type)
		}
		layers = append(layers, layer{w: w, order: i, scheduled: systemTypes[cfg.Type]})
	}
	sortByZ(layers)
	return layers, nil
}

// sortByZ puts lower z first; equal z keeps the profile order (as the upstream layout manager does).
func sortByZ(layers []layer) {
	sort.SliceStable(layers, func(a, b int) bool {
		return layers[a].w.GetPosition().Z < layers[b].w.GetPosition().Z
	})
}

func stopAll(layers []layer) {
	for _, l := range layers {
		widget.StopWidget(l.w)
	}
}

// composite draws the rendered widgets onto canvas in z-order, clipped to the canvas. A widget whose style
// background is -1 is transparent: its background pixels leave the layers below visible.
func composite(canvas *image.Gray, background uint8, layers []layer) error {
	for i := range canvas.Pix {
		canvas.Pix[i] = background
	}
	for _, l := range layers {
		img, err := l.w.Render()
		if err != nil {
			return fmt.Errorf("%s: %w", l.w.Name(), err)
		}
		if img == nil {
			continue // hidden (auto-hide)
		}
		pos := l.w.GetPosition()
		if l.w.GetStyle().Background == -1 {
			compositeTransparent(canvas, img, pos)
			continue
		}
		dest := image.Rect(pos.X, pos.Y, pos.X+pos.W, pos.Y+pos.H)
		draw.Draw(canvas, dest, img, img.Bounds().Min, draw.Over)
	}
	return nil
}

// compositeTransparent copies the non-black pixels of img to canvas at pos (clipped).
func compositeTransparent(canvas *image.Gray, img image.Image, pos config.PositionConfig) {
	b := img.Bounds()
	cb := canvas.Bounds()
	for y := 0; y < b.Dy() && y < pos.H; y++ {
		dy := pos.Y + y
		if dy < cb.Min.Y || dy >= cb.Max.Y {
			continue
		}
		for x := 0; x < b.Dx() && x < pos.W; x++ {
			dx := pos.X + x
			if dx < cb.Min.X || dx >= cb.Max.X {
				continue
			}
			r, g, bl, _ := img.At(b.Min.X+x, b.Min.Y+y).RGBA()
			gray := uint8(((299*r + 587*g + 114*bl) / 1000) >> 8)
			if gray != 0 {
				canvas.SetGray(dx, dy, color.Gray{Y: gray})
			}
		}
	}
}

// fitToScreen puts a frame of any profile size on the 128x64 screen: unchanged when it is 128x64, centred when it
// is smaller (a 128x40 keyboard profile gets a band of the display background above and below), scaled down to fit
// (nearest neighbour, aspect ratio kept, integer arithmetic so the limiting side is exactly 128 or 64) and centred
// when it is larger.
func fitToScreen(img image.Image, screen *image.Gray, background uint8) image.Image {
	b := img.Bounds()
	w, h := b.Dx(), b.Dy()
	if w == displayWidth && h == displayHeight {
		return img
	}
	for i := range screen.Pix {
		screen.Pix[i] = background
	}
	dw, dh := w, h
	if w > displayWidth || h > displayHeight {
		if w*displayHeight >= h*displayWidth {
			dw, dh = displayWidth, max(h*displayWidth/w, 1)
		} else {
			dw, dh = max(w*displayHeight/h, 1), displayHeight
		}
	}
	ox, oy := (displayWidth-dw)/2, (displayHeight-dh)/2
	for y := 0; y < dh; y++ {
		sy := b.Min.Y + min(y*h/dh, h-1)
		for x := 0; x < dw; x++ {
			sx := b.Min.X + min(x*w/dw, w-1)
			r, g, bl, _ := img.At(sx, sy).RGBA()
			screen.SetGray(ox+x, oy+y, color.Gray{Y: uint8(((299*r + 587*g + 114*bl) / 1000) >> 8)})
		}
	}
	return screen
}

// frameOf returns the image of one frame: the composite of all layers, or the single legacy widget's image.
func frameOf(canvas *image.Gray, background uint8, layers []layer, legacySingle bool) (image.Image, error) {
	if legacySingle {
		img, err := layers[0].w.Render()
		if err != nil {
			return nil, err
		}
		if img == nil {
			return nil, fmt.Errorf("widget returned nil image")
		}
		return img, nil
	}
	if err := composite(canvas, background, layers); err != nil {
		return nil, err
	}
	return canvas, nil
}

// scheduleUpdates updates the scheduled (system) layers once now and then on their own goroutines at their
// update_interval, as SteelClock's WidgetScheduler does: an error is logged (at most once a minute per widget) and
// the widget keeps its last picture. The returned function stops the goroutines and waits for them.
func scheduleUpdates(layers []layer) func() {
	stop := make(chan struct{})
	var wg sync.WaitGroup
	for _, l := range layers {
		if !l.scheduled {
			continue
		}
		w := l.w
		var lastLog time.Time
		update := func() {
			if err := w.Update(); err != nil && time.Since(lastLog) >= time.Minute {
				lastLog = time.Now()
				log.Printf("%s: update failed, keeping the last picture: %v", w.Name(), err)
			}
		}
		update() // the first frame already shows data
		interval := w.GetUpdateInterval()
		if interval < time.Duration(minUpdateSeconds*float64(time.Second)) {
			interval = time.Duration(minUpdateSeconds * float64(time.Second))
		}
		wg.Add(1)
		go func() {
			defer wg.Done()
			ticker := time.NewTicker(interval)
			defer ticker.Stop()
			for {
				select {
				case <-stop:
					return
				case <-ticker.C:
					update()
				}
			}
		}()
	}
	return func() {
		close(stop)
		wg.Wait()
	}
}

func runFrom(name string, maxFrames int, output io.Writer, src source) error {
	data, b, err := loadProfile(name, src)
	if err != nil {
		return err
	}
	conf, cfgs, err := parseProfile(data, b)
	if err != nil {
		return err
	}
	layers, err := createWidgets(cfgs)
	if err != nil {
		return err
	}
	defer stopAll(layers)
	stopUpdates := scheduleUpdates(layers)
	defer stopUpdates()

	interval := time.Duration(conf.RefreshRateMs) * time.Millisecond
	// The original SteelClock updater runs at the selected profile rate. Every widget is updated once per
	// frame, as GxOled always did for its animations.
	ticker := time.NewTicker(interval)
	defer ticker.Stop()
	writer := bufio.NewWriterSize(output, 4096)
	canvas := image.NewGray(image.Rect(0, 0, conf.Display.Width, conf.Display.Height))
	screen := image.NewGray(image.Rect(0, 0, displayWidth, displayHeight))
	background := uint8(0)
	if conf.Display.Background > 0 && conf.Display.Background <= 255 {
		background = uint8(conf.Display.Background)
	}
	buffer := make([]byte, frameBytes)
	// A profile of one of the first four effects with a single widget takes exactly the path it took up to
	// v0.6.2 (the widget's own image, scaled to the screen by ImageToBytes if it is not 128x64).
	legacySingle := len(layers) == 1 && legacyTypes[cfgs[0].Type] && conf.Display.Width == displayWidth && conf.Display.Height == displayHeight
	for frame := 0; maxFrames == 0 || frame < maxFrames; frame++ {
		for _, l := range layers {
			if l.scheduled {
				continue
			}
			if err := l.w.Update(); err != nil {
				return fmt.Errorf("%s: %w", l.w.Name(), err)
			}
		}
		frameImage, err := frameOf(canvas, background, layers, legacySingle)
		if err != nil {
			return err
		}
		if !legacySingle {
			frameImage = fitToScreen(frameImage, screen, background)
		}
		mono, err := bitmap.ImageToBytes(frameImage, displayWidth, displayHeight, buffer)
		if err != nil {
			return err
		}
		if len(mono) != frameBytes {
			return fmt.Errorf("frame has %d bytes, expected %d", len(mono), frameBytes)
		}
		if _, err := writer.Write(mono); err != nil {
			return err
		}
		if err := writer.Flush(); err != nil {
			return err
		}
		if maxFrames == 0 || frame+1 < maxFrames {
			<-ticker.C
		}
	}
	return nil
}

func main() {
	// COM (audio capture) is per OS thread: widgets are created, updated and stopped on this one.
	runtime.LockOSThread()
	// Log lines (warnings of the widgets) start with "log: ", so GxOled can tell them from the one line that says
	// why the helper stopped.
	log.SetOutput(os.Stderr)
	log.SetFlags(0)
	log.SetPrefix("log: ")
	animation := flag.String("animation", "", "a built-in name (matrix, fire, snake, ...; see builtins), custom, visualizer or screenmirror")
	frames := flag.Int("frames", 0, "number of frames (0 = run until stopped)")
	custom := flag.String("profile-file", "", "user-customized profile JSON")
	fromStdin := flag.Bool("profile-stdin", false, "read the profile JSON from standard input")
	audioOutput := flag.String("audio-output", audiovisualizer.OutputAuto,
		"the output the visualizer listens to: auto (the one that plays), default (Windows' default output) or an endpoint ID")
	flag.Parse()
	audiovisualizer.SetOutput(*audioOutput)
	src := source{file: *custom}
	if *fromStdin {
		if *custom != "" {
			fmt.Fprintln(os.Stderr, errors.New("use either --profile-file or --profile-stdin"))
			os.Exit(2)
		}
		src = source{stdin: os.Stdin}
	}
	if err := runFrom(*animation, *frames, os.Stdout, src); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
