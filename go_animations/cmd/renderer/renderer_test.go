package main

import (
	"bytes"
	"encoding/json"
	"image"
	"image/color"
	"strings"
	"testing"
	"time"

	"github.com/pozitronik/steelclock-go/internal/bitmap"
	"github.com/pozitronik/steelclock-go/internal/config"
)

// profileJSON builds a 128x64 profile with the given widgets.
func profileJSON(t *testing.T, refresh int, widgets ...map[string]any) []byte {
	t.Helper()
	data, err := json.Marshal(map[string]any{
		"refresh_rate_ms": refresh,
		"display":         map[string]any{"width": 128, "height": 64, "background": 0},
		"widgets":         widgets,
	})
	if err != nil {
		t.Fatal(err)
	}
	return data
}

func widgetAt(kind string, x, y, w, h, z int) map[string]any {
	return map[string]any{"type": kind, "position": map[string]any{"x": x, "y": y, "w": w, "h": h, "z": z}}
}

func runStdin(t *testing.T, name string, frames int, profile []byte) ([]byte, error) {
	t.Helper()
	var out bytes.Buffer
	err := runFrom(name, frames, &out, source{stdin: bytes.NewReader(profile)})
	return out.Bytes(), err
}

func TestHackerCodeIsABuiltInAnimationAndTypes(t *testing.T) {
	var out bytes.Buffer
	if err := run("hacker", 40, &out); err != nil {
		t.Fatal(err)
	}
	if out.Len() != 40*frameBytes {
		t.Fatalf("got %d bytes", out.Len())
	}
	first, last := out.Bytes()[:frameBytes], out.Bytes()[39*frameBytes:]
	if bytes.Equal(first, last) {
		t.Fatal("the code should have been typed further after 40 frames")
	}
	if bytes.Equal(last, make([]byte, frameBytes)) {
		t.Fatal("the hacker code screen stayed black")
	}
}

func TestEveryBuiltInProfileParses(t *testing.T) {
	for name, b := range builtins {
		if b.file == "" {
			continue // "custom": always a file of the user's
		}
		data, err := profiles.ReadFile("profiles/" + b.file)
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		if _, _, err := parseProfile(data, b); err != nil {
			t.Fatalf("%s: %v", name, err)
		}
	}
}

func TestStdinProfileIsUsed(t *testing.T) {
	data, err := profiles.ReadFile("profiles/matrix.json")
	if err != nil {
		t.Fatal(err)
	}
	out, err := runStdin(t, "matrix", 2, data)
	if err != nil {
		t.Fatal(err)
	}
	if len(out) != 2*frameBytes {
		t.Fatalf("got %d bytes", len(out))
	}
}

func TestProfilesThatMustBeRejected(t *testing.T) {
	life := widgetAt("game_of_life", 0, 0, 128, 64, 0)
	cases := map[string]struct {
		name    string
		profile []byte
		want    string
	}{
		"malformed JSON":     {"matrix", []byte(`{"widgets": [`), "unexpected"},
		"unknown type":       {"matrix", profileJSON(t, 33, widgetAt("matrix", 0, 0, 128, 64, 0), widgetAt("teleport", 0, 0, 8, 8, 1)), "unknown type"},
		"wrong first widget": {"matrix", profileJSON(t, 33, widgetAt("hyperspace", 0, 0, 128, 64, 0)), "first widget"},
		"screen capture":     {"matrix", profileJSON(t, 33, widgetAt("matrix", 0, 0, 128, 64, 0), widgetAt("screen_mirror", 0, 0, 64, 32, 1)), "not allowed"},
		"audio capture":      {"life", profileJSON(t, 33, life, widgetAt("audio_visualizer", 0, 0, 64, 32, 1)), "not allowed"},
		"too many widgets":   {"life", profileJSON(t, 33, life, life, life, life, life, life, life, life, life), "1 to 8"},
		"no widgets":         {"life", profileJSON(t, 33), "1 to 8"},
		"giant widget":       {"life", profileJSON(t, 33, widgetAt("game_of_life", 0, 0, 100000, 64, 0)), "out of range"},
		"empty widget":       {"life", profileJSON(t, 33, widgetAt("game_of_life", 0, 0, 0, 64, 0)), "out of range"},
		"font on a network share": {"hacker", profileJSON(t, 33, map[string]any{"type": "hacker_code",
			"position": map[string]any{"x": 0, "y": 0, "w": 128, "h": 64}, "text": map[string]any{"font": `\\host\share\x.ttf`}}), "not a path"},
		"font path": {"hacker", profileJSON(t, 33, map[string]any{"type": "hacker_code",
			"position": map[string]any{"x": 0, "y": 0, "w": 128, "h": 64}, "text": map[string]any{"font": `C:/fonts/x.ttf`}}), "not a path"},
		"refresh too fast":  {"life", profileJSON(t, 1, life), "refresh_rate_ms"},
		"refresh too slow":  {"life", profileJSON(t, 5000, life), "refresh_rate_ms"},
		"unknown animation": {"doom", profileJSON(t, 33, life), "unknown animation"},
		"oversized profile": {"life", append(profileJSON(t, 33, life), bytes.Repeat([]byte(" "), maxProfileBytes)...), "too large"},
		"all widgets disabled": {"life", profileJSON(t, 33, map[string]any{"type": "game_of_life", "enabled": false,
			"position": map[string]any{"x": 0, "y": 0, "w": 128, "h": 64}}), "disabled"},
	}
	for label, c := range cases {
		t.Run(label, func(t *testing.T) {
			out, err := runStdin(t, c.name, 1, c.profile)
			if err == nil {
				t.Fatal("expected an error")
			}
			if !strings.Contains(err.Error(), c.want) {
				t.Fatalf("error %q does not mention %q", err, c.want)
			}
			if len(out) != 0 {
				t.Fatalf("a rejected profile must not produce frames, got %d bytes", len(out))
			}
		})
	}
}

