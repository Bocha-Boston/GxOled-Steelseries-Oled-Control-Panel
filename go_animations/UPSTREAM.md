# Source provenance

This self-contained Go module uses Go widget algorithms from
https://github.com/pozitronik/steelclock-go (GPL-3.0, the same licence as GxOled).

## Taken unmodified from upstream

- `internal/widget/{matrix,hyperspace,gameoflife,starwarsintro}/*.go`: the first four effects, from the source
  archive the maintainer supplied (SteelClock v1.7.6.2), including upstream unit tests.
- `internal/widget/{hackercode,audiovisualizer,screenmirror}/*.go` (v0.7.0): Hacker Code, Audio Visualizer and Screen
  Mirror, from upstream commit `bcdee39` (2026-11), including upstream unit tests (the visualizer's Windows capture
  was changed since, see below).
- `internal/widget/error.go` ("NO AUDIO" placeholder), `internal/shared/**`, `internal/wca/*.go`,
  `internal/bitmap/text.go`: the helpers those three widgets need, from the same commit.
- `internal/bitmap/{draw.go,internal_font.go,segment.go,image.go}` and `internal/bitmap/glyphs/*.go`: upstream
  graphics, dithering and bitmap fonts.
- `internal/config/*.go` (except `gxoled.go`): upstream configuration structures and defaults.
- `internal/widget/{base_widget.go,widget.go}`: upstream lifecycle contracts.
- `profiles/128x64/{matrix,hyperspace,starwars_intro,game_of_life}.json`: the maintainer's SteelClock v1.7.6.2
  profiles; `hacker_code.json` and `audio_visualizer.json`: upstream `profiles/128x64` at `bcdee39`.
- v0.8.0, from upstream commit `bcdee39`: the widgets `internal/widget/{clock,cpu,memory,disk,network,gpu,fps,battery,
  keyboard,keyboardlayout,volume,volumemeter}` with their unit tests (not the integration tests), the metrics
  providers `internal/metrics/{gopsutil,providers,types,mock}.go` (`gopsutil.go` changed, see below; not `hwmon.go`: the LibreHardwareMonitor web
  client is left out, the helper never opens network connections). They stay so that imported SteelClock profiles
  that use them work. The upstream 128x64 profiles of these widgets (`clock.json`, `cpu.json` … `volume_meter.json`)
  were built-in animations in v0.8.0 and were removed in v0.9.0.

## GxOled adaptations

- v0.8.0, `internal/widget/gpu/reader_windows.go`: `pdh.dll` and `dxgi.dll` are loaded with
  `windows.NewLazySystemDLL` (System32 only) instead of `syscall.NewLazyDLL`, so no DLL of the same name next to the
  helper can be loaded; `comCall` converts the COM addresses with `osPointer` (the same conversion, written so that
  `go vet` accepts it) and is marked `//go:uintptrescapes`, so the `&adapter` / `&desc` it passes as `uintptr` live on
  the heap during the call. `internal/widget/fps/reader_windows.go`: the same `go vet`-clean conversion of the RTSS
  mapping address.
- v0.8.0, `internal/metrics`: on Windows the disk counters come from GxOled's `disk_windows.go` (`IOCTL_DISK_PERFORMANCE`
  per fixed drive, read-only, a drive that cannot be opened is skipped) instead of gopsutil's `disk` package, whose
  `init()` writes `HKLM\SYSTEM\CurrentControlSet\Services\PartMgr\EnableCounterForIoctl` when the helper starts;
  `disk_other.go` keeps gopsutil on the other platforms. gopsutil's `disk` package is not linked into the Windows helper.
