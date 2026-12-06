<h1 align="center">
  <img src="docs/images/banner.png" alt="GxOled Advanced: the pixel Gx logo, the name and an OLED showing a clock" width="100%">
</h1>

<p align="center">
  <b>An unofficial OLED control panel for compatible SteelSeries base stations.</b><br>
  Clock styles, media screens with a progress bar, a system monitor, a calculator, a volume meter, a battery indicator, burn-in mitigation, SteelClock-Go animations and widgets, an audio visualizer, screen and webcam mirrors, a GIF editor, brightness controls and a native Windows settings window with seven themes — built on <a href="https://github.com/JerwuQu/ggoled">JerwuQu/ggoled</a>.
</p>

<p align="center">
  <a href="https://github.com/Bocha-Boston/GxOled-Steelseries-Oled-Control-Panel/releases/tag/v1.1.0"><img alt="Release v1.1.0" src="https://img.shields.io/badge/release-v1.1.0-ff6b00?style=for-the-badge"></a>
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-1f2937?style=for-the-badge">
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-1f2937?style=for-the-badge"></a>
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-1f2937?style=for-the-badge">
</p>

<p align="center">
  <a href="https://github.com/Bocha-Boston/GxOled-Steelseries-Oled-Control-Panel/releases/tag/v1.1.0"><b>Download v1.1.0</b></a>
  &nbsp;·&nbsp; <a href="#new-in-this-release">New</a>
  &nbsp;·&nbsp; <a href="#features">Features</a>
  &nbsp;·&nbsp; <a href="#gallery">Gallery</a>
  &nbsp;·&nbsp; <a href="#get-started">Get started</a>
  &nbsp;·&nbsp; <a href="#developers--ai-agents">Developers &amp; AI agents</a>
  &nbsp;·&nbsp; <a href="#changelogs">Changelogs</a>
</p>

<p align="center">
  <img src="docs/images/gxoled-advanced-main.gif" alt="A tour of the GxOled Advanced settings window: the clock gallery, an animation, GIF Studio, the media screen, the widgets, the Display page with the battery indicator, the General page with its themes, the About page and the Media page in the Arctic theme in Turkish, with the Live OLED panel following every change" width="900"><br>
  <sub>The settings window of v1.1.0: the Live OLED panel on the right shows what the base station displays. Drawn by the window's own interface code (<a href="tools/make_readme_images.py"><code>tools/make_readme_images.py</code></a>); the frame of Windows is left out.</sub>
</p>

## New in this release

