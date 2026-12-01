package main

import (
	"bytes"
	"encoding/json"
	"image"
	"image/color"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// Every built-in name runs and produces frames (v0.8.0 adds GxOled effects, SteelClock presets and combinations).
func TestEveryBuiltInRuns(t *testing.T) {
	for name, b := range builtins {
		if b.capture || b.file == "" {
			continue // the capture types need a screen / sound device; "custom" needs a file
		}
		t.Run(name, func(t *testing.T) {
			var out bytes.Buffer
			if err := run(name, 3, &out); err != nil {
				t.Fatal(err)
			}
			if out.Len() != 3*frameBytes {
				t.Fatalf("got %d bytes", out.Len())
			}
		})
	}
}

func TestCustomNeedsAProfile(t *testing.T) {
	var out bytes.Buffer
	if err := run("custom", 1, &out); err == nil || !strings.Contains(err.Error(), "needs a profile") {
		t.Fatalf("got %v", err)
	}
}

func TestCustomRunsAnyAllowedFirstWidget(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "mine.json")
	profile := profileJSON(t, 100, widgetAt("clock", 0, 0, 128, 64, 0), widgetAt("gx_snow", 0, 0, 128, 64, 1))
	if err := os.WriteFile(path, profile, 0600); err != nil {
		t.Fatal(err)
	}
	var out bytes.Buffer
	if err := runWithProfile("custom", 2, &out, path); err != nil {
		t.Fatal(err)
	}
	if out.Len() != 2*frameBytes {
		t.Fatalf("got %d bytes", out.Len())
	}
	// Capture and network types stay refused, also in a custom profile.
	for _, kind := range []string{"screen_mirror", "audio_visualizer", "weather", "telegram", "doom", "hwmon", "clipboard"} {
		bad := profileJSON(t, 100, widgetAt("clock", 0, 0, 128, 64, 0), widgetAt(kind, 0, 0, 64, 32, 1))
		if _, err := runStdin(t, "custom", 1, bad); err == nil {
			t.Fatalf("%s must be refused", kind)
		}
	}
}

func TestProfilesOfOtherScreenSizesAreCentred(t *testing.T) {
	// A 128x40 keyboard profile: one white widget filling its display.
	data, err := json.Marshal(map[string]any{
		"refresh_rate_ms": 100,
		"display":         map[string]any{"width": 128, "height": 40, "background": 0},
		"widgets":         []any{map[string]any{"type": "gx_bounce", "position": map[string]any{"x": 0, "y": 0, "w": 128, "h": 40}}},
	})
	if err != nil {
		t.Fatal(err)
	}
	out, err := runStdin(t, "custom", 1, data)
	if err != nil {
		t.Fatal(err)
	}
	if len(out) != frameBytes {
		t.Fatalf("got %d bytes", len(out))
	}
	// Rows 0..11 and 52..63 are the black bands.
	rowLit := func(y int) bool { return !bytes.Equal(out[y*16:(y+1)*16], make([]byte, 16)) }
	for _, y := range []int{0, 5, 11, 52, 63} {
		if rowLit(y) {
			t.Fatalf("row %d should be outside the centred 128x40 picture", y)
		}
	}
}

func TestFitToScreen(t *testing.T) {
	screen := image.NewGray(image.Rect(0, 0, displayWidth, displayHeight))
	small := image.NewGray(image.Rect(0, 0, 10, 10))
	small.SetGray(0, 0, color.Gray{Y: 255})
	got := fitToScreen(small, screen, 0).(*image.Gray)
	if got.GrayAt(59, 27).Y != 255 || got.GrayAt(0, 0).Y != 0 {
		t.Fatal("a small picture is centred, not stretched")
	}
	big := image.NewGray(image.Rect(0, 0, 256, 256))
	for i := range big.Pix {
		big.Pix[i] = 255
	}
	got = fitToScreen(big, screen, 0).(*image.Gray)
	// 256x256 scaled to 64x64, centred: columns 32..95 lit, 0..31 black.
	if got.GrayAt(31, 10).Y != 0 || got.GrayAt(32, 10).Y != 255 || got.GrayAt(95, 63).Y != 255 || got.GrayAt(96, 0).Y != 0 {
		t.Fatal("a large picture is scaled down keeping its shape")
	}
	exact := image.NewGray(image.Rect(0, 0, displayWidth, displayHeight))
	if fitToScreen(exact, screen, 0) != image.Image(exact) {
		t.Fatal("a 128x64 frame is passed through")
	}
}

func TestPresetsAreTheUpstreamProfilesUnchanged(t *testing.T) {
	// clock.json, cpu.json, ... are SteelClock's 128x64 profiles as published (see UPSTREAM.md); they must keep
	// their config_name so GxOled can list them.
	for _, name := range []string{"clock", "cpu", "memory", "disk", "network", "gpu", "battery", "keyboard", "volume", "volume_meter"} {
		data, err := profiles.ReadFile("profiles/" + builtins[name].file)
		if err != nil {
			t.Fatal(err)
		}
		if !strings.Contains(string(data), `"config_name"`) {
			t.Fatalf("%s has no config_name", name)
		}
	}
}