- `internal/widget/audiovisualizer/audio_visualizer_windows.go` (each change marked "GxOled"): the loopback capture
  reads the mix format's channel count instead of assuming stereo (SteelSeries Sonar's outputs are 7.1 at 96 kHz),
  appends a packet flagged `AUDCLNT_BUFFERFLAGS_SILENT` as zeros without reading it, compensates with the captured
  output's own volume, and moves to the loudest active output (peak meters) when the captured one stays silent for
  1.5 s, since Sonar, Voicemeeter or a per-app output can leave the default output silent while music plays. The logic
  without Windows code is in GxOled's `follow.go` with its tests (`follow_test.go`). (Contributed by fraustiz, pull
  request #2, released in v1.1.0.) v1.1.0 also lets the user choose the output (`--audio-output`, GxOled's
  `output.go`): `auto` follows the sound as above, `default` stays on the default output, an endpoint ID captures that
  output (`wca.FindRenderDevice`), the default one while it is not connected, and never follows.
- GxOled's own code: `internal/widget/gxeffects` and its profiles `gx_*.json` — v0.8.0: Fire `gx_fire`, Snowfall
  `gx_snow`, Pong `gx_pong`, Bounce `gx_bounce` (`gxeffects.go`); v0.9.0: Fireworks `gx_fireworks`, Rain `gx_rain`,
  Aquarium `gx_aquarium`, Lava Lamp `gx_lava`, Plasma `gx_plasma`, 3D Wireframe `gx_wireframe` (`scenes.go`) and the
  self-playing games Snake `gx_snake`, Breakout `gx_breakout`, Falling Blocks `gx_blocks`, Maze `gx_maze`
  (`games.go`), drawn with the small pen of `draw.go`. They need no data and read nothing from the PC.

- `internal/bitmap/font.go`: upstream file with **two changes** - `downloadBundledFont` never downloads anything (the
  helper must not reach the network). A font name that is not a bitmap font or a Windows font falls back to Go's
  built-in face. `font_test.go` tests that no request is made instead of testing the download. Since v0.8.0
  `PlainFontName` also refuses Windows device names (`CON`, `COM1.ttf` …).
- `internal/widget/registry.go`: the upstream registration API (`Register` in each widget's `init`) plus `Lookup`.
- `internal/config/gxoled.go`: exposes the upstream per-widget defaults to the renderer.
- `profiles/128x64/screen_mirror.json`: GxOled's full-screen (128 × 64) version of the upstream profile; GxOled
  normally builds this profile itself from the Widgets page settings and passes it on standard input.
- `cmd/renderer/`: the GxOled bridge (registry-backed dispatch, profile validation, layered compositing with z-order,
  clipping and transparency, 128 × 64 MSB-first frames on stdout). It never opens HID/USB hardware. Since v0.8.0 it
  also runs `--animation custom` (any profile of the user's whose widgets are all allowed) and profiles of other
  display sizes (centred on 128 × 64, larger ones scaled down). The system widgets (clock, CPU, memory, disk, network,
  GPU, FPS, battery, keyboard, volume …) are updated on their own goroutines at their `update_interval`, as
  SteelClock's `WidgetScheduler` does, and an update error is logged instead of ending the helper; the effects keep
  GxOled's once-per-frame update. Values that decide memory or pace (`graph.history` ≤ 1024, `text.size` ≤ 128, clock
  segment / binary sizes ≤ 512, `update_interval` ≥ 0.05 s, `poll_interval` ≥ 0.02 s) are bounded, and log lines start
  with `log: ` so GxOled can tell them from the reason the helper stopped. Font names that are Windows device names
  (`CON`, `COM1.ttf` …) are refused (`internal/bitmap/font.go`).

## Building the helper

`build-windows.sh` builds `gxoled-animations.exe` reproducibly (`-trimpath -buildvcs=false -ldflags="-s -w -buildid="`,
`CGO_ENABLED=0`). With the Go version CI uses (`GO_VERSION` in `.github/workflows/build.yml`) the result is
byte-identical to the committed file; CI (Linux) rebuilds it and fails if it is not, and the release workflow embeds a
fresh build of the tagged source.