**v1.1.0** — five contributions by **[fraustiz](https://github.com/fraustiz)** merged and extended, seven themes in the place of the classic settings window, and a battery indicator on the OLED.

- **AMD GPU temperature** — the System Monitor reads a Radeon's temperature from AMD's driver; it showed `--` without a sensor app *(fraustiz, #1)*.
- **Audio source of the visualizer** (Media page) — **Automatic** (default) follows the output that plays, also with SteelSeries Sonar or Voicemeeter *(fraustiz, #2)*; **Manual** listens to the output you pick from the PC's list.
- **Battery indicator** — the headset's and the spare battery's charge over every screen, drawn like the base station's own screen: **Off** (default), **On change** (2, 3, 4 or 5 s), **When the headset is low** (2 of 8 or less), **Always** (high burn-in risk) *(fraustiz, #5; times added)*.
- **Shut-down, restart, sign-out** — the OLED gets GxOled's quit screen instead of keeping the last frame *(fraustiz, #3)*.
- **Headset state on Windows** — the base station's answers now arrive (batteries, headset on / off) *(fraustiz, #4)*, so the connection icon is right from the start.
- **Themes** — the classic window is gone; *General → Theme*: Dark, Light, OLED Black, Arctic, Crimson, Violet, Sand.
- **Credits** — a *Contributors* list in About.

Compiled and unit-tested (Linux; Windows in CI); fraustiz verified each pull request on his PC with an Arctis Nova Pro Wireless, the merged release was **not verified on a physical base station**. Details: [`CHANGELOG.md`](CHANGELOG.md) · open points: [`docs/KNOWN-ISSUES.md`](docs/KNOWN-ISSUES.md).

## Features

- **Clock gallery** — 12 styles: Digital Standard and Big, Monochrome Bold, Segment, a Casio-inspired digital dial, round and square analog dials, Modern Round and Square, Clean Digital and two calendar designs; thumbnails are the real OLED pictures and a live 128 × 64 preview follows every change.
- **OLED burn-in mitigation** — an independent screen shifter plus clock-specific **Random Movements** and **No overlapping Pixels** modes. These distribute static pixel usage; they **do not guarantee** that burn-in cannot occur.
- **Animations** — SteelClock's **Matrix Rain**, **Hyperspace**, **Star Wars Intro**, **Game of Life** and **Hacker Code**, and GxOled's **Fire**, **Snowfall**, **Pong**, **Bounce**, **Fireworks**, **Rain**, **Aquarium**, **Lava Lamp**, **Plasma**, **3D Wireframe**, **Snake**, **Breakout**, **Falling Blocks** and **Maze** (19 built-ins), with editable / importable / exportable JSON profiles (up to 8 layered widgets of 31 types, any screen size). The Go renderer runs as a supervised helper; GxOled retains control of the USB/OLED connection.
- **Widgets** — **System Monitor** (own readings, GPU temperature from NVIDIA's and AMD's drivers, plus MSI Afterburner, RTSS, Core Temp, HWiNFO, AIDA64, LibreHardwareMonitor), **Calculator**, **Volume**, **Screen Mirror** (SteelClock) and **Webcam Mirror** (GxOled) on the OLED ([`docs/WIDGETS.md`](docs/WIDGETS.md)).
- **Media screens** — three styles for what plays (title, artist, a progress bar and the times) from Windows' media session.
- **Audio Visualizer** — SteelClock's spectrum bars of the sound that plays, shown while music plays (Media page, on by default); it follows the output that plays (SteelSeries Sonar, Voicemeeter) or listens to one you choose.
- **Battery indicator** — the headset's and the spare battery's charge in the top corners, like the base station's own screen, over every clock, animation, GIF and widget (Display page; off by default).
- **GIF Studio** — edit a GIF for the OLED: fit/rotate/mirror/zoom/shift, background, brightness/contrast/gamma/threshold/auto levels, Floyd–Steinberg, Atkinson, ordered, threshold or no dithering, speed, minimum frame time, trim and loop, with live source and OLED-result previews. Play it on the base station, save the settings as a project, export the result as a two-colour GIF. Processing model after [GGIF-Studio](https://github.com/D4rkTT/GGIF-Studio) (MIT); layers, text and a timeline are not included yet. Details: [`docs/GIF-STUDIO.md`](docs/GIF-STUDIO.md).
- **Display & daily controls** — device brightness levels 1–10, idle screensaver/stock display behavior, native volume overlay cooperation with a selectable hold time (**Display → Volume screen time**, 1–5 s, default 2.5 s), and optional media information.
- **Native Windows settings** — one modern window with seven themes (Dark, Light, OLED Black, Arctic, Crimson, Violet, Sand), English/Türkçe, Tray/Window/Hybrid modes, optional Windows startup, and saved preferences ([`docs/MODERN-UI.md`](docs/MODERN-UI.md)).
- **At a glance in the tray** — the tray icon is the black "Gx" while a base station is connected and turns red when none is found; its tooltip says so in words.

## Gallery

Every picture here is drawn by GxOled's own code — the OLED screens by the same functions that draw the base station's display, the window by the settings window's interface code — and regenerated with [`tools/make_readme_images.py`](tools/make_readme_images.py). They are not photographs of the hardware.

<p align="center">
  <img src="docs/images/oled-slideshow.gif" alt="A slideshow of everything GxOled can show on the OLED: the 12 clock styles, the media screens, the System Monitor, the calculator, the volume widget, GIF Studio's sample and the 19 animations, each with its name" width="408"><br>
  <sub>The slideshow: 12 clocks, 3 media screens, 6 widget screens, GIF Studio's sample and 19 animations.</sub>
</p>

### Clocks

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/clock-digital-standard.png" alt="The Digital Standard clock style on the OLED" width="200"><br><sub>Digital Standard</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-digital-big.png" alt="The Digital Big clock style on the OLED" width="200"><br><sub>Digital Big</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-monochrome-bold.png" alt="The Monochrome Bold clock style on the OLED" width="200"><br><sub>Monochrome Bold</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-segment.png" alt="The Segment clock style on the OLED" width="200"><br><sub>Segment</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/clock-casio-digital-dial.png" alt="The Casio Digital Dial clock style on the OLED" width="200"><br><sub>Casio Digital Dial</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-analog-round.png" alt="The Analog Round clock style on the OLED" width="200"><br><sub>Analog Round</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-analog-square.png" alt="The Analog Square clock style on the OLED" width="200"><br><sub>Analog Square</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-modern-round.png" alt="The Modern Round clock style on the OLED" width="200"><br><sub>Modern Round</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/clock-modern-square.png" alt="The Modern Square clock style on the OLED" width="200"><br><sub>Modern Square</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-clean-digital.png" alt="The Clean Digital clock style on the OLED" width="200"><br><sub>Clean Digital</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-left-calendar.png" alt="The Left Calendar clock style on the OLED" width="200"><br><sub>Left Calendar</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/clock-right-calendar.png" alt="The Right Calendar clock style on the OLED" width="200"><br><sub>Right Calendar</sub></td>
  </tr>
</table>

### Animations

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/anim-matrix.gif" alt="The Matrix Rain animation on the OLED" width="200"><br><sub>Matrix Rain</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-hyperspace.gif" alt="The Hyperspace animation on the OLED" width="200"><br><sub>Hyperspace</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-starwars.gif" alt="The Star Wars Intro animation on the OLED" width="200"><br><sub>Star Wars Intro</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-life.gif" alt="The Game of Life animation on the OLED" width="200"><br><sub>Game of Life</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/anim-hacker.gif" alt="The Hacker Code animation on the OLED" width="200"><br><sub>Hacker Code</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-fire.gif" alt="The Fire animation on the OLED" width="200"><br><sub>Fire</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-snow.gif" alt="The Snowfall animation on the OLED" width="200"><br><sub>Snowfall</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-pong.gif" alt="The Pong animation on the OLED" width="200"><br><sub>Pong</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/anim-bounce.gif" alt="The Bounce animation on the OLED" width="200"><br><sub>Bounce</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-fireworks.gif" alt="The Fireworks animation on the OLED" width="200"><br><sub>Fireworks</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-snake.gif" alt="The Snake animation on the OLED" width="200"><br><sub>Snake</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-breakout.gif" alt="The Breakout animation on the OLED" width="200"><br><sub>Breakout</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/anim-blocks.gif" alt="The Falling Blocks animation on the OLED" width="200"><br><sub>Falling Blocks</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-plasma.gif" alt="The Plasma animation on the OLED" width="200"><br><sub>Plasma</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-wireframe.gif" alt="The 3D Wireframe animation on the OLED" width="200"><br><sub>3D Wireframe</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-rain.gif" alt="The Rain animation on the OLED" width="200"><br><sub>Rain</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/anim-lava.gif" alt="The Lava Lamp animation on the OLED" width="200"><br><sub>Lava Lamp</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-maze.gif" alt="The Maze animation on the OLED" width="200"><br><sub>Maze</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/anim-aquarium.gif" alt="The Aquarium animation on the OLED" width="200"><br><sub>Aquarium</sub></td>
  </tr>
</table>

### Widgets, media and GIF Studio

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/monitor-three-columns.png" alt="System Monitor, 3 columns" width="200"><br><sub>System Monitor · 3 columns</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/monitor-meter-bars.png" alt="System Monitor, meter bars" width="200"><br><sub>System Monitor · meter bars</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/monitor-compact-split.png" alt="System Monitor, compact split" width="200"><br><sub>System Monitor · compact split</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/monitor-history.png" alt="System Monitor, history graphs" width="200"><br><sub>System Monitor · history graphs</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/calculator.png" alt="The calculator after (128+40)*2" width="200"><br><sub>Calculator</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/volume.gif" alt="The volume widget: Windows volume and a live left / right level meter" width="200"><br><sub>Volume</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/media-centered-studio.png" alt="Media screen, Centered Studio" width="200"><br><sub>Media · Centered Studio</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/media-modern-card.png" alt="Media screen, Modern Card" width="200"><br><sub>Media · Modern Card</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/oled/media-classic.png" alt="Media screen, Classic" width="200"><br><sub>Media · Classic</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/gif-studio-sample.gif" alt="GIF Studio's sample GIF as the OLED shows it" width="200"><br><sub>GIF Studio · sample GIF</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/battery-clock.png" alt="The battery indicator over a clock: the headset's battery at 6 of 8 top left, a full spare battery top right" width="200"><br><sub>Battery indicator · over a clock</sub></td>
    <td align="center" valign="top"><img src="docs/images/oled/battery-animation.gif" alt="The battery indicator over the Fireworks animation: the headset charging over its cable, the spare battery half full" width="200"><br><sub>Battery indicator · over an animation</sub></td>
  </tr>
</table>

### Settings window

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/images/gallery/01.png" alt="General: opening mode, language, Start with Windows, when GxOled closes and the gallery of the seven themes" width="270"><br><sub>General</sub></td>
    <td align="center" valign="top"><img src="docs/images/gallery/02.png" alt="Clock: the gallery of 12 styles and the Live OLED panel" width="270"><br><sub>Clock</sub></td>
    <td align="center" valign="top"><img src="docs/images/gallery/03.png" alt="Animations: the 19 built-in profiles, Fireworks playing" width="270"><br><sub>Animations</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/gallery/04.png" alt="GIF Studio: library, preview with the trash can next to Pause, picture settings" width="270"><br><sub>GIF Studio</sub></td>
    <td align="center" valign="top"><img src="docs/images/gallery/05.png" alt="Media: Show media metadata, the Audio Visualizer, its audio source (Automatic) and the media styles" width="270"><br><sub>Media</sub></td>
    <td align="center" valign="top"><img src="docs/images/gallery/06.png" alt="Widgets: Screen Mirror and Webcam Mirror, the System Monitor running" width="270"><br><sub>Widgets</sub></td>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="docs/images/gallery/07.png" alt="Display, scrolled down: connection status icon, battery indicator with its modes and times, brightness and volume screen time" width="270"><br><sub>Display</sub></td>
    <td align="center" valign="top"><img src="docs/images/gallery/08.png" alt="About: links, credits and licence" width="270"><br><sub>About</sub></td>
    <td align="center" valign="top"><img src="docs/images/gallery/09.png" alt="The Media page in the Arctic theme, in Turkish: Manual audio source with the list of the PC's outputs" width="270"><br><sub>Arctic theme · Türkçe</sub></td>
  </tr>
</table>

## Get started

1. Download [**`GxOled.Advanced.v1.1.0.exe`**](https://github.com/Bocha-Boston/GxOled-Steelseries-Oled-Control-Panel/releases/download/v1.1.0/GxOled.Advanced.v1.1.0.exe) from the [v1.1.0 release](https://github.com/Bocha-Boston/GxOled-Steelseries-Oled-Control-Panel/releases/tag/v1.1.0). To verify it, compare its SHA-256 with `SHA256SUMS.txt` (next to the download, `sha256sum -c SHA256SUMS.txt` does it).
2. Connect a supported **SteelSeries base station** over USB and run GxOled.
3. Open **Settings** (using the tray icon or the configured window mode). Select **Clock**, **Animations**, **GIF Studio**, or **Display**.
4. Use **Display → Clock burn-in protection** for clock movement, and **Display → OLED screen shift** for whole-screen shifting.
5. **Display → Volume screen time** sets how long the base station's own volume screen stays after you turn the knob before GxOled returns (1, 1.5, 2, 2.5, 3, 4 or 5 s). Background: [`docs/VOLUME_OSD_HANDOFF.md`](docs/VOLUME_OSD_HANDOFF.md).

**Compatibility:** the code identifies Arctis Nova Pro **Wired** (`12CB`, `12CD`) and **Wireless** (`12E0`, `12E5`, `225D`) base stations. Nova Elite (`2244`) is experimental and not hardware-verified here. These IDs are USB **product IDs**, not a promise of universal SteelSeries compatibility. Windows is the primary tested desktop target; Linux/macOS sources exist but are not equivalent to a verified Windows release.

**Türkçe kısa bilgi:** Saat, GIF ve animasyon seçeneklerini Windows ayar penceresinden yönetebilirsiniz. Tepsi simgesi **siyah** ise uygulama çalışıyor ve baz istasyonu bağlıdır; **kırmızı** ise baz istasyonu (DAC) bağlı değildir ve OLED ekran sürülmüyordur. Yanık izi koruması riski azaltır, tamamen ortadan kaldırmaz. Her sürümün ayrıntılı değişiklik listesi en altta **Changelogs** başlığındadır; bilinen sorunlar [`docs/KNOWN-ISSUES.md`](docs/KNOWN-ISSUES.md) dosyasındadır.

## Developers & AI agents

The sections below are intentionally collapsed for everyday users. They are **source-oriented tutorials**, not promises that unreleased features already work. Development contributions are welcome; protect the stable UI and review changes against the actual device protocol. Documentation index: [`docs/README.md`](docs/README.md).

<details>
<summary><strong>1. Architecture, module map and single-owner OLED pipeline</strong></summary>

GxOled combines a Rust device backend, an SDL3/tray application, a native Win32 settings window, and an embedded Go animation process:

| Location | Purpose |
|---|---|
| `gxoled_lib/src/` | HID discovery, USB product IDs (`SUPPORTED_PRODUCT_IDS`), report packing and device I/O |
| `gxoled_draw/src/` | One-bit frame composition on a 30 fps render thread, clocks, text, OLED screen shifting, animation layers (also the simple GIF decoder the CLI uses) |
| `gxoled_draw/src/casio.rs` | Casio-inspired 128 × 64 clock rendering |
| `gxoled_studio/src/` | GIF Studio engine: settings, decoding with limits, fit/rotate/zoom, tone and dither, playback plan, GIF export, project files — no OS dependency, see [`docs/GIF-STUDIO.md`](docs/GIF-STUDIO.md) |
| `gxoled_ui/` | Settings window toolkit: layout, SVG scene rasterised by `resvg`, embedded Inter fonts and Lucide icons, interaction state machine, the seven themes (`theme.rs`) — no OS dependency |
| `gxoled_app/src/main.rs` | Settings/configuration, tray events, clocks and animation state |
| `gxoled_app/src/modern_window.rs`, `modern_ui.rs`, `settings_ui.rs` | The settings window (Win32 host, bridge to the application, failure guard) — see [`docs/MODERN-UI.md`](docs/MODERN-UI.md); the classic window was removed in v1.1.0 |
| `gxoled_app/src/shell.rs`, `profile_files.rs` | Message pump, tray-click hook, links, message boxes; the profile list and files |
| `gxoled_app/src/battery.rs`, `session.rs`, `audio.rs` | When the battery indicator shows; the end of a Windows session; the Volume widget's readings and the list of audio outputs |
| `gxoled_app/src/go_bridge.rs` | Starts and supervises the Go helper and consumes raw monochrome frames |
| `gxoled_app/src/sources.rs`, `widgets.rs`, `webcam.rs` | One frame source at a time (animation, visualizer, screen / webcam mirror), widget settings, the Media Foundation webcam — see [`docs/WIDGETS.md`](docs/WIDGETS.md) |
| `gxoled_app/src/startup.rs` | *Start with Windows* (Run key + Task Manager's StartupApproved mark) |
| `go_animations/internal/widget/` | Upstream SteelClock-Go widgets: Matrix, Hyperspace, Star Wars Intro, Game of Life, Hacker Code, Audio Visualizer, Screen Mirror |
| `go_animations/cmd/renderer/` | Headless Go process: registry-backed dispatch, profile validation, layered compositing, embedded default profiles |
| `gxoled_cli/src/main.rs` | Standalone command-line controls |
| `assets/branding/`, `gxoled_app/assets/`, `tools/make_branding.py` | Logo and icon masters, the icons the EXE embeds, and the generator — see [`docs/BRANDING.md`](docs/BRANDING.md) |
| `tools/sync_readme_changelog.py`, `release-notes/` | Builds the *Changelogs* section below from `CHANGELOG.md`; the short text that becomes each GitHub release body |
| `.github/workflows/` | `build.yml` (tests, Go helper, README check, Windows / MinGW / Flatpak builds) and `release.yml` (publishes a release when a `release/v<version>-advanced` branch is pushed) |

**Frame ownership:** Go renders `128 × 64` single-bit frames (1,024 bytes, MSB-first). Rust receives those frames and is the **only component** that writes to the base station via USB/HID. The Go helper does not contact the device or GameSense. Do not add a second simultaneous OLED writer.

**Contributors:** [fraustiz](https://github.com/fraustiz) — the AMD GPU temperature, the visualizer following the output that plays, the OLED at the end of a session, the Windows HID queries and the battery indicator (v1.1.0).

**Third-party provenance:** the app is derived from [JerwuQu/ggoled](https://github.com/JerwuQu/ggoled); the seven Go widgets and supporting code derive from [pozitronik/steelclock-go](https://github.com/pozitronik/steelclock-go) (see [`go_animations/UPSTREAM.md`](go_animations/UPSTREAM.md)). GIF Studio is an independent Rust reimplementation of the processing model of [D4rkTT/GGIF-Studio](https://github.com/D4rkTT/GGIF-Studio) (MIT), not a bundled Electron UI. Licences and notices: [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Preserve licenses and attribution.

</details>

<details>
<summary><strong>2. Build and test on Windows (Rust + optional Go)</strong></summary>

Prerequisites: current Rust toolchain with `cargo` (Rust 1.88 or newer), Visual Studio C++ build tools, and CMake/SDL3 build requirements. Use a **short checkout path** such as `C:\gx` to avoid deeply nested Windows/CMake paths. Build from the repository root:

```powershell
cargo check --locked -p gxoled_app --features sdl3-static
cargo test --locked -p gxoled_app -p gxoled_lib -p gxoled_draw -p gxoled_studio -p gxoled_ui --features gxoled_app/sdl3-static
cargo build --locked --release -p gxoled_app --features sdl3-static
```

The desktop executable is `target\release\gxoled.exe`, **not** automatically `release\gxoled.exe`. On Windows you can also invoke `Validate-Windows.cmd` for check → tests → build (the same crates as CI). The CLI can be built separately:

```powershell
cargo build --locked --release -p gxoled_cli
```

On Linux no device is needed for the tests: `cargo test --locked -p gxoled_lib -p gxoled_draw -p gxoled_studio -p gxoled_ui`; the `gxoled_app` tests run there too with `--features gxoled_app/sdl3-static` (it builds SDL3 and needs `cmake` and the X11 development packages). The Windows-only code is compiled only on Windows.

**Go renderer:** `go_animations/gxoled-animations.exe` is embedded at compile time using `include_bytes!`. The source contains this helper; do not delete it as “build junk”. When changing Go widget code, regenerate it **before** building the Rust app, with **Go 1.24.7** (the version CI uses):

```powershell
cd go_animations
go vet ./...
go test ./...
$env:CGO_ENABLED='0'; $env:GOOS='windows'; $env:GOARCH='amd64'
go build -trimpath -buildvcs=false -ldflags="-s -w -buildid=" -o gxoled-animations.exe ./cmd/renderer
cd ..
cargo build --locked --release -p gxoled_app --features sdl3-static
```

(On Linux / macOS: `go_animations/build-windows.sh`.) The build is reproducible: CI (job *Go animation helper*, Linux) rebuilds the helper and **fails if the committed EXE differs by a single byte** from the build of the committed source; the Windows job rebuilds it on Windows and reports the comparison; the release workflow builds it from the tagged source and embeds that build. It also runs `gofmt`, `go vet` (Linux and Windows), `go test`, and checks that the two copies of the built-in profiles are identical. A successful compile does **not** validate physical OLED hardware.

**Python helpers** (standard library only, except Pillow for the branding script): `python3 tools/sync_readme_changelog.py --check` and `python3 -m unittest discover -s tools` run in CI as well.

</details>

<details>
<summary><strong>3. Animation profiles — JSON tutorial and validation rules</strong></summary>

The built-in presets are in [`go_animations/profiles/128x64/`](go_animations/profiles/128x64/) and the embedded renderer copies are in [`go_animations/cmd/renderer/profiles/`](go_animations/cmd/renderer/profiles/). Animation widget types: `matrix`, `hyperspace`, `starwars_intro`, `game_of_life`, `hacker_code`. (`audio_visualizer` and `screen_mirror` run only from the Media and Widgets pages, never from an animation profile.)

To make a custom animation profile in the Windows interface:

1. Open **Animations**, choose one of the five engines and select **New Profile**, **Import** or **Edit**.
2. For a new profile, use **Reset** in the JSON editor to populate a valid default template.
3. Change settings for that widget only; save/apply the configuration and select the profile.
4. Export the profile before experimenting with complex changes.

The validator expects **1 to 8 widgets** of the animation types above (the first one decides the engine; each has a `position` with `x`, `y`, `w`, `h` up to 512 px and a `z` order; `"style": {"background": -1}` makes a layer transparent), display dimensions **128 × 64** and `refresh_rate_ms` from **10 to 1000**. The profile is limited to **64 KiB**. Example of a layered profile: [`docs/WIDGETS.md`](docs/WIDGETS.md). It does **not** check the widgets' own numbers: zero sizes or huge counts can crash or hang the helper. GxOled notices a helper that stops (it restarts it and, after three quick stops, returns to the clock and shows the helper's error line); a helper that stays alive but silent is not detected — see [`docs/KNOWN-ISSUES.md`](docs/KNOWN-ISSUES.md). Start from the complete [Matrix JSON profile](go_animations/profiles/128x64/matrix.json) rather than inventing required nested fields.

Custom profiles are stored in `%APPDATA%\GxOled\profiles\custom\` on typical Windows installations. Only files whose name (with `.json`) has at most 120 characters, all from `A–Z a–z 0–9 . _ -`, and whose content passes the validator are listed; any other file in that folder is ignored without a message.

Preserve both profile-copy locations when you edit built-in defaults; `//go:embed` compiles the renderer's copies into its EXE. Test with `cd go_animations; go test ./...` and then rebuild the helper.

</details>

<details>
<summary><strong>4. Burn-in controls, GIF playback and configuration behavior</strong></summary>

**Two separate shift mechanisms:**

- **OLED screen shift:** Off/Low/High applies a small translation during frame composition. The drawing module advances this on a roughly **90-second** cycle.
- **Clock burn-in protection:** Off / **Random Movements** / **No overlapping Pixels** selects clock placement strategies, normally updated at minute boundaries. The second mode aims to reduce consecutive clock pixel overlap by moving the clock to a position at least 12 px clear of the previous one; when the clock is too large for that (the analog clocks, Digital Big), it takes the position furthest from the previous one. The Casio-inspired full-screen clock does not use the clock-specific repositioning, although the independent OLED shifter can still apply.

OLED protection **reduces risk**, not panel wear. Avoid leaving static imagery at high brightness indefinitely.

**GIF Studio** (since v0.6.0): a single-GIF editor (crate `gxoled_studio`, page in `gxoled_ui`) with live previews, playback on the OLED, GIF export and project files — see [`docs/GIF-STUDIO.md`](docs/GIF-STUDIO.md). It is not a layer editor, text/video editor or draggable timeline. Keep development claims separate from release claims. The application bounds image size, frame count and decoded pixels for safety. The settings window and the tray menu play GIFs through `gxoled_studio`; the **CLI** (`gxoled-cli anim`) uses its own simple decoder in `gxoled_draw::decode_frames`, without the Studio limits.

**Configuration:** on Windows settings normally reside at `%APPDATA%\GxOled\config.toml` and are persisted between launches; a file that cannot be read is kept as `config.toml.bad` before fresh settings replace it. Keep backwards compatibility for existing serialized enum variants and stored paths. Windows startup registration belongs to the current user rather than a system-wide installation. Device brightness uses protocol steps 1–10 (the window and the tray show them as 10 % … 100 %); they are steps of the base station, not calibrated luminance.

</details>

<details>
<summary><strong>5. AI agent / contributor checklist — one settings window, seven themes</strong></summary>

1. Read this README, [`CHANGELOG.md`](CHANGELOG.md), the [documentation index](docs/README.md) and [`go_animations/UPSTREAM.md`](go_animations/UPSTREAM.md), then the target module. Establish what the **current release** really contains (changelog, GitHub Releases) before changing documentation; `stable` on the Releases page is the older *GxOled Light* v0.4.0 build.
2. Tags and release branches are immutable references: never delete, retag or force-push them (the release workflow refuses an existing tag). Keep experiments on a separate feature branch. The settings window is the only one since v1.1.0 (`gxoled_ui` and `modern_*.rs`; the classic Win32 window was removed): a feature gets a card or a chip group on the page it belongs to, not a redesign of the window.
3. Colours come from the theme palettes (`gxoled_ui/src/theme.rs`): every theme has the same roles, so use a role (`p.accent`, `p.text_dim` …) rather than a hard-coded colour; `every_theme_is_readable` checks the contrast of every theme, and the render tests draw every page in every theme.
4. Preserve the Rust HID ownership model, 128 × 64 output dimensions, configuration compatibility, and licensing notices. Do not remove `go_animations/gxoled-animations.exe` while Rust embeds it.
5. For changes to display or animations, run the Rust checks/tests/build and the applicable Go tests. Manually validate Win32 controls, tray behavior, live preview, reconnect, GIF timing, and the base station when hardware is available.
6. Record validation honestly: **compiled**, **unit-tested**, and **verified on a physical base station** are different statuses. Prefer reproducible focused commits, explain UI deltas, and publish development previews separately from releases.
7. Write a change **once**: in `CHANGELOG.md`, with a "Verification status (be precise)" bullet. Then run `python3 tools/sync_readme_changelog.py` (it rewrites the *Changelogs* section below) and write the short `release-notes/vX.Y.Z.md`. CI fails when README and changelog differ.
8. Review security and dependency updates (`cargo audit` when installed). Do not import a whole Electron/GameSense client into the HID app without an explicit architectural decision, a license review and a testable integration path.

</details>

<details>
<summary><strong>6. Linux/CLI and alternative workflows</strong></summary>

The CLI remains available for direct commands:

```sh
gxoled-cli --help
gxoled-cli brightness 1
gxoled-cli text "Hello, World!"
gxoled-cli img image.png
gxoled-cli anim animation.gif
```

For direct USB permissions on Linux, review [`11-steelseries-arctis-nova.rules`](11-steelseries-arctis-nova.rules) (it covers all six supported product IDs and grants every local user access to the HID device). A Flatpak manifest and systemd user service are provided under [`flatpak/`](flatpak/) and [`gxoled.service`](gxoled.service), but they require platform-specific packaging and testing. A prebuilt Linux or macOS binary is not provided. The CLI is less hardened than the application (a few invalid arguments still end in a panic); see [`docs/KNOWN-ISSUES.md`](docs/KNOWN-ISSUES.md).

</details>

<details>
<summary><strong>7. Logo, gallery, changelog and release workflow</strong></summary>

- **Logo and icons:** [`docs/BRANDING.md`](docs/BRANDING.md) lists every file and the colour rule (black = running, red = no base station). `python3 tools/make_branding.py` re-creates the icons, the ICO, the banner and the social-preview picture from one description of the mark.
- **Gallery:** every README picture is made by `python3 tools/make_readme_images.py` from the application's own drawing code (`gxoled_ui/examples/readme_shots.rs` and the Go helper); see [`docs/images/gallery/README.md`](docs/images/gallery/README.md).
- **Changelog:** `CHANGELOG.md` is the only place where a change is written in full. The *Changelogs* section below is generated from it, one collapsed block per version, and must not be edited by hand.
- **Release page:** the GitHub release body is `release-notes/vX.Y.Z.md` — short descriptive headings only — plus one line with the commit, the SHA-256 and the verification status.
- **Making a release:** bump the version (`Cargo.toml` and the six workspace entries of `Cargo.lock`; the window's label follows the package version), update the changelog, the release notes, the download links in this README and run the sync script; push the work branch and wait for the *Build* workflow; then push `release/vX.Y.Z-advanced`. Details and the rules for tags and branches: [`docs/BRANCHES-AND-RELEASES.md`](docs/BRANCHES-AND-RELEASES.md).
- **Known issues and what was never verified on hardware:** [`docs/KNOWN-ISSUES.md`](docs/KNOWN-ISSUES.md).

</details>

## Changelogs

One collapsed block per version, newest first. The blocks are generated from [`CHANGELOG.md`](CHANGELOG.md) by `tools/sync_readme_changelog.py` — edit the changelog, not this section. The GitHub release pages only carry short headings.

<!-- CHANGELOGS:START — generated from CHANGELOG.md by tools/sync_readme_changelog.py; do not edit by hand -->
<details>
<summary><b>v1.1.0</b> — five contributions by fraustiz (AMD GPU temperature, the visualizer follows the output that plays, the OLED at shut-down, Windows HID queries, a battery indicator), seven themes in the place of the classic window</summary>

- **Merged: the five pull requests of [fraustiz](https://github.com/fraustiz)**, as his own commits (GitHub shows them as merged). Each was read line by line and checked against the code; his Go helper was rebuilt here and matched the build of his source; where noted it was extended. His tests, as his commits say: each on Windows 11 with an Arctis Nova Pro Wireless (0x12e0), #1 also on a Ryzen 9 7900X with a Radeon RX 9070 XT.
  - **#1 — AMD GPU temperature.** The System Monitor read the GPU temperature only from NVIDIA's `nvml.dll`, so a Radeon showed `--` unless a sensor app ran. It now also reads the edge sensor of AMD's driver library (`atiadlxx.dll`, the ADL sensor log `ADL2_New_QueryPMLogData_Get`, no administrator rights), loaded from System32 only, once per run, and only when NVML gave no temperature; the first Radeon graphics card, else the integrated GPU's graphics block (`hwmon.rs`, tested: adapter choice, sensor parsing). Considered instead: the vendor-neutral temperature of `D3DKMTQueryAdapterInfo` (WDDM 2.7) — not taken: it could not be tested here and many drivers report 0.
  - **#2 — the visualizer follows the output that plays.** With SteelSeries Sonar the visualizer stayed black: the loopback captured the default output (*Sonar - Gaming*), which stays silent while Sonar plays music on its *Media* output; and every mix format was read as stereo, while Sonar's outputs are 7.1 at 96 kHz. The capture now reads the mix format's channel count (front left and right), appends a packet flagged silent as zeros without reading it, moves to the loudest active output (peak meters) once the captured one has been silent for 1.5 s — looking at most once a second — and compensates with the captured output's own volume (`audio_visualizer_windows.go`; the logic without Windows code in `follow.go`, tested on every platform).
  - **#3 — the OLED at shut-down, restart and log-off.** Windows sends `WM_QUERYENDSESSION` / `WM_ENDSESSION` to every top-level window; GxOled's left them to `DefWindowProc`, so Windows ended GxOled without its *When GxOled closes* action and the last frame stayed on the OLED of a base station that keeps its power. A hidden window on a thread of its own (`session.rs`) asks the main loop to quit and waits at most 4 s for the quit action; a cancelled shut-down changes nothing.
  - **#4 — queries reach the collection that answers on Windows.** Windows opens the base station's two HID collections separately; the info collection refused the queries' report ID and the Nova Pro answers every query on its OLED collection, which was never read — `gxoled-cli probe` panicked, and the app's probe at start and reconnect failed silently, so the headset's state, the batteries and the volume were only known from what the base station sends by itself. Queries now go to the OLED collection when the collections are separate and the replies are read there; unsolicited events still come from the info collection; the Nova Elite keeps its info collection (not tested). `gxoled_lib`, tested with a reply captured from a base station.
  - **#5 — battery indicator.** The headset's battery (top left) and the spare battery in the base station's slot (top right), drawn as and where the base station's own screen draws them — icons read pixel by pixel from macro photos of the stock screen; an odd gauge step is a checkered segment, a headset charging over its cable shows a bolt, nothing for a headset that is off or an empty slot — with one black pixel around each part, over every layer (`DrawDevice::set_overlay`): clocks, media, the visualizer, GIFs, animations, widgets; not while the screen is idle (`gxoled_draw/src/battery.rs`, `gxoled_app/src/battery.rs`, tested against the photos' pixels).
- **Battery indicator, extended:** the modes are **Off** (default), **On change** for **2, 3, 4 or 5 s** (default 5; the pull request had 5 s), **When the headset is low** (2 of 8 steps or less, on its battery), **Always** (high burn-in risk: lit pixels in place). On the *Display* page a card with a hint on each mode and the four times (choosing a time chooses *On change*), in the tray one list of seven entries. The first reports after GxOled starts or the base station comes back are the state, not a change, so the indicator no longer pops up at every start and every USB reconnect; choosing *On change* or a time shows it once as a preview; a base station that goes away forgets the batteries. Both batteries are shown, as on the stock screen: the headset's is the one in use, the slot's the one that charges. While the headset part is up, the connection status icon in the same corner waits. Config: `battery_overlay`, `battery_overlay_secs`.
- **Connection status icon:** with #4 the base station's answer arrives at every start, so the icon shows the real state from the start (before, *Always* and *When disconnected* could show "disconnected" with the headset on until it changed). The state is unknown until that first report after a start or a reconnect — no icon then — and the first report is not a change: *Notify* does not flash the icon at every start.
- **Audio Visualizer — Audio source** (*Media* page, a new card): **Automatic** (default) is #2; **Manual** lists the outputs of the PC — *Windows default output* first, then every active output by its Windows name — and the visualizer listens to the chosen one only and never moves; while it is not connected the default output is captured and the list keeps the choice, marked *not connected*. A new choice restarts a running visualizer. The list is read on a short-lived thread of its own (COM in its own apartment, never on the window's thread) every 3 s while the Media page is on screen, never otherwise (`audio.rs`). The Go helper takes `--audio-output=auto|default|<endpoint ID>` (`output.go`, tested); an ID is matched among the active outputs by `wca.FindRenderDevice`, which reads the ID through the COM call itself, because go-wca's `GetId` reads the string even when the call failed. Cost of #2 for the record: at most one peak meter per output once a second, and only while the captured output is silent. Config: `audio_source`, `audio_output_id`, `audio_output_name` (an implausible ID in a hand-edited file is dropped).
- **The classic settings window was removed:** `settings_window.rs` (1,631 lines), the *Settings window* card (*Modern* / *Classic*), the tray's *Settings window style* menu, `--classic-ui` / `--modern-ui`, the start-up safety net and its marker file `.modern-ui-pending`, the classic ids' tests. What the rest of GxOled still needed from it moved: the message pump, the tray-click hook, links, message boxes and the donation QR code to `shell.rs`; the profile list and profile files to `profile_files.rs` (its tests moved too). A failure of the settings window is still caught: the window is not used again in that session, a message says so once, and the tray keeps working. Settings files of older versions keep working (`ui_style` is ignored). The release workflow checks that the window's sources are there instead of looking for the classic window's markers.
- **Themes** (*General → Theme*, where *Settings window* was): **Dark** (default), **Light**, **OLED Black**, **Arctic**, **Crimson**, **Violet**, **Sand** — a gallery of small pictures of the window in each theme's colours; a click switches at once and is saved (`theme`; `Light` / `Dark` of older files stay). The title bar (dark or light frame, caption colours on Windows 11) and the profile editor's text box follow the theme. Every palette has the same colour roles (`gxoled_ui/src/theme.rs`); a test checks that none is harder to read than Dark and Light (WCAG contrast of text, secondary text, hints and text on the accent), and the render tests draw every page in every theme. The slider's hover halo uses the theme's accent (it was always orange).
- **About → Credits:** a *Contributors* list — fraustiz; also in the README.
- **Clean-up:** code that became dead with the classic window (an information box, two `hide` functions, the dark-or-light palette helper); the three Linux-only dead-code warnings (`SetGoAnimation`, a tray menu's `title`, `approved_allows_start`; Windows uses them); `docs/images/gxoled-advanced-main.png`, the classic window's reference screenshot.
- **README pictures** regenerated: the General page with the theme gallery, the Media page with the audio source, the Display page at the battery indicator, the Media page in the Arctic theme in Turkish with the list of outputs (instead of the Clock page in the light theme), and two OLED pictures of the battery indicator (over a clock, over an animation), also in the slideshow; the animation pictures were kept.
- **Documentation:** `docs/MODERN-UI.md` (one window, the themes), `docs/KNOWN-ISSUES.md` (state of v1.1.0; the classic window's entries removed; audio source, battery indicator, AMD), `docs/WIDGETS.md`, `docs/BRANCHES-AND-RELEASES.md`, `docs/README.md`, `docs/GIF-STUDIO.md`, `docs/BRANDING.md`, the gallery's README, `go_animations/UPSTREAM.md`.
- **Verification status (be precise):** Rust: compiled and unit-tested on Linux (`gxoled_app` 70, `gxoled_draw` 70, `gxoled_lib` 5, `gxoled_studio` 58, `gxoled_ui` 11 + 40 interaction tests — every page in every theme at the default size); the Windows code type-checked on Linux for `x86_64-pc-windows-gnu` and `x86_64-pc-windows-msvc` (warnings denied, with tests and examples) and built as a MinGW release EXE that embeds the new helper. The Windows-only tests — read here line by line, run only in CI for the commit named in the release notes — include the new ones: every theme tile sets its own theme, the list of outputs (the default first, a missing choice kept, the row limit), the audio source in the snapshot, the battery times and their chips, the chosen output restarts the visualizer, and the helper smoke test with all three kinds of `--audio-output`. Go: `gofmt`, `go vet` (Linux and Windows), `go mod tidy -diff`, `go test ./...` and `go test -race ./...` pass on Linux; the Windows helper was built three times (twice with `build-windows.sh`, once from scratch with `-a`) with identical bytes (sha256 `55f7e1a7…`, 4,894,720 bytes). Every page in all seven themes, the new cards in English and Turkish and every README picture were rendered and looked at. **Not verified on a physical PC / base station:** the merged release as a whole — the themes on a real desktop (title-bar colours included), the battery indicator with its times on the OLED, the connection icon after a start, *Automatic* with Sonar or Voicemeeter and *Manual* with real outputs, the end of a session, the HID queries and the AMD temperature in this build. fraustiz verified each of his pull requests on his own PC before the merge.

</details>

<details>
<summary><b>v1.0.0</b> — first stable release: the clock gallery in a new order, new defaults, GIF Studio's trash can by Play / Pause, short credits, a README gallery of every screen</summary>

- **Clock gallery in a new order** (left to right): Digital Standard, Digital Big, Monochrome Bold, Segment, Casio Digital Dial, Analog Round, Analog Square, Modern Round, Modern Square, Clean Digital, Left Calendar, Right Calendar. One list (`ConfigClockStyle::ALL`, `ids::CLOCK_STYLES`) orders the modern window's gallery, the tray's *Clock style* menu (its *Digital* and *Analog* submenus each keep that order) and the classic window's radio buttons (five in the first column, seven in the second; their control ids did not change). New tests pin the order and the names, that every gallery tile selects its own style and that the classic window's ids map back to their styles.
- **Three styles renamed:** *Big Bold* → **Monochrome Bold** (*Monokrom Kalın*), *Modern Analog* → **Modern Round** (*Modern Yuvarlak*), *Split Tech* → **Left Calendar** (*Takvimli Sol*) — in the gallery, the tray, the classic window and *Current setup*. The settings file keeps the old names (`BigBold`, `ModernAnalog`, `SplitTech`), so a saved choice stays selected.
- **New defaults** (for settings nobody has changed; a saved choice stays as it is): *Show media metadata* stays on and the media style is **Centered Studio** (was *Classic text*); Screen Mirror runs at **30 fps** (was 15). 30 captures per second cost about twice the CPU of 15 (the whole screen is copied and dithered twice as often; not measured on Windows here) — 10 and 15 fps stay available.
- **Fix — *Show media* switched itself off.** When Windows' media service (`GlobalSystemMediaTransportControlsSessionManager`) could not be reached while GxOled started — typically at sign-in with *Start with Windows*, before the service is ready — the tray set *Show media* to off and the next save kept it off. The setting is no longer touched: GxOled asks for the service again every 30 s until it answers (`os/windows.rs`); where a system has no media information at all, the tray entry is only greyed out.
- **GIF Studio:** the small red trash can sits in the *Preview* header now, left of *Play* / *Pause*, at the same height (35 px) and with the same rounded corners as the buttons — instead of above the source preview. Same action as before (stop the GIF if it plays, put the sample back, paused, *Cover*).
- **About → Credits** is a short list in small print instead of the paragraph about the projects GxOled grew from: *Inspired by* JerwuQu/ggoled (the base station's protocol), pozitronik/steelclock-go (animations and widgets), 0z-zy/OLED_Customizer (clock, media and monitor designs) and D4rkTT/GGIF-Studio (GIF processing); *Fonts and icons* (Inter, Pixel Operator, DejaVu Sans, Tiny5, DSEG14, Lucide); *Libraries* (SDL3, hidapi, resvg, windows-rs, image, gopsutil, go-wca, go-dsp). The licence card says in one sentence where every component and its licence are listed (`THIRD_PARTY_NOTICES.md`, next to each download). The classic window's About page shows the same list.
- **Fix — *Current setup* (modern window)** showed "—" as the clock style for Segment and the six designs added in v0.8.0; it names every style now. Its *Animation* row also names the System Monitor, the Calculator and the Volume widget while they run (it said "None (clock)"; only the two mirrors were named).
- **README: a gallery of everything GxOled shows.** A slideshow of all 41 OLED screens (12 clocks, 19 animations, 3 media styles, 4 monitor layouts, calculator, volume, the GIF Studio sample) with their names; tables of the same pictures (animations and the volume screen move); the nine pages of the settings window; and a new tour of the window at the top (0.8 MB instead of 4.7 MB). Nothing is drawn by hand or photographed: `gxoled_ui/examples/readme_shots.rs` renders the window pages with the interface code and the OLED screens with the functions that draw the base station's display, the Go helper records its own animations, and `tools/make_readme_images.py` (Rust, Go, Pillow) frames and encodes them into about 6.3 MB of pictures. `docs/images/gallery/README.md` says how to run it.
- **Optimisation review** (memory, CPU, size, CI, repository):
  - While an animation or a widget runs and no settings window is open, the main loop now wakes every 50 ms instead of every 10 ms (about 80 fewer wake-ups a second). Since v0.9.0 the render thread draws those frames itself (`DrawLayer::Live`); the loop only checks that they keep coming. With a window open it stays at 10 ms.
  - Checked and kept: the render thread sends a frame only when it changed (or once a second); the release build uses LTO and is stripped; the Go helper is built with `-s -w`; the Rust crate list is unchanged (140 crates, `THIRD_PARTY_NOTICES.md` checked again).
  - Not done, on purpose: compressing the embedded 4.9 MB Go helper would make the EXE about 3 MB smaller, but an EXE that unpacks another EXE is a classic false-positive pattern for virus scanners — not worth it for a first stable release.
  - CI: the *Build* workflow's old tag-triggered *Publish release* job (MinGW build and Flatpak, no checksums) is removed; `release.yml` is the only workflow that publishes. Every *Build* run since v0.7.0 failed; in the one whose jobs could be read (v0.9.0's `main`) only the Linux *Flatpak build* job failed (exit code 1 after about 2½ minutes, most likely before anything is compiled; its log could not be read from here). GxOled Advanced ships for Windows only, so that job is now `continue-on-error`: it still runs and shows its result, but the run reports the jobs that matter (`docs/KNOWN-ISSUES.md`).
  - Removed `docs/images/f91w_ref_original128.png` (referenced nowhere). The Go helper's `-animation` help text no longer names `clock` (a built-in removed in v0.9.0); the helper was rebuilt (sha256 `c5fd8cee…`, 4,875,776 bytes).
- **Documentation:** `docs/WIDGETS.md` (defaults), `docs/GIF-STUDIO.md` (trash can), `docs/MODERN-UI.md`, `docs/KNOWN-ISSUES.md` (state of v1.0.0, *Show media* no longer switched off, CI), `docs/BRANCHES-AND-RELEASES.md` (current releases), `docs/README.md`, `THIRD_PARTY_NOTICES.md` (the new names of the OLED_Customizer styles).
- **Verification status (be precise):** Rust: compiled and unit-tested on Linux (`gxoled_app` 59, `gxoled_draw` 66, `gxoled_lib` 2, `gxoled_studio` 58, `gxoled_ui` 9 + 40 interaction tests; the new example compiles and made the README pictures); the Windows code type-checked on Linux for `x86_64-pc-windows-gnu` and `x86_64-pc-windows-msvc` (warnings denied, with tests and examples) and built as a MinGW release EXE that embeds the new helper; the Windows MSVC build and its tests — including the Windows-only tests changed here (every gallery tile selects its own style, the 30 fps chip, a new frame rate restarts the mirror) — and the helper smoke test run in CI for the commit named in the release notes. The first release run stopped at that last test, which still changed the frame rate to 30 (now the default, so nothing changed); it changes it to 15 now. Go: `gofmt`, `go vet` (Linux and Windows), `go mod tidy -diff`, `go test ./...` and `go test -race ./...` pass on Linux; the Windows helper was built three times (twice with `build-windows.sh`, once from scratch with `-a`) with identical bytes (sha256 `c5fd8cee…`, 4,875,776 bytes). The changed pages (Clock, GIF Studio, Media, Widgets, About; English and Turkish) and every README picture were rendered and looked at. **Not verified on a physical PC / base station:** everything in v1.0.0 on a real desktop and OLED — the new order in the tray and the classic window, the trash can, the new defaults, *Show media* after a real sign-in, the main loop's pace while an animation runs, the classic window's credits text.

</details>

<details>
<summary><b>v0.9.0</b> — fun animations, Volume widget, CPU temperature from Afterburner and Core Temp, the v0.8.0 feedback fixed</summary>

- **New: ten animations that are just fun to watch** (GxOled's own Go code in the helper, `internal/widget/gxeffects/scenes.go` and `games.go`; they need no data and read nothing from the PC): **Fireworks** (four kinds of bursts — round, ring, willow and double — with streaks while young and twinkling sparks before they die), **Rain** (three depths of drops, gusts of wind, splashes, now and then a lightning bolt), **Aquarium** (three kinds of fish that turn at the glass, rising bubbles, swaying seaweed, a bubbler), **Lava Lamp** (six blobs and the pool at the bottom, merging and parting as metaballs, with a solid outline), **Plasma** (the demo-scene plasma drawn as moving contour lines, which stay crisp on a black-and-white screen where dithered shades shimmer), **3D Wireframe** (cube, octahedron, icosahedron and a tesseract turning in 4D, each zooming in and out; scaled so that the nearest corner stays on the screen) and four games that play themselves: **Snake** (a breadth-first search to the food that never walks into a dead end smaller than its body), **Breakout** (the paddle aims at a different point each time; a cleared wall comes back), **Falling Blocks** (a 10 × 20 well with the seven pieces; the computer places them with a classic height / lines / holes / bumpiness score and clears lines, with the line count and the next piece beside the well) and **Maze** (carved by a depth-first search, then solved step by step). In the Animations list, the tray and as profile types `gx_fireworks`, `gx_rain`, `gx_aquarium`, `gx_lava`, `gx_plasma`, `gx_wireframe`, `gx_snake`, `gx_breakout`, `gx_blocks`, `gx_maze`.
- **Removed from the Animations page:** Segment / Analog / Binary Clock, Matrix + Clock, Fire + Clock, System Dashboard and SteelClock's CPU, Memory, GPU, Disk I/O, Network, Battery, Keyboard Indicators, Volume and Volume Meter screens — "copies" of SteelClock that were not what the page is for. The segment clock is a clock style now (below), the volume a widget. The SteelClock widget types stay in the helper, so imported profiles that use them keep working; a settings file that names a removed animation shows the clock instead of being unreadable (`lenient_animation`, tested).
- **New: Volume widget** (Widgets page, tray) — one screen instead of the two animations: the Windows master volume of the default output device (speaker with one to three waves, the number in segment digits, a bar in ten blocks; hatched with *MUTED* while muted) and a live left / right level meter of what plays (48 dB scale, instant rise, falls at 1.5 scale/s, a peak mark that holds for a second). GxOled's own code (`gxoled_app/src/audio.rs`: `IAudioEndpointVolume`, `IAudioMeterInformation` in the multithreaded apartment of the widget's thread; `gxoled_draw/src/volume.rs`), about 25 frames a second; a change of the default device is followed within a second; read only.
- **Clock styles:**
  - **Big Bold** no longer moves while the seconds run: its digits now sit in fixed cells (a "1" is centred in a full-width cell), so `11:11:11` is exactly as wide as `08:08:08`; and it is drawn in the larger segment size, as big as *Digital Big* (81 × 15 px against Digital Big's 74 × 13).
  - **Right Calendar** shows only the year above its line, right-aligned next to the calendar card as in the original (the month is already in the card).
  - **The "1" of the segment digits** (Clean Digital, Big Bold, Split Tech, Right Calendar, Modern Analog, Modern Square) was a short, slanted stroke. It is now full height with the gap in the middle and the small tapers of DS-Digital's "1", measured from the reference pictures (tested: same rows as the other digits).
  - **New style: Segment** — the segment clock of v0.8.0's Animations page, now on the Clock page, drawn by GxOled (`HexSeg`: SteelClock's hexagonal segments, 23 × 40 px digits). Its colon is two steady squares instead of SteelClock's blinking round dots, which did not match the thin segments; 12-hour mode adds AM / PM (ÖÖ / ÖS) under the colon. It is in the gallery, the classic window and the tray.
  - **Minimal Pill was removed.** A settings file that chose it gets Clean Digital.
- **Media page:** the *Compact Bar* and *Ultra Minimal* styles were removed (settings that chose them get Modern Card); *How it works* is three short points.
- **Fix — dragging the window froze the OLED.** While a window is dragged or sized (and while a tray menu or a dialog is open), Windows runs its own message loop and GxOled's main loop waits; animations and widgets reached the OLED only through that loop, so they stopped until the mouse button was released. The sources now hand their newest frame straight to the render thread (`DrawLayer::Live`, `LiveFrame`), which draws it with the pixel shift as before; and a timer in the modern window's move / size loop keeps its *Live OLED* mirror moving (`Hooks::on_modal_tick`, from the frame the render thread composed). The mirror now prefers the frame the OLED really shows (with the pixel shift) over the source's raw frame.
- **Fix — CPU temperature stayed empty.** It is only ever available from a sensor app, and v0.8.0 knew four of them; with MSI Afterburner (which also brings RTSS, the source of the FPS that worked) or with HWiNFO's free shared memory expired, the value stayed `--`. New sources: **MSI Afterburner** (`MAHMSharedMemory`: CPU temperature — or the hottest of the per-core values —, GPU temperature and load, CPU load, frame rate; under the *Afterburner / RTSS* switch) and **Core Temp** (`CoreTempMappingObjectEx`: the hottest core; Fahrenheit and "distance to TjMax" converted; own switch, on). HWiNFO's CPU temperature is taken by rank (*CPU Package*, *CPU (Tctl/Tdie)*, *Core (Tctl/Tdie)*, *CPU Die (average)*, *CPU (Tdie)*, *CPU (Tctl)*, *Core Max*, the board's *CPU*, *CPU Temperature*) instead of the first of four exact names, and HWiNFO's shared memory is also found when HWiNFO runs without administrator rights (session name). The Widgets page explains where the value comes from. The parsers are tested with constructed memory (normal, Fahrenheit, no-data marker, a count beyond the copy, a dead signature).
- **Fix — the top of *History graphs* was cut off on the OLED.** The *High* pixel shift moves frames up to 4 px; the labels started at row 1. History is laid out inside a 4 px margin now, and so are Meter bars, Compact split, the third column of 3 columns, the Calculator and the Volume screen (a test checks every style with long values).
- **Fix — calculator.** Results longer than the 12 characters of the big line lost their *first* digits (99999999 × 99999999 showed `99800000001`); they are rounded to fit or written like `9.9999998E15`, and a result can be calculated on (the tokenizer reads the exponent; keys cannot type one). Going on from a result uses its exact value (`1 ÷ 3 = × 3 =` → `1`, not `0.99999999`; "=" again too). `2 + =` gives `2` instead of an error; `)` right after an operator or `(` is ignored instead of making a syntax error; typing stops at what the screen can show.
- **GIF Studio:** the *Remove* button of the library card is now a small red trash can above the source preview (same action: stop it if it plays, put the sample GIF back, paused, *Cover*).
- **Clean-up:** the removed styles' code (Minimal Pill, Compact Bar, Ultra Minimal, their icons and the pill media pipeline of the main loop), the 15 removed profiles in both profile folders, v0.8.0's test that pinned them, and the smoke-test names in CI; `go_animations/UPSTREAM.md`, `docs/WIDGETS.md`, `docs/KNOWN-ISSUES.md`, `docs/MODERN-UI.md`, `docs/GIF-STUDIO.md` and `THIRD_PARTY_NOTICES.md` updated.
- **Cost, measured on the build machine (Linux, not the user's PC):** every new animation takes 0.7 – 1.2 ms of CPU per frame (1 – 4 % of one core at its frame rate, like the older effects; Plasma is the dearest at 1.2 ms), 13 MB of memory for the helper; GxOled's own screens take 2 – 33 µs per frame (Volume 12 µs including the meter). The Windows helper grew from 4,739,072 to 4,875,776 bytes.
- **Verification status (be precise):** Rust: compiled and unit-tested on Linux (`gxoled_app` 57, `gxoled_draw` 66, `gxoled_lib` 2, `gxoled_studio` 58, `gxoled_ui` 9 + 40 interaction tests); the Windows code type-checked on Linux (`x86_64-pc-windows-gnu`, warnings denied, with and without tests); the Windows MSVC build, its tests and the helper smoke test of every built-in animation run in CI for the commit named in the release notes. Go: `gofmt`, `go vet` (Linux and Windows), `go mod tidy -diff` and `go test ./...` pass on Linux (new tests: every effect at four sizes including 1 × 1, movement, the snake stays whole and grows, Breakout's brick count and ball, Falling Blocks clears lines and keeps pieces in the well, the maze is perfect and its path goes through no wall, the wireframe stays on the screen); the Windows helper was built twice with identical bytes (sha256 `c850fab5…`, 4,875,776 bytes). The new animations, clock styles, the Volume, Monitor and Calculator screens and the changed settings pages were rendered and looked at. **Not verified on a physical PC / base station:** everything new or fixed in v0.9.0 on the real OLED and with real software — the animations on the panel, the Segment style, the Volume widget with real audio devices, MSI Afterburner and Core Temp on a real PC, the OLED and mirror while the window is dragged, the red trash button.

</details>

<details>
<summary><b>v0.8.0</b> — OLED_Customizer clocks and media screens, System Monitor, Calculator, 24 animations, profiles that work</summary>

- **New: six clock designs after OLED_Customizer** (`widget_01`, `03`, `04`, `23`, `32`, `34`; MIT, 0z-zy), recreated from its Rust code with the same layout, calendar and type sizes, without the battery icon: **Clean Digital**, **Big Bold**, **Split Tech** (calendar on the left), **Right Calendar**, **Modern Analog** (round dial with date) and its square twin **Modern Square**, and **Minimal Pill**, whose thin bottom bar is the **progress of the playing video or song** (YouTube, Netflix, Spotify … — whatever reports to Windows' media session; empty when nothing plays). Turkish day and month names (ÇAR, ŞUB, NİS …) and ÖÖ / ÖS, with their accents. OLED_Customizer's fonts (DS-Digital, Verdana Bold, Munro) are not freely redistributable, so the digits are GxOled's own seven-segment drawing (with DS-Digital's narrow "1") and the text uses DejaVu Sans Bold at Verdana's pixel sizes (11 and 9 px), Tiny5 and DSEG14, rendered once into glyph tables (`tools/make_oled_fonts.py`); the text was placed by comparing every design pixel row by pixel row with OLED_Customizer's own preview picture (rows match; widths differ by a pixel or two). In 12-hour mode every design shows AM / PM (Clean Digital too, although the original does so only without seconds). The designs are in the modern window's gallery, the classic window and the tray (12 clock styles).
- **Fix — clock gallery thumbnails.** The small pictures are now rendered by the same code as the OLED (at 10:08:42 on a fixed date). *Casio Digital Dial*'s thumbnail was a hand-made drawing that did not look like the device at all.
- **New: four media styles** (Media page), after OLED_Customizer's `widget_49`, `52`, `53` and `98`: **Modern Card**, **Compact Bar**, **Centered Studio**, **Ultra Minimal**, next to **Classic** (title and artist, as before). They show the title (scrolling like the original: 10 px/s, 2 s pause at each end), the artist and the time played / length depending on the style, and a progress bar that moves on its own between the player's reports (position, length and playback rate from `GlobalSystemMediaTransportControls`; on Linux from MPRIS). Video apps and browsers get a play symbol, music players a note. A player without a position shows an empty bar; VLC 3 reports nothing to Windows.
- **New: System Monitor widget** (Widgets page and tray), after OLED_Customizer's `widget_107`, `152`, `153` and SteelClock's graphs: **3 columns**, **meter bars**, **compact split** and **history** (two minutes of CPU and GPU load), updated every second.
  - GxOled's own readings, no rights or extra programs needed: CPU load, memory, GPU load of any vendor (Windows' *GPU Engine* counters) and, on NVIDIA, GPU load and temperature from the driver's `nvml.dll` (loaded from System32 only).
  - From sensor apps that already run, each with its own switch (all on): **RivaTuner Statistics Server** (frame rate of the game in front, from `RTSSSharedMemoryV2`), **HWiNFO** (`HWiNFO_SENS_SM2`, *Shared Memory Support*), **AIDA64** (`AIDA64_SensorValues`, *External Applications*), **LibreHardwareMonitor / OpenHardwareMonitor** (their web server's `data.json`, only ever on `127.0.0.1:8085`). They fill what GxOled cannot measure — CPU temperature above all. Shared memory is copied read-only, only from committed readable pages, and bounded by the size Windows reports (RTSS: by its own header); the parsers are plain-byte code with tests for short, damaged and hostile data. The frame rate is that of the program in front (RTSS also measures browsers). **CPUID HWMonitor** has no interface for other programs and is not supported. A value nobody provides — or NaN — shows `--`. Memory is in GB of 1024³ bytes, as in the original.
- **New: Calculator widget** (`widget_192`): expression and result on the OLED, `+ − × ÷`, parentheses, decimal point (comma in Turkish), precedence, a bounded parser (no `eval`, depth 64). Input: the page's keypad; the keyboard while the Widgets page is open (Enter is `=`); while it runs and the option is on (default), the **numeric keypad from any app** — a low-level keyboard hook that exists only then, takes only the keypad keys (not with Alt, Ctrl or Win, so Alt codes, zoom and the Magnifier keep working; not keys other programs send) and leaves every other key alone; **Ctrl+Insert** to start and stop it from anywhere (off by default; if another program owns it, GxOled says so and switches the option off).
- **New: animation engine — 24 built-in animations and profiles from SteelClock that work.**
  - The Go helper now runs SteelClock's **clock, cpu, memory, disk, network, gpu, fps, battery, keyboard, keyboard_layout, volume and volume_meter** widgets (upstream `bcdee39`; `gopsutil` and `wmi` added; Windows libraries loaded from System32 only; no network code; read-only — the disk counters are GxOled's own query per drive, because gopsutil's disk package writes a system setting to the registry when it loads). As in SteelClock, these widgets are updated on their own schedule (`update_interval`) and a failed reading keeps the last picture instead of stopping the animation; values that cost memory or time are capped, and four **GxOled effects**: **Fire**, **Snowfall** (settles and melts), **Pong** (two computer players) and **Bounce** (a text box that bounces like a DVD logo).
  - Built-ins: the five SteelClock animations, the four effects, Segment / Analog / Binary Clock, Matrix + Clock, Fire + Clock, a System Dashboard and SteelClock's own 128 × 64 profiles for CPU, Memory, GPU, Disk I/O, Network, Battery, Keyboard Indicators, Volume and Volume Meter — in the Animations list and the classic window; the effects and the two combinations also in the tray.
  - A profile may hold **up to 8 layered widgets of 21 types**, any of them first, and **any display size** from 1 × 1 to 512 × 512: profiles made for other SteelSeries screens (128 × 40 keyboards …) are centred, larger ones scaled down.
  - **Import is lenient**: widgets GxOled does not run (weather, Telegram, Spotify, `hwmon`, clipboard …) are taken out and named, so the rest of the profile works. The editor stays strict; the helper checks everything again (font names only, sizes, rate, 64 KiB).
  - `config_name` is the profile's name in GxOled's lists (SteelClock's key).
- **Fix — "+ New" in *Manage profiles*** opened a copy named after the last animation. It now opens a clean profile called **New Profile** (a segment clock) until you rename it. **The editor has a name field**: rename while editing; saving renames the file's `config_name` without reformatting your JSON. Editing a built-in under a new name or with another first widget saves a custom copy instead of overwriting the default.
- **New: GIF Studio *Remove* button.** A small button next to the file name unloads your GIF (it stops if it plays on the OLED) and puts the sample "space cat" GIF back, with *Cover* and the preview paused, as on the first start.
- **Checked from three sides before the release** (three independent reviews of the app's Windows code, of the designs against the original's pixels, and of the Go helper; every finding verified, then fixed or listed): besides the points above, saving a preset in the classic editor no longer creates a new file each time, renaming a profile copes with odd `config_name` values, stopping a widget never waits for a hung sensor driver, a player's odd timeline values cannot crash the main loop, Enter presses the focused button on the Widgets page, oversize profiles fill the screen exactly, and Windows device names (`CON`, `COM1` …) are refused as font names.
- **Documentation:** `docs/WIDGETS.md` (sensor-app setup, calculator keys, media styles, profile rules with a tested example), `docs/KNOWN-ISSUES.md` (v0.8.0 limits), `go_animations/UPSTREAM.md`, `THIRD_PARTY_NOTICES.md` (DejaVu: Bitstream Vera and Arev licences; Tiny5 and DSEG14 under the OFL; OLED_Customizer MIT; gopsutil BSD-3-Clause; wmi MIT).
- **Not in this release:** OLED_Customizer's `widget_89` (Spectrum Ticker); HWMonitor (no interface); Lottie JSON animations (vector animations, not SteelClock profiles — convert to a GIF for GIF Studio); new effects without a new build.
- **Verification status (be precise):** Rust: compiled and unit-tested on Linux (`gxoled_app` 53, `gxoled_draw` 55, `gxoled_lib` 2, `gxoled_studio` 58, `gxoled_ui` 9 + 40 interaction tests); the Windows code type-checked on Linux (`x86_64-pc-windows-gnu`, warnings denied, with and without tests) and the whole Windows GNU release build linked on Linux; the Windows MSVC build, its tests and the helper smoke test of every built-in animation run in CI for the commit named in the release notes. Go: `gofmt`, `go vet` (Linux and Windows), `go mod tidy -diff` and `go test ./...` pass on Linux, the renderer tests also with the race detector; the Windows helper was built twice with identical bytes (sha256 `b60f691a…`, 4,739,072 bytes) and no longer contains gopsutil's registry write (its key and value names are absent from the exe). All 61 example profiles of SteelClock (128 × 40, 128 × 64 and its `steelclock.json`) were imported: 35 import and render frames in the helper (on Linux), 26 consist only of widgets that need the internet, another program or a capture page and are refused with the reason. The six clocks, four media styles, three monitor screens and the calculator were compared pixel row by row with OLED_Customizer's `preview_sheet.png`; the settings pages were rendered and looked at (Turkish and English). Three independent reviews (app on Windows, designs, Go helper) were done and their findings fixed or listed in `docs/KNOWN-ISSUES.md`. The owner reported that v0.7.0's screen and webcam mirrors work on a real PC. **Not verified on a physical PC / base station:** everything new in v0.8.0 on the real OLED — the clock designs, the media styles with real players (YouTube, Netflix, Spotify, VLC), the System Monitor with HWiNFO, AIDA64, LibreHardwareMonitor, RTSS and NVML, the GPU counters on AMD / Intel, the calculator's keypad hook and Ctrl+Insert, the new animations and presets on Windows (disk, GPU, volume readers), the profile name field and GIF Studio's *Remove* button on a real desktop.

</details>

<details>
<summary><b>v0.7.0</b> — Widgets page (Screen Mirror, Webcam Mirror), Audio Visualizer, Hacker Code, sample GIF, Start with Windows fix</summary>

- **New: Widgets page.** An eighth page in the modern settings window (*Widgets* / *Eklentiler*, between *Media* and *About*) for everything that is neither a clock, an animation nor a GIF. It starts with two mirrors and keeps a place for the system monitors planned next (CPU, GPU, memory, network, disk I/O). A widget owns the OLED like a Go animation or a playing GIF: starting one stops the others, choosing a clock style, an animation or a GIF stops the widget, and the screensaver (idle) releases it. The tray has the same choice (*Widgets: Off / Clock, Screen Mirror, Webcam Mirror*).
  - **Screen Mirror** is SteelClock's `screen_mirror` widget, unchanged, run by the embedded Go helper: it captures the primary display (or all displays side by side), scales it to 128 × 64 (*Fit*, *Fill*, *Stretch*) and converts it to black and white (*Floyd–Steinberg*, *Ordered*, *None*) at 10, 15 or 30 captures per second. GxOled builds the profile from these choices and hands it to the helper on its standard input; a change of setting restarts the mirror with the new profile.
  - **Webcam Mirror** is new (GxOled's own code, `gxoled_app/src/webcam.rs`): it reads a webcam with Media Foundation (any format the camera delivers is converted to RGB32 by Windows), and each picture goes through the GIF Studio pipeline (fit / fill / stretch, auto levels, *Floyd–Steinberg*, *Atkinson*, *Ordered* or *Threshold*, mirror image) at 15 pictures per second. Camera 1, 2 or 3 in Windows' order. The camera is opened only while the widget runs (Windows shows its camera light) and is released when it stops, when another source takes the OLED, when the screen goes idle and when GxOled quits; nothing is stored or sent anywhere. Webcam Mirror is **never restored** when GxOled starts (for example at sign-in): it always needs a click. A camera format change during capture is followed, and every buffer read is bounded. No camera: one explanation, back to the clock. A camera that hangs cannot freeze the settings window (start and stop wait at most 1.5 s / 2 s).
- **New: Audio Visualizer on the Media page** (on by default). SteelClock's `audio_visualizer` widget with SteelClock's own 128 × 64 profile, unchanged: 32 spectrum bars of the sound that plays (WASAPI loopback of the default output device, FFT, logarithmic scale, peak hold). It shows **while media plays** — the same trigger as *Show media metadata* (the Windows media session reports *playing*) — and the clock returns when playback stops. With *Show media metadata* also on, a new track first shows its title and artist for 5 seconds, then the visualizer. Without an output device the widget draws "NO AUDIO" instead of stopping. A visualizer that keeps failing is switched off until the next start, with one explanation, and title / artist are shown instead. Tray: *Audio visualizer while media plays*.
- **New: Hacker Code animation.** SteelClock's `hacker_code` widget (procedurally generated C code typed on the screen, 5 × 7 font, blinking cursor) with SteelClock's 128 × 64 profile: in the Animations list (*Hacker Code — Default*), the tray (*Hacker Code*), the profile editor (Reset gives its template) and as a custom profile type.
- **New: sample GIF in GIF Studio.** A 256 × 256, 72-frame "space cat" GIF comes with GxOled. When no GIF of yours is set, it is put in GIF Studio with the picture set to *Cover*; the previews play as before. On the **very first start**, and when GxOled starts again after **7 days or more** without running, the GIF (the sample or yours) plays on the OLED by itself — unless an animation or a widget was chosen, which is never overruled. Every other start keeps the screen as you left it. GxOled remembers when it last ran (refreshed every hour while it runs). The file is copied to `%APPDATA%\GxOled\samples\`.
- **Fix — "Start with Windows" could not be switched off.** Several faults together:
  - Clicks on the switch made while GxOled was still waiting for the base station (typically right after Windows started it at sign-in) were queued until the base station appeared, so the switch did not react — and several clicks were replayed later, which could switch the entry back on. The setting now changes at once, base station or not.
  - GxOled looked only at the `Run` entry. An entry disabled in Task Manager (`…\Explorer\StartupApproved\Run`) was shown as "on", and switching it on again in GxOled changed nothing. The switch now shows what Windows will really do (the `Run` value exists **and** Task Manager allows it). Switching on removes Task Manager's "disabled" mark; switching off removes the `Run` value and that mark (and the upstream-branded app's entry, which earlier versions migrated back on every start when it could not be removed).
  - Every change is read back from the registry and the switch shows the result, not the click — in the tray, the modern window and the classic window (its checkbox is reset to the real state); an error is shown in both windows (the settings window used to swallow it). A StartupApproved key that cannot be read counts as "no mark". Opening the settings window reads the state again, so a change made in Task Manager meanwhile is shown. A `REG_EXPAND_SZ` entry is read as "on".
- **Changed: About.** The repository owner is now **Bocha-Boston** (About page, footer chip, classic window, GitHub button, links in the documentation and the social-preview picture).
- **Go helper (renderer) rebuilt from its source.**
  - The hard-coded switch of four effects is replaced by the upstream widget registry: every widget package registers its type; the helper looks a profile's types up there. Seven built-in names: `matrix`, `hyperspace`, `starwars`, `life`, `hacker`, `visualizer`, `screenmirror`.
  - A profile may layer **up to 8 widgets** with position, z-order, clipping and transparent backgrounds (`style.background = -1`), as SteelClock composites them; widgets larger than 512 px or out of range are refused. A single widget of the first four effects takes exactly the path it took before, so their frames are unchanged.
  - The types that read the screen or the sound run **only** under their own name (`screenmirror`, `visualizer`): an imported animation profile that lists `screen_mirror` or `audio_visualizer` is refused by GxOled's validator and again by the helper.
  - New `--profile-stdin` (profile JSON on standard input, at most 64 KiB, like `--profile-file`).
  - The helper never reaches the network: SteelClock's font code would download a TTF font for an unknown font name; that download is disabled (`internal/bitmap/font.go`, tested). A profile's `text.font` must be a font **name** (a bitmap font or a Windows font), never a path: a UNC path such as `\\host\share\x.ttf` would have made Windows connect to another computer. GxOled's validator and the helper both refuse paths.
  - Built reproducibly (`go_animations/build-windows.sh`, Go 1.24.7, `-trimpath -buildvcs=false -ldflags="-s -w -buildid="`). CI on Linux rebuilds it and fails if the committed `gxoled-animations.exe` is not byte-identical to the build of the committed source; the Windows CI job rebuilds it on Windows and reports whether the bytes match; the release workflow builds it from the tagged source and embeds that build. This closes the known issue "the embedded helper is a v0.6.1-era build, not provably identical to its source".
  - New third-party Go modules (licences in `THIRD_PARTY_NOTICES.md`): go-ole and go-wca (MIT, Windows Core Audio), go-dsp (ISC, FFT), golang.org/x/image, x/sys and x/text (BSD-3-Clause).
- **CI.** The *Go animation helper* job installs Go 1.24.7, checks `gofmt`, runs `go vet` for Linux and Windows and the tests, and checks the reproducible build. The Windows job rebuilds the helper on Windows (the comparison is reported) and runs it: Hacker Code, Matrix and the visualizer must each produce exactly five 1024-byte frames on a machine without a sound device; the screen mirror is tried and reported. New Windows unit tests run the embedded helper and exercise the start-up entry on scratch registry keys (never the real ones).
- **Fix — a source that hangs.** A frame source that stays alive but sends no frame for 10 seconds (a hung camera driver, a stuck helper) is treated as stopped: restarted, and after three tries GxOled goes back to the clock with one explanation (the OLED used to stay blank).
- **Under the hood:** `gxoled_app` has `sources` (one frame source at a time — Go helper or webcam — chosen from the settings by `sources::desired`, restarted when its settings change), `widgets` (settings, the screen-mirror profile, the webcam → GIF Studio mapping), `webcam` and `startup` (the registry code, moved out of `main.rs`); `go_bridge` decodes frames in one tested place (`decode_frame`, 128 × 64, row-major, MSB first — the helper's IPC format, not the device's HID packets). `gxoled_ui` has `Page::Widgets`, the ids of the new controls and six Lucide icons (webcam, audio-lines, activity, screen-share, memory-stick, network). New tests: renderer validation, layering, bit order and Hacker Code (Go); widget settings, the screen-mirror profile, the source choice, the welcome GIF, Task Manager's marks, the frame decoder and the profile validator (Rust); Windows-only tests run the real registry code on scratch keys; the UI renders all eight pages in every variant.
- **Not done (the "extensible profile & plugin" brief):** third-party plugin packages that run new code without rebuilding GxOled, data providers (CPU / GPU / … monitors) and a profile / plugin manager are not part of this release; see `docs/WIDGETS.md`.
- **Verification status (be precise):** Go: `gofmt`, `go vet` (Linux, Windows) and `go test ./...` pass on Linux; the Windows helper was cross-built twice with identical bytes. Rust: compiled and unit-tested on Linux (`gxoled_app` 39, `gxoled_draw` 26, `gxoled_lib` 2, `gxoled_studio` 58, `gxoled_ui` 9 + 39 interaction tests); the Windows code type-checked on Linux (`x86_64-pc-windows-gnu`, warnings denied); the Windows MSVC build, its tests (helper runs, registry tests) and the helper smoke test run in CI for the commit named in the release notes. The new pages were rendered and looked at (English and Turkish). **Not verified on a physical PC / base station:** the visualizer with real music, the screen mirror and the webcam on a real desktop and camera (including how long a camera takes to open), the welcome GIF on a first start, and the Start with Windows switch through a real sign-in.

</details>

<details>
<summary><b>v0.6.2</b> — new logo and icons, GIFs and animations at their real speed, burn-in mode fix, deep bug audit</summary>

- **New: logo and icons.** One mark for everything: a pixel "Gx" on the OLED's own dot grid, on a rounded tile, drawn from the owner's two designs. The **black** tile is the running application. The **red** tile is the tray icon while **no base station (DAC) is connected** — a reminder that the OLED panel is not being driven; the tray tooltip says the same in words (*GxOled - no base station (DAC) connected* / *GxOled - DAC / baz istasyonu bağlı değil*). Where it is used: the file icon of the EXE (nine sizes, 16 – 256 px), the tray, **both settings windows** (the classic window and the classic profile editor had no icon of their own until now), the sidebar and footer of the modern window, and the Flatpak (installed as its scalable SVG icon). Every size is drawn on whole pixels, so the dots stay sharp at 16 and 32 px. Sources: `assets/branding/gxoled-icon.svg` and `gxoled-icon-disconnected.svg`; `tools/make_branding.py` re-creates every icon, the ICO, the README banner and the social-preview picture; PNG exports in `docs/images/logo/`; notes in `docs/BRANDING.md`.
- **Changed: documentation and release notes.** The GitHub release page carries only short, descriptive headings (`release-notes/v0.6.2.md`); every detail lives here and, one collapsible block per version, under *Changelogs* in the README. The README was redesigned (banner with logo and name, main picture, 3 × 3 gallery, Changelogs); `tools/sync_readme_changelog.py` builds that section from this file and CI fails when the two differ. Documentation that contradicted the code was corrected (see *Documentation* below).
- **Fix — GIFs and animations played too slowly on the OLED.** The next frame was scheduled `delay` after the render tick that noticed the previous one, not after the previous frame was due. The render loop ticks every 33 ms, so every delay was rounded up to whole ticks: a 40 ms frame (25 fps) lasted 67 ms, a 50 ms frame 67 ms, and a 100 ms frame 133 ms. The GIF Studio previews and the exported file were right, so the OLED ran visibly slower than the preview. Frames are now counted from their due time; after a stall (the volume screen, a USB hiccup) the schedule restarts from "now", so there is still at most one frame per tick and no burst of catch-up frames. Changes in 10 s according to a tick-by-tick model of the render loop (unit-tested): 40 ms frames 150 → 249 (ideal 250), 50 ms frames 150 → 199 (ideal 200), 100 ms frames 75 → 99 (ideal 100). Frames shorter than a tick (10 ms) still show one per tick. Applies to the OLED, to the mirror in the settings window and to the device-free preview.
- **Fix — "No overlapping Pixels" did not move the big clocks.** The mode needs a position 12 px clear of the previous clock. The round and square analog clock (54 px) and **Digital Big** are too large to find one from a clock that stands in the middle — which is where the clock is when the mode is switched on or the clock style changes — so the search returned "no offset" and the clock stayed in the middle **every minute for ever**: no burn-in protection at all for those styles. It now takes the position furthest from the previous clock (the analog clock then alternates between the two edges) and from the second minute on has the full gap again. The standard digital clock, which has the room, behaves as before. New tests use the real sizes of the bundled font (52 × 10, 78 × 15, 105 × 18 px) and fail without the fix.
- **Fix — the Go animation helper is supervised.** A helper that stopped by itself (a profile it rejects, a crash, a virus scanner) was never noticed: the OLED stayed blank, no clock came back, and the main loop kept waking every 10 ms. GxOled now sees the stop, keeps the helper's first error line and starts it again (at most every 2 s). After three quick stops in a row — a run of 10 s or more counts as healthy — it returns to the clock with one explanation (English / Türkçe) that shows the helper's error line and points at the custom profile. A start that fails for a moment (a virus scanner holding the freshly written helper) is counted the same way instead of discarding the chosen animation at once.
- **Fix — events were lost while waiting for the base station.** Tray clicks that arrived before the first connection (autostart before the DAC enumerates) were dropped although the tray had already flipped its check mark: the menu and the settings disagreed and nothing was saved. They are now replayed in order once the device is there. Related corrections in the main loop: starting a GIF loads its frames first and only then touches the running layer (a missing file no longer stops a running Go animation); a stopped GIF does not replay stale frames or ignore sliders moved in the meantime; the GIF re-render swaps the layer in one step; choosing a Go profile unchecks *Start / Stop GIF* in the tray (it used to need two clicks); a GIF that was playing when the screen went idle is resumed when you return (it used to stay stopped); the decoded GIF is released while no base station is connected.
- **Fix — status icons.** One rule for the headset connected / disconnected icon in every place that draws it: no icon on the full-screen Casio clock and none over a GIF or Go animation. Switching to Casio or starting an animation removes an icon that was already there.
- **Fix — settings file.** A file that cannot be read (a typo in a hand edit, a half-written file) is copied to `config.toml.bad` before fresh settings replace it; it used to be overwritten without a trace. The settings of the upstream-branded app are migrated **only on the very first launch** (when there is no settings file at all), no longer whenever the file was unreadable. Out-of-range numbers in the GIF Studio part (`threshold = 300`, `rotate = -90`, `min_frame_ms = 5000`, negative trim values) are repaired instead of rejecting the whole file and silently resetting every setting; the minimum-frame-time range is now the slider's range (10 – 200 ms).
- **Fix — Windows start-up entry.** *Start with Windows* stayed "on" after an update or a move although the entry pointed at a deleted copy (release files carry the version in their name). An entry whose program no longer exists is repointed to the running copy; an entry that points at another copy that still exists is left alone. `--modern-ui` is no longer overruled by the marker of a failed earlier start.
- **Fix — windows.** A **minimised** settings window no longer counts as visible: the live mirror, the GIF Studio previews and the 10 ms loop stop and the pixel buffers are released (v0.6.1 claimed this for hidden windows, but a minimised window is still "visible" to Windows); restoring a minimised classic window works; holding Enter / Space / Escape acts once instead of repeating (a held key on *Delete profile* removed one profile per repeat); the profile editor's text box keeps its I-beam cursor; choosing the already active window style no longer hides and re-opens the window, and after a failure of the modern window the classic one no longer opens next to a frozen modern one; the list of profiles is re-scrolled when it shrinks (deleting the last custom profile used to hide the first row); the modern header shows the **connection state** (the dot turns grey when the base station is unplugged) and the **real model name** (Wired, Xbox, White, Elite — it always said *Nova Pro Wireless* before); the Turkish header keeps its capitals (*STEELSERIES BASE STATION KONTROL MERKEZİ*, not *STEELSERİES BASE STATİON*); characters XML does not allow (for example in a file name) can no longer blank the whole window; "1 frames" became "1 frame".
- **Fix — texts and links.** The *GitHub* button of the About page opened the old v0.4.0 repository; it opens this project now. The tray no longer says "Show media alongside clock" (media replaces the clock, as both windows say) and the Turkish tray translates its sub-menu entries. *Screensaver when idle* said "dim and animate" but blanks the display after a minute without input; the caption now says that. The About page no longer lists MPL-2.0 for `resvg` (it is Apache-2.0 OR MIT). OLED text: **ş Ş ğ Ğ İ** are not in the bundled pixel font and were drawn as empty boxes in a media title such as "Şarkı" or "İstanbul"; they are now drawn as s S g G I (a custom font that has them keeps them).
- **Fix — quit.** Changes made in the last moments (the same pass as the *Quit* click, a slider still being applied) are saved; the tray icon is removed at once instead of lingering until the mouse passes over it; quitting with the base station unplugged no longer panics.
- **Fix — GIF Studio projects.** A `.gxgif.json` whose picture is on a network share (`\\host\share\x.gif`, `//host/share/…`) or a device path is refused with an explanation: opening it would make Windows try to sign in to that computer. Drive letters, mapped network drives and the long local form `\\?\C:\…` still work. The error message now includes its cause.
- **Build and release.**
  - `release.yml`: the version/branch guard applies to every trigger (a manual run from `main` can no longer publish); an existing **tag** (not only an existing release) stops the run, because deleting a release leaves its tag behind and `gh release create` would silently attach new binaries to the old commit; the release notes come from `release-notes/v<version>.md` plus one line (commit, SHA-256); the asset is named `GxOled.Advanced.v<version>.exe` (the name GitHub serves) and `SHA256SUMS.txt` has Unix line endings, so `sha256sum -c SHA256SUMS.txt` works next to the download; the checkout no longer keeps the write token in `.git/config` while dependency build scripts run.
  - `build.yml`: new job *Go animation helper* (`go vet`, `go test`, the two copies of the built-in profiles must be identical) — until now the Go code and the shipped helper were never built or tested in CI; the README *Changelogs* block must match this file.
  - The `image` crate is built without its default features: the AVIF encoder (`rav1e`, `ravif`) and a yanked crate it pulled in (`core2`) are no longer compiled into the Windows executable; the CLI still opens BMP, DDS, EXR, Farbfeld, GIF, HDR, ICO, JPEG, PNG, PNM, QOI, TGA, TIFF and WebP. The unused `anyhow` dependency of the CLI was removed.
  - `Validate-Windows.ps1` (and the test commands in the README and the Turkish build guide) now test `gxoled_studio` and `gxoled_ui` as CI does; the udev rules cover all six supported base station product IDs (`225d` and `2244` were missing); `.gitignore` no longer hides the embedded `go_animations/gxoled-animations.exe`.
- **Documentation.** `THIRD_PARTY_NOTICES.md` was rewritten from the real dependency list of the Windows build (140 crates by licence), the Inter files are described as the subsets they are (they were called "unmodified"), the missing entries (Go runtime BSD-3-Clause, Pixel Operator CC0, SDL, hidapi, the MPL-2.0 crate `option-ext`) were added and the licence texts that have to travel with a binary are reproduced inside the file that ships next to the EXE. `docs/MODERN-UI.md`, `docs/BRANCHES-AND-RELEASES.md`, `docs/GIF-STUDIO.md`, `docs/README.md`, the Turkish build guide and the README no longer describe GIF Studio as a future idea, no longer link a deleted release, no longer claim CI steps that do not exist, and agree on which releases are kept. New: `docs/BRANDING.md` and `docs/KNOWN-ISSUES.md`.
- **Known issues.** The audit found more than was fixed here; what remains is listed, with where to look, in `docs/KNOWN-ISSUES.md` — among others: the Go helper still crashes or hangs on some hand-edited profiles with extreme values (it is now noticed and switched off, but the profile validator does not check those ranges and the embedded helper is the build of v0.6.1); the classic window is not DPI-aware; GIF Studio's down-sampling of very large sources aliases thin lines; Casio 12-hour mode has no AM/PM marker.
- **Under the hood:** `gxoled_draw` schedules animation frames with `next_due`; `gxoled_lib` has one list of supported product IDs (`SUPPORTED_PRODUCT_IDS`) and `product_name`; `gxoled_app` has `clock_offset_in` (the clock placement search without a device), `clearest_of_previous`, `effective_status_notify` and a supervised `Runner` (`is_alive`, `diagnostic`); `gxoled_ui` has `logo_mark`. New unit tests: clock placement (7) and status icons (2), config-file and start-up-entry handling in `gxoled_app`; frame cadence and the glyph fallback in `gxoled_draw`; clamping of hand-edited numbers and project paths in `gxoled_studio`; product names in `gxoled_lib`; list scrolling and XML escaping in `gxoled_ui`.
- **Verification status (be precise):** compiled and unit-tested on Linux (`gxoled_app` 31, `gxoled_draw` 26, `gxoled_lib` 2, `gxoled_studio` 58, `gxoled_ui` 9 + 39 interaction tests), the Windows-only code (`cfg(windows)`) type-checked on Linux, and the Windows MSVC build and tests run in CI for the commit named in the release notes. The frame-rate figures come from the unit-tested model of the render loop, not from a measurement on a base station. **Not verified on a physical PC / base station:** how the new icons look in the tray, task bar, title bars and the Explorer (including 125 – 200 % scaling), the red tray icon and tooltip when the DAC is unplugged, GIF and animation speed on the real OLED, the supervised Go helper with a bad profile, the *Start with Windows* repair, the minimised-window behaviour, and the clock movement of the two fixed styles on the real panel.

</details>

<details>
<summary><b>v0.6.1</b> — GIF Studio preview play / pause, lower resource use while idle</summary>

- **New: play / pause button on the GIF Studio preview.** The *Preview* card has a small button in its header (same style as the other secondary buttons, icon + caption *Pause* / *Play*, *Duraklat* / *Oynat*). A GIF that is opened plays by itself in both previews (source and OLED result). The button freezes and resumes the **previews only**: *Start / Stop GIF* (what the base station and the *Live OLED* mirror show) is unchanged and independent.
- **Fix — the preview no longer runs when nobody looks at it.** Closing the settings window or selecting another page stops the preview clock and nothing is rendered for it (previously the editor previews were advanced every 40 ms even while the window was hidden). Coming back continues from the same frame; a pause pressed by the user stays a pause; opening another GIF starts it from the beginning, playing.
- **Lower resource use while the application sits in the tray** (no feature removed; the OLED output is bit-for-bit the same):
  - The main loop wakes every 50 ms (and exactly at each full second, for the OLED clock) instead of 100 times a second; it keeps the 10 ms rhythm while a settings window is open, a Go animation is running or a GIF re-render is pending.
  - The live-OLED mirror and the editor previews are computed only while a settings window is on screen.
  - When the modern window is hidden, its pixel buffers are freed (measured on Linux: 5.6 MiB in `Ui` + 2.6 MiB host copy at 1015 × 682, 12.2 + 5.9 MiB at 150 % DPI, 21.4 + 10.6 MiB at 200 %) and rebuilt in 13–20 ms when it is shown again.
  - A decoded GIF (about 40 MiB for 60 frames of 480 × 360, 88 MiB for 100 frames of 480 × 480) is dropped 10 s after its last use instead of 30 s, and as soon as the settings window goes away unless a re-render is still due. The frames that play on the OLED are separate and tiny (1 kB each); playback is not affected.
  - Windows: the working set is trimmed 5 s after start and after a settings window closes or a GIF is dropped, so Task Manager shows what the process actually needs while idle. This is *not* a reduction of allocated memory: pages that are touched again are faulted back in.
  - The OLED clock bitmap is drawn once per second instead of once per frame (30 ×); the editor's playback plan is computed once per settings change; the source thumbnail no longer copies the whole frame for every preview step (−0.65 MiB of allocation per step); the render thread's frame pacing uses the native sleep, which spins less on Windows.
- **Deliberately unchanged:** the 30 fps OLED render thread, the 480 px working size of GIFs (smaller would change the output), the SDL timer resolution, the per-second media polling and the Go renderer process (counted separately in Task Manager).
- **Verification status (be precise):** compiled and unit-tested on Linux, and the Windows-only code type-checked on Linux; the Windows MSVC build and tests run in CI for the commit. The figures above are measured on Linux with a counting allocator (heap bytes, not Task Manager numbers). **Not measured on Windows or on a physical PC / base station:** the real "Memory" figure in the Task Manager before and after, CPU usage, and the look and position of the new button on a real desktop.

</details>

<details>
<summary><b>v0.6.0</b> — GIF Studio: edit GIFs for the OLED, live previews, export and projects</summary>

- **New: GIF Studio editor** (modern settings window → *GIF Studio*). Open a GIF and tune how it becomes a 1-bit animation: *Fit* (contain / cover / stretch), rotation, horizontal/vertical mirror, zoom (0.2–3×), shift (±64 px), transparent-area background (black / white), invert source, auto levels, brightness, contrast, gamma, threshold, **five dither modes** (Floyd–Steinberg, Atkinson, ordered 4 × 4, threshold only, none), invert result, speed (0.1–5×), minimum frame time, first/last frame and loop / play once. Two previews animate in the page — the source picture and the 1-bit OLED result — while the right-hand *Live OLED* panel keeps showing only what the base station really shows. **Start / Stop GIF** plays the edited animation on the OLED (a playing GIF is re-rendered shortly after you stop moving a slider); **Export GIF…** writes it as a two-colour GIF; **Save project… / Open project…** keep the settings in a `*.gxgif.json` file. Details and ranges: `docs/GIF-STUDIO.md`.
- **Based on GGIF-Studio (MIT).** The option set and the tone/dither algorithm follow [GGIF-Studio](https://github.com/D4rkTT/GGIF-Studio) by Abdelnour Osman; this is an independent Rust reimplementation (no Node.js, Electron or GameSense; Rust is still the only OLED writer). Licence check: MIT, compatible with GPL-3.0; the notice is reproduced in `THIRD_PARTY_NOTICES.md`.
- **Changed — GIFs now play through the studio pipeline.** With the default settings a GIF is fitted to the 128 × 64 screen (previously it was drawn at its own size and cropped) and dithered with Floyd–Steinberg (previously a hard threshold). Choose *Tone & dither → Threshold only* for the crisp black/white look of earlier versions. The settings are stored in `config.toml` (`[animation_settings]`; old files get the defaults) and also apply when a GIF is started from the tray menu or the classic window.
- **Fix — the settings window opens smaller.** It opened at 1450 × 975 px on every screen; it now opens at about 70 % of that (1015 × 682 px, minimum 800 × 538) and is still shrunk to fit small monitors. The whole window keeps scaling proportionally when resized.
- **Fix — the OLED mirror obeys Start / Stop.** A GIF picked on the *GIF Studio* page played in the mirror by itself even when it was not running on the device. The mirror now shows a GIF only while it is playing (it appears on *Start* and disappears on *Stop*).
- **Under the hood:** new crate `gxoled_studio` (decoding, geometry, tone and dither, playback plan, GIF export, project files; no OS dependency; 48 unit tests); `gxoled_ui` gained generic sliders, the studio page and `studio_bind` (control ↔ setting mapping, unit-tested); `gxoled_draw` animation layers can play once and hold the last frame (`repeat`). A GIF that is neither playing nor open in the editor is dropped from memory after 30 s.
- **Not part of this release (planned):** several layers, text layers, a draggable timeline, undo/redo and video files (MP4/WebM would need a decoder such as ffmpeg).
- **Verification status (be precise):** compiled and unit-tested on Windows and Linux in CI for the commit named in the release notes (every dither mode, tone formula, rotation / mirror / fit / zoom / shift, background and inversion rules, playback timing, GIF export decoded back pixel for pixel, project and config round trips, every chip and slider of the page). **Not verified on a physical PC / base station:** the page on a real desktop (file dialogs, DPI changes, repaint cost of the two animated previews) and how each dither mode looks on the real OLED.

</details>

<details>
<summary><b>v0.5.3</b> — modern settings interface, live OLED mirror that shows the real screen, proportional window scaling</summary>

- **New: modern settings interface (default).** All seven pages (General, Clock, Animations, GIF Studio, Display, Media, About) and the animation-profile editor were redesigned: sidebar, cards, a live 128 × 64 OLED mirror, English/Türkçe, dark/light. The classic Win32 window is unchanged (its caption now reads *v0.5.3*) and still inside the same EXE; switch with the tray menu (*Settings window style*), *General → Settings window* in the modern window, the new *Modern UI* button in the classic window's left rail, or `gxoled.exe --classic-ui` / `--modern-ui`. The modern window falls back to the classic one automatically if it cannot be created, panics, or a previous start never painted. Details: `docs/MODERN-UI.md`.
- **Fix — the OLED mirror now shows the real screen.** Previously only the Casio clock (and Go animations) appeared in the mirror; the other four clock styles were drawn as plain text and GIFs not at all. The render thread now hands every frame it composes to the window, so the mirror shows exactly what is sent to the base station (all five clock styles, GIFs, media text, notifications, OLED pixel shift). Without a device frame (not connected, or the base station is showing its own volume screen) it shows the configured clock with the same drawing code, and on the *GIF Studio* page a picked GIF is previewed before it is started. The panel is titled *Live OLED* when the frames are real and *OLED preview* otherwise.
- **Fix — resizing no longer re-flows the window.** The modern window is always laid out for the same design width and the whole picture is scaled to the window (no lower/upper scale limit; minimum window 960 × 620). Cards, icons and captions keep their positions and proportions, so labels can no longer end up under toggles or two-column rows collapse into one.
- **Changed:** the header reads *SteelSeries Base Station Control Center* (was *SteelSeries DAC OLED control*). The General page's *Quick Access* card, which repeated the opening-mode choice, became a read-only **Settings Summary** (opening mode, language, appearance, start with Windows, what happens when GxOled closes).
- **Config:** optional key `ui_style` (`"Modern"` or `"Classic"`) in `config.toml`; files without it open Modern. Older GxOled versions ignore the key.
- **Under the hood:** new crate `gxoled_ui` (no OS dependency; SVG scene rasterised by the pure-Rust `resvg` with embedded fonts and icons), `modern_window.rs` (Win32 host), `modern_ui.rs` (bridge), `settings_ui.rs` (style switch); `gxoled_draw` gained a frame tap (`DrawDevice::latest_frame`), the shared clock composition and a device-free `GifPreview`. The earlier pre-releases `v0.5.3-beta` and `v0.5.3-beta.2` are superseded.
- **Third-party:** Inter fonts (SIL OFL 1.1), Lucide icons (ISC), `resvg`/`usvg`/`tiny-skia` and their dependencies (MIT / Apache-2.0 / BSD) — see `THIRD_PARTY_NOTICES.md` (shipped next to the EXE) and `gxoled_ui/licenses/`.
- **Verification status (be precise):** compiled and unit-tested on Windows and Linux in CI for the commit named in the release notes (layout invariance at every window size, every clock style, GIF preview timing, control-id table). **Not verified on a physical PC / base station:** how the windows behave on a real desktop (DPI changes, title-bar colouring, the editor's native text control, file dialogs) and the live mirror against a real device.
- **Not part of this release:** a custom title bar and the GIF editor inspired by GGIF-Studio (later phase; licence check first).

</details>

<details>
<summary><b>v0.5.3-beta.2</b> — beta fix: a way back to the modern interface from the classic window</summary>

> **Pre-release.** Stable stays at v0.5.2. This replaces the earlier pre-release `v0.5.3-beta` (kept, not deleted).

- **Fix:** after choosing *Classic* there was no control in the classic window to return to *Modern* — only the tray menu and `--modern-ui` could. The classic window now has a **Modern UI (Beta)** button in its left rail, visible on every page; it switches to the modern window at once and saves the choice. (Found by the owner while trying the way back.)
- The caption of the classic window reads *v0.5.3 Beta 2*; labels derived from the version handle `-beta.N` (`display_version_of` is unit-tested).
- Everything else is as in `v0.5.3-beta`: the modern interface is optional; switch styles from the tray menu (*Settings window style (Beta)*), from *General → Settings window (Beta)* in the modern window, from the new classic-rail button, or with `--classic-ui` / `--modern-ui`; automatic fall-back to Classic if the modern window fails; config key `ui_style`. Details: `docs/MODERN-UI.md` (the beta notes were merged into it); third-party licences: `THIRD_PARTY_NOTICES.md`.
- **Verification status (be precise):** compiled and unit-tested on Windows in CI for the commit named in the release notes. **Not verified on a physical Windows PC / base station:** the new classic-rail button's position and look (it is owner-drawn like the Quit button, placed above it), and everything listed as unverified under `v0.5.3-beta` (modern window behaviour, DPI changes, title-bar colouring, resizing, the profile editor's text control, repaint cost).

</details>

<details>
<summary><b>v0.5.3-beta</b> — modern settings interface (Beta, optional)</summary>

> **Pre-release for trying out a new look.** The stable line stays at v0.5.2 (`main`, `stable`, `v0.5.0`–`v0.5.2` are untouched). If you do not like the new interface, switch back in one click — see *Going back* below.

- **New (Beta): modern settings window.** All seven pages (General, Clock, Animations, GIF Studio, Display, Media, About) and the animation-profile editor were redesigned: sidebar navigation, card layout, a live 128 × 64 OLED panel, toggle/radio cards, a brightness slider, light and dark themes, English/Türkçe, per-monitor DPI scaling, resizable window. The window title bar is still the native Windows one (dark/light coloured through DWM on Windows 11).
- **Nothing was taken away.** The classic Win32 settings window is unchanged (only its version caption now reads *v0.5.3 Beta*) and is still compiled into the same EXE. Modern is the default in this beta; choose the style with
  - the tray menu → **Settings window style (Beta)** → *Modern (Beta)* / *Classic*, or
  - **General → Settings window (Beta)** inside the modern window (*Modern* / *Classic* chips), or
  - the command line: `gxoled.exe --classic-ui` (remembers Classic) / `--modern-ui`.
- **Automatic fall-back to Classic** if the modern window cannot be created, panics inside its window procedure, or a previous start did not reach its first painted frame (crash-guard marker `.modern-ui-pending` in `%APPDATA%\GxOled`). The choice is saved, so the next start opens the classic window.
- **How it is built:** new crate `gxoled_ui` (no OS dependency) draws each window as SVG with the pure-Rust `resvg` renderer and embedded fonts/icons; `gxoled_app/src/modern_window.rs` is a small Win32 host (HWND, input, DPI, DWM), `modern_ui.rs` maps the UI to the existing `MenuEvent`s with the same control ids as the classic window, `settings_ui.rs` chooses between the two. No browser, WebView, GPU or extra runtime is needed. Rust remains the only OLED writer.
- **Config:** new optional key `ui_style` (`"Modern"` or `"Classic"`) in `config.toml`; files without it open Modern in this beta. Older GxOled versions ignore the key.
- **Third-party:** Inter fonts (SIL OFL 1.1), Lucide icons (ISC), `resvg`/`usvg`/`tiny-skia` and their dependencies (MIT / Apache-2.0 / BSD) — see `THIRD_PARTY_NOTICES.md` and `gxoled_ui/licenses/`.
- **Verification status (be precise):** compiled and unit-tested on Windows in CI (see the release notes for the commit); the UI toolkit itself is unit-tested (interaction, layout, rendering to PNG in English/Turkish, dark/light). **Not yet verified on a physical Windows PC / base station:** window behaviour, DPI changes, title-bar colouring, resizing, the native text control of the profile editor, and the cost of repainting while hovering. Please report anything that looks wrong — and use Classic meanwhile.
- **Not part of this beta:** a custom title bar, and the GIF editor inspired by GGIF-Studio (later phase).

</details>

<details>
<summary><b>v0.5.2</b> — volume screen hand-back fixed, selectable volume-screen time</summary>

- **Fix:** after turning the DAC knob GxOled came back 4–6 s late instead of the intended 2.5 s. Measured cause (60 fps video aligned with a frame log, Nova Pro Wireless `12E5`): the base station discards every host frame for about 3.5 s after a dial report, so a frame written when the 2.5 s hold ended stayed invisible. GxOled now sends the documented `0x95` ("return to the SteelSeries UI") immediately before the first frame after the hold; that frame is accepted and the native screen is gone about 2.6 s after the last report. Details and limits: `docs/VOLUME_OSD_HANDOFF.md`.
- **New setting:** *Display → Volume screen time* (settings window) and *Volume screen time* (tray menu): 1, 1.5, 2, 2.5 (default), 3, 4 or 5 s, saved as `volume_osd_hold_ms` in `config.toml`. The duplicate-report filter follows the chosen time.
- Windows: a second GxOled instance is refused with a message instead of two copies fighting over the OLED.
- Windows build helper `Validate-Windows.cmd` builds in a short folder (avoids MSBuild path-length error FTK1011); repository docs reorganised under `docs/`.
- Verified on hardware by the owner with the 2.5 s default (camera test); the other times use the same mechanism but were not individually filmed.

</details>

<details>
<summary><b>v0.5.1</b> — DAC volume OSD handoff</summary>

- Keep the native DAC volume overlay in control for 2.5 seconds after a genuine dial change. Ignore short-interval repeated HID reports of the same level, which could rearm the timer and extend handoff toward 5–6 seconds.
- Preserve previously fixed clock/media layer cleanup, the existing settings UI geometry, and the embedded SteelClock-Go renderer.
- Add regression tests for duplicate dial reports, changing dial levels, and new dial actions after a quiet interval.
- Update the right-hand Windows settings label, the tray version label, and the Cargo workspace version to v0.5.1.
- Known issue (hardware-measured 2026-10-28, fixed in v0.5.2): the panel still returned to GxOled about 4–6 s after a dial turn, because the base station discards host frames for ~3.5 s; the hold was not the cause.

</details>

<details>
<summary><b>Earlier history</b> — notes from before the versioned <i>Advanced</i> releases</summary>

#### 2026-10-24 – Two-column settings recovery

- Restored a separate right-side OLED preview and About QR image instead of stacking them above the settings.
- Stabilized DPI scaling independently of window width and kept the navigation Quit action accessible on every page.
- Made animation profile directory notes wrap cleanly and prevented mouse-wheel-only brightness changes.
- Added explicit upstream credit to JerwuQu/ggoled and pozitronik/steelclock-go, with the donation note below the QR.
- Removed an unreachable duplicate localization branch for UI label 716.
- The historical UI notes have been consolidated into the README developer guide.

#### Settings layout recovery — 2026-10-24 (experimental)

- Removed the right-hand/hidden OLED preview breakpoint; preview now sits above the page content at every window width, with a single vertical scrolling content column.
- Preserved the non-reentrant Win32 layout/message locking fixes from the prior build.
- Removed broken Clock + Media overlay from the settings window and runtime renderer. Existing configs using that legacy option are migrated to exclusive media playback.
- Fixed Advanced Animation Editor multiline display by converting JSON LF line breaks to native Win32 CRLF; built-in and imported profiles are pretty-printed before editing and export.
- Replaced ten brightness radio buttons with a Windows trackbar (10%–100%, device steps 1–10) and a current-level label.
- Removed redundant second GitHub button. Publisher-provided QR asset is unchanged.
- Original SteelClock Go renderer and Casio drawing are unchanged.
- Windows Cargo and runtime verification must be completed on a Windows machine before release.

#### UI Revision — 2026-10-24 (experimental)

- Resizable, DPI-aware native settings pages with vertical scrolling and a small-display initial window size.
- Dark theme default for fresh configurations; new clock labels without changing persisted enum names.
- Unlimited file-backed 128x64 presets for the four original Go animations; import/export and a dark JSON editor.
- Brightness, OLED shift, burn-in, notification, GIF and startup controls added to native settings.
- Bounded clock + media layout, with a 128x24 clipped metadata panel and a full-screen alternative.
- Embedded high-quality publisher QR crop and clickable repository link in About.
- Original Go animation algorithms and bundled Go renderer executable unchanged.
- This version is experimental until Windows Cargo checks, unit tests and device tests pass.

#### 0.4.0 — renamed to GxOled

- Renamed the application, desktop executable, CLI, internal crate directories, tray/menu labels, icons, startup registration, and packaging metadata to GxOled. Existing GgOled settings and Windows startup registration are migrated on first launch.

- Added selectable digital and analog clock styles.
- Added GIF selection and Start / Stop controls in the system-tray menu, including persistence of the selected GIF and playback state.
- Added a Screen brightness submenu for device levels 1–10.
- Added Random Movements and No overlapping Pixels clock burn-in modes.
- Added a Windows-only startup toggle.
- Kept the base station's native volume OSD in control during physical dial changes, without treating routine volume-status replies as OSD activity; animation timing is preserved while OLED writes are paused.
- Added a regression test distinguishing physical volume-dial reports from routine volume-query replies.
- Made settings writes atomic and bounded GIF decoding in the desktop-app loader.
- Corrected GIF frame-delay scheduling so the first frame is shown for its configured duration and delayed rendering does not trigger a rapid catch-up burst.
- Reapply the saved brightness after the base station reconnects, and safely handle short or malformed HID report descriptors.
- Invalid saved brightness levels are ignored, and missing/invalid custom fonts fall back to the built-in font instead of panicking.
- Kept existing configuration files compatible by defaulting newly added fields.
- Added unit-test and native Windows MSVC build gates before publishing tagged releases.
- Bound custom-font file size and sanitized/truncated external media metadata before rendering.

#### Experimental / SteelClock-Go reset (not a stable release)

- Added embedded upstream-Go animation renderer and original 128x64 profiles (Matrix, Hyperspace, Star Wars, Game of Life), without hand-rewriting their animation logic.
- Added native Win32 Settings dialog and saved UI mode preference (window/tray/hybrid). SDL tray-icon left click still opens its menu; see limitations in README developer guide and go_animations/UPSTREAM.md.
- Recreated 128x64 Casio-style monochrome clock according to supplied layout (week dots, date, 60 seconds ticks). Preserves existing clock idle path.
- Decodes GIFs lazily and disposes unused frame buffers.
- Go tests passed locally; Windows Rust and device verification pending.

##### Experimental native-UI follow-up (October 2026)

- Windows-only App opening mode: SDL 3.4 tray message subclass. Tray shows the existing menu; Window opens the settings window on left/right click; Hybrid opens it on left click and keeps the right-click menu. Mode is persisted.
- English default / Turkish UI translation for the principal native and tray controls; 24h/12h digital clock suffixes and Casio weekday abbreviations also follow language.
- Light/Dark native window appearance toggle, with Win32/DWM themed title bar and custom background. OS-native buttons may still follow system accent/style.
- Digital Bold + Large relabelled to Digital Big and enlarged to 1.48x; no new font licenses introduced.
- Casio F-91W: more spacing around four digits and border, distinct LCD-style 1 digit, blinking colon, and fixed canvas position for random clock movement. OLED-level screen shift remains separately configurable.
- Media metadata is now a stand-alone screen when Time is Off, never layered onto clocks/GIF/Go animations.
- Advanced animation profile editor is a local Windows JSON editor. Validated 128x64 overrides are saved to `%APPDATA%/GxOled/profiles/` and used by the embedded unmodified SteelClock-Go widget renderers. Built-in profiles can be restored.
- About page links to https://github.com/MehmetNY/GxOled-v0.4.0. A real donation QR code can be chosen as a PNG; it is deliberately not fabricated because the supplied README contains a placeholder image and wallet `X`.
- `Validate-Windows.ps1` continues to check and test before building. Experimental Windows/Rust code must be compiled and tested on a Windows host before publication.

##### Experimental Windows UI compile fix / bundled donation image (October 2026)

- Fixed Windows Rust `E0499` in `settings_window.rs` by creating the sidebar controls before the `make` closure borrows `buttons`.
- Embedded the publisher-provided USDT/TRON donation image directly in the application. The About page displays it at readable size and no longer offers a user-changeable QR image. Previous `%APPDATA%/GxOled/donation-qr.png` files are ignored.
- Repaints the About image immediately on tab selection.
- Added `Validate-Windows.cmd` for a double-click-friendly validation runner that keeps the output visible.
- Rust/Windows compilation and physical scan testing must still be performed on Windows.

##### UI scroll & GIF Studio revision — 2026-10-24
- Forced Win32 child-inclusive repaint following native page scrolling and clipped sibling controls to address scroll trails.
- Split GIF playback controls into their own **GIF Studio** settings tab without changing playback engine.
- Added blank **New Profile** editor flow and Ctrl+A selection to multiline JSON editor.
- Added publisher Ko-fi home button and reduced permanent Quit button dimensions.
- See README GIF Studio notes for technical notes and Windows test steps.

</details>
<!-- CHANGELOGS:END -->

## Credits & license

This is an **unofficial** GPL-3.0 derivative, not an official SteelSeries product. Its core originates in **[JerwuQu/ggoled](https://github.com/JerwuQu/ggoled)**; code was contributed by **[fraustiz](https://github.com/fraustiz)** (v1.1.0); the integrated animation algorithms come from **[pozitronik/steelclock-go](https://github.com/pozitronik/steelclock-go)**; the GIF Studio processing model follows **[D4rkTT/GGIF-Studio](https://github.com/D4rkTT/GGIF-Studio)** (MIT, independent Rust reimplementation). All names belong to their respective owners. See [`LICENSE`](LICENSE), [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and upstream notices for redistribution obligations.

Project development has involved maintainer-led changes and AI-assisted coding/review. Contributions, bug reports and reproducible hardware findings are welcome.