func TestCaptureTypesRunOnlyUnderTheirOwnName(t *testing.T) {
	mirror := profileJSON(t, 66, widgetAt("screen_mirror", 0, 0, 128, 64, 0))
	if _, _, err := parseProfile(mirror, builtins["screenmirror"]); err != nil {
		t.Fatalf("the screen mirror profile is valid under its own name: %v", err)
	}
	if _, _, err := parseProfile(mirror, builtins["visualizer"]); err == nil {
		t.Fatal("a screen mirror profile must not run as the visualizer")
	}
}

func TestALayeredProfileIsAccepted(t *testing.T) {
	profile := profileJSON(t, 33,
		widgetAt("game_of_life", 0, 0, 128, 64, 0),
		widgetAt("hacker_code", 64, 32, 64, 32, 5),
	)
	out, err := runStdin(t, "life", 3, profile)
	if err != nil {
		t.Fatal(err)
	}
	if len(out) != 3*frameBytes {
		t.Fatalf("got %d bytes", len(out))
	}
}

// fake is a widget with a fixed image.
type fake struct {
	img   *image.Gray
	pos   config.PositionConfig
	style config.StyleConfig
}

func (f *fake) Name() string                       { return "fake" }
func (f *fake) Update() error                      { return nil }
func (f *fake) Render() (image.Image, error)       { return f.img, nil }
func (f *fake) GetUpdateInterval() time.Duration   { return time.Second }
func (f *fake) GetPosition() config.PositionConfig { return f.pos }
func (f *fake) GetStyle() config.StyleConfig       { return f.style }

func filled(w, h int, v uint8) *image.Gray {
	img := image.NewGray(image.Rect(0, 0, w, h))
	for i := range img.Pix {
		img.Pix[i] = v
	}
	return img
}

func TestCompositeOrderClippingAndTransparency(t *testing.T) {
	canvas := image.NewGray(image.Rect(0, 0, displayWidth, displayHeight))
	bottom := &fake{img: filled(128, 64, 100), pos: config.PositionConfig{W: 128, H: 64, Z: 0}}
	// Half outside the right/bottom edge: must be clipped, not wrapped.
	top := &fake{img: filled(40, 40, 255), pos: config.PositionConfig{X: 108, Y: 44, W: 40, H: 40, Z: 9}}
	// Transparent layer: only its single lit pixel shows.
	glass := filled(10, 10, 0)
	glass.SetGray(1, 1, color.Gray{Y: 200})
	clear := &fake{img: glass, pos: config.PositionConfig{X: 0, Y: 0, W: 10, H: 10, Z: 5}, style: config.StyleConfig{Background: -1}}
	// Given out of order: composite sorts by z.
	layers := []layer{{w: top}, {w: clear}, {w: bottom}}
	sortByZ(layers)
	if err := composite(canvas, 0, layers); err != nil {
		t.Fatal(err)
	}
	if got := canvas.GrayAt(127, 63).Y; got != 255 {
		t.Fatalf("top layer corner = %d", got)
	}
	if got := canvas.GrayAt(107, 43).Y; got != 100 {
		t.Fatalf("outside the top layer = %d", got)
	}
	if got := canvas.GrayAt(0, 0).Y; got != 100 {
		t.Fatalf("a transparent pixel hid the layer below: %d", got)
	}
	if got := canvas.GrayAt(1, 1).Y; got != 200 {
		t.Fatalf("the lit pixel of the transparent layer = %d", got)
	}
}

func TestFramePackingIsMSBFirstRowMajor(t *testing.T) {
	img := filled(128, 64, 0)
	img.SetGray(0, 0, color.Gray{Y: 255})
	img.SetGray(9, 0, color.Gray{Y: 255})
	img.SetGray(127, 63, color.Gray{Y: 255})
	out, err := bitmap.ImageToBytes(img, displayWidth, displayHeight, make([]byte, frameBytes))
	if err != nil {
		t.Fatal(err)
	}
	if len(out) != frameBytes {
		t.Fatalf("%d bytes", len(out))
	}
	if out[0] != 0x80 || out[1] != 0x40 || out[frameBytes-1] != 0x01 {
		t.Fatalf("bytes: first %#02x second %#02x last %#02x", out[0], out[1], out[frameBytes-1])
	}
	for i := 2; i < frameBytes-1; i++ {
		if out[i] != 0 {
			t.Fatalf("byte %d = %#02x", i, out[i])
		}
	}
}
