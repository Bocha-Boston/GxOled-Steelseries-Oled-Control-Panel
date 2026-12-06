# Widgets, system monitor, calculator, volume, battery indicator and animation profiles (v0.7.0 – v1.1.0)

## Where things are

| Feature | Page | Source of the frames | Owns the OLED |
| --- | --- | --- | --- |
| **System Monitor** (v0.8.0) | Widgets | GxOled (`gxoled_draw/src/monitor.rs`, readings in `gxoled_app/src/hwmon.rs`) | yes, until stopped |
| **Calculator** (v0.8.0) | Widgets | GxOled (`gxoled_draw/src/calc.rs`) | yes, until stopped |
| **Volume** (v0.9.0) | Widgets | GxOled (`gxoled_draw/src/volume.rs`, readings in `gxoled_app/src/audio.rs`) | yes, until stopped |
| **Screen Mirror** | Widgets | embedded Go helper, SteelClock `screen_mirror` | yes, until stopped |
| **Webcam Mirror** | Widgets | GxOled (`gxoled_app/src/webcam.rs`), Media Foundation | yes, until stopped |
| **Media styles** (v0.8.0) | Media | GxOled (`gxoled_draw/src/media.rs`) | while media plays |
| **Audio Visualizer** | Media | embedded Go helper, SteelClock `audio_visualizer` (output: *Audio source*, v1.1.0) | while media plays |
| **Battery indicator** (v1.1.0) | Display | GxOled (`gxoled_draw/src/battery.rs`, `gxoled_app/src/battery.rs`) | no: drawn over every screen |
| **Animations** | Animations | embedded Go helper (SteelClock widgets + GxOled effects) | yes, like every animation |

One source shows at a time. A widget, an animation and a playing GIF exclude each other (starting one stops the
others; choosing a clock style stops them). The media display (a media style or the visualizer) never interrupts a
GIF, an animation or a widget. The screensaver (idle) stops every source and releases the camera; it starts again when
you come back. Burn-in protection stays with GxOled: *OLED screen shift* applies to every source as before. It moves
whole frames by up to 4 px, so GxOled's own widget screens keep 4 px clear of every edge (v0.9.0).

Since v0.9.0 the render thread draws the newest frame of every source itself (`DrawLayer::Live`): the OLED keeps
moving while the settings window is dragged or sized, a tray menu is open or a dialog waits; the settings window's
OLED mirror keeps moving while it is dragged.

The tray has most of the same choices: *Widgets* (Off / Clock, Screen Mirror, Webcam Mirror, System Monitor,
Calculator, Volume), *Audio visualizer while media plays*, *Battery indicator* and the animations under *Animation →
128x64 animations*. The media styles, the visualizer's audio source, the monitor layouts and the custom profiles are
chosen in the settings window.

## System Monitor (v0.8.0)

Four screens, after OLED_Customizer's `widget_107`, `widget_152` and `widget_153` and SteelClock's history graphs:

| Style | Shows |
| --- | --- |
| **3 columns** | CPU, GPU, RAM: load and temperature (RAM: GB used and the frame rate, or installed memory) |
| **Meter bars** | one bar per value with its number |
| **Compact split** | CPU and GPU side by side, RAM below |
| **History** | CPU and GPU load as line graphs of the last two minutes |

GxOled measures itself, without special rights and without any other program: **CPU load** (`GetSystemTimes`),
**memory** (`GlobalMemoryStatusEx`) and **GPU load** of any vendor (Windows' "GPU Engine" performance counters), plus
**GPU temperature and load on NVIDIA** through the driver's own `nvml.dll`, and **GPU temperature on AMD** through the
Radeon driver's `atiadlxx.dll` (the edge temperature of the first graphics card, else of the integrated GPU), both
loaded from System32 only. The OLED is updated once a second.

**CPU temperature** and the **frame rate** need a sensor app that already runs with the rights to read the hardware
and publishes its readings for other programs: Windows gives an ordinary program no CPU temperature (reading it needs
a kernel driver, which GxOled does not install). GxOled reads the apps only if they run and their switch is on (all
are on by default). GxOled's own values come first; the apps fill what is still missing:

| App | What GxOled reads | What you switch on in the app |
| --- | --- | --- |
| **MSI Afterburner** (v0.9.0, switch *Afterburner / RTSS*) | CPU / GPU temperature and load, frame rate (`MAHMSharedMemory`) | *Settings → Monitoring*: tick *CPU temperature* (per-core values work too: the hottest is shown) |
| **RivaTuner Statistics Server** (RTSS, comes with Afterburner) | frame rate of the game in the foreground | nothing: while RTSS runs it publishes the frame rate of every game it hooks |
| **Core Temp** (v0.9.0) | CPU temperature, the hottest core (`CoreTempMappingObjectEx`) | nothing: while it runs it publishes its readings |
| **HWiNFO** | CPU / GPU temperature and load, memory | *Settings → Shared Memory Support* (the free version switches it off after 12 hours). CPU temperature: *CPU Package*, *CPU (Tctl/Tdie)*, … *Core Max* or the board's *CPU* sensor, in that order |
| **AIDA64** | CPU / GPU temperature and load, memory | *Preferences → Hardware Monitoring → External Applications → Enable shared memory* |
| **LibreHardwareMonitor / OpenHardwareMonitor** | CPU / GPU temperature and load, memory | *Options → Remote Web Server → Run* (port 8085; GxOled only connects to `127.0.0.1`) |
| **CPUID HWMonitor** | — | not supported: it offers no interface other programs can read |

In v0.8.0 the CPU temperature stayed empty when HWiNFO's free shared memory had run out or no HWiNFO / AIDA64 /
LibreHardwareMonitor ran, even with Afterburner open; Afterburner and Core Temp are read since v0.9.0. A value nobody
provides (or a value that makes no sense, such as NaN) is shown as `--`. Memory is shown in GB of
1024³ bytes, as in the original (a 32 GiB PC shows "32GB"). Nothing is written to the sensor apps, nothing leaves the
PC.

## Calculator (v0.8.0)

OLED_Customizer's `widget_192`: an expression line and the result on the OLED (`12+7*3` → `33`), with the usual
precedence, parentheses and a decimal point (shown as a comma in Turkish). Results are rounded to the 12 characters
the big line shows; a number too long for it is written like `9.9999998E15` (v0.8.0 cut off its first digits and showed
`99800000001`). Going on from a result uses its exact value (`1 ÷ 3 = × 3 =` gives `1`), `2 + =` gives `2`, and a `)`
right after an operator is ignored instead of making a syntax error. Keys:

- **On the Widgets page:** the on-screen keypad, or the keyboard — digits, `+ - * /` (also `x`), `( )`, `.` or `,`,
  `=` or Enter, Backspace, `C` to clear.
- **In every other app (on by default):** while the calculator runs, the **numeric keypad** types into it — digits,
  `/ * - +`, the decimal key and the keypad's Enter. Those keys go to the calculator only; the main keyboard (and the
  main Enter) stays with your app, and so does a keypad key pressed with Alt, Ctrl or Win (Alt+0176 for °, Ctrl+Plus
  to zoom, Win+Plus for the Magnifier) or sent by another program. A low-level keyboard hook is the only way Windows offers to tell the keypad's
  Enter from the main one: it exists only while the calculator runs with this option on, looks at nothing but the
  keypad keys, stores nothing and sends nothing anywhere. Switch it off on the Widgets page.
- **Ctrl+Insert** starts and stops the calculator from any app (off by default: some apps use Ctrl+Insert for "copy").
  If another program has taken Ctrl+Insert, GxOled says so and turns the option off.
- **On the Widgets page**, Enter is `=` while no other control has the focus; with the Stop button or a chip
  focused (Tab), Enter presses that control.

## Volume (v0.9.0)

One screen instead of v0.8.0's two animations *Volume* and *Volume Meter*: the Windows **master volume** of the
default output device (speaker symbol, the number and a bar in ten blocks; hatched and *MUTED* while muted) and a
live **left / right level meter** of what is playing (48 dB scale, instant rise, a steady fall, a peak mark that holds
for a second). GxOled reads Windows' Core Audio (`IAudioEndpointVolume`, `IAudioMeterInformation`) about 25 times a
second, follows a change of the default device within a second and never changes the volume. The meter shows the
level Windows reports for the device, not the sound itself. Without an output device it says so.

## Media styles (v0.8.0)

What the OLED shows while media plays (Media page): **Classic** (title and artist as before), **Modern Card** and
**Centered Studio** — after OLED_Customizer's `widget_52` and `widget_53`. Since v1.0.0 a new settings file starts with
*Show media metadata* on and **Centered Studio** chosen; a saved choice is kept. Both show the title (scrolling when it is
long), the artist, the time played / length and a progress bar that moves while the media plays. (*Compact Bar*,
*Ultra Minimal* and the *Minimal Pill* clock were removed in v0.9.0; a settings file that names them gets Modern Card /
Clean Digital.)

The progress comes from Windows' media session (`GlobalSystemMediaTransportControls`): YouTube, Netflix and other
sites in Chrome, Edge and Firefox, Spotify, the Windows Media Player, and most players that show their controls in
Windows' volume pop-up. VLC 3 does not report to that session at all. A player that reports the title but no position
gets an empty (dotted) bar and no times. Video apps and browsers show a play symbol, music players a note — no brand
logos.

## Screen Mirror

SteelClock's widget, unchanged. Settings: scale (*Fit* = whole screen with black bands, *Fill* = cropped, *Stretch*),
dither (*Floyd–Steinberg*, *Ordered*, *None*), display (*Primary* or *All displays* side by side) and 10 / 15 / 30
captures per second (30 by default since v1.0.0; a saved choice is kept). GxOled turns these into a SteelClock profile (`ScreenMirrorSettings::profile_json`) and passes it
on the helper's standard input (`--animation screenmirror --profile-stdin`). The capture uses GDI, so protected video
(DRM) shows black, as in any screenshot.

## Webcam Mirror

GxOled's own code. Media Foundation's source reader opens camera 1, 2 or 3 (in Windows' order) and converts whatever
the camera delivers to RGB32; 15 pictures per second go through the GIF Studio pipeline (`gxoled_studio::process`):
fit / fill / stretch, auto levels (stretches each picture to full black and white — helps in a dim room), dither
(*Floyd–Steinberg*, *Atkinson*, *Ordered*, *Threshold*) and mirror image (left and right swapped, like a camera app).

Privacy: the camera is open only while the widget runs; Windows shows its camera light / privacy indicator. Webcam
Mirror is never restored when GxOled starts (also not at sign-in): it always needs a click. Pictures
exist only in memory long enough to become one 128 × 64 frame; nothing is stored or sent. If Windows' camera privacy
setting blocks desktop apps, the camera cannot be opened and GxOled says so and goes back to the clock.

## Audio Visualizer

SteelClock's widget with SteelClock's 128 × 64 profile: 32 bars, logarithmic frequency scale, smoothing,
frequency compensation, dynamic scaling and peak hold, from a WASAPI loopback capture of an output device. Any channel
layout of the output is read (stereo, 5.1, 7.1: the front left and right are used). Which output, *Media → Audio
source* (v1.1.0):

- **Automatic** (default; pull request #2 by fraustiz): the capture starts on the default output. When that output
  stays silent for 1.5 seconds while another one plays (SteelSeries Sonar sends music to its *Media* output, not to the
  default *Gaming* one; Voicemeeter; an app sent to another output), it moves to the loudest output that plays (Windows'
  peak meters, read at most once a second and only while the captured output is silent).
- **Manual**: a list of the PC's outputs — *Windows default output* first, then every active output by its Windows name
  (listed again every 3 seconds while the Media page is on screen). The visualizer listens to the chosen one only and
  never moves to another; while that output is not connected it captures the default one, and the list shows the choice
  as *not connected*. A new choice restarts a running visualizer.

It runs while the Windows media session reports *playing* (the trigger *Show media metadata* uses). With both switches
on, a new track shows title and artist (in the chosen media style) for 5 seconds, then the visualizer. Sound that does
not come from a media session (a game, a video call) shows no visualizer, because nothing reports "playing".

## Battery indicator

The headset's battery and the spare battery in the base station's charging slot, over every screen (clock, media,
visualizer, widgets, animations), drawn as and where the base station's own screen draws them: the headset in the
top-left corner, the spare battery in the top-right one. The icons and their places were read pixel by pixel from macro
photos of the stock screen of an Arctis Nova Pro Wireless (`gxoled_draw/src/battery.rs`).
Each battery has four segments, one per two of the base station's eight gauge steps; an odd step is a checkered
segment. A headset that charges over its cable shows a bolt in its battery. As on the stock screen, a headset that is
off or an empty charging slot shows nothing. One black pixel around each part keeps it readable over any screen. The
parts touch the screen's edges, so the OLED shift does not move them (it would cut them off); they are hidden while
the screen is idle.

*Display → Battery indicator* or the tray menu (pull request #5 by fraustiz; the times in v1.1.0): **Off** (default),
**On change** for **2, 3, 4 or 5 seconds** (default 5) after a gauge step, a battery put in or taken out, the headset
switched on, off or plugged in, **When the headset is low** (2 of 8 steps or fewer, on its battery), **Always** (high
burn-in risk: lit pixels that never move). The first reports after GxOled starts or the base station comes back are the
state, not a change; choosing *On change* or one of its times shows the indicator once. While the headset's part is up,
the connection status icon (same corner) waits. The values come from the base station's state reply and battery events
(`gxoled_lib`: headset steps, spare steps, headset state); on Windows the state reply arrives since v1.1.0 (pull
request #4 by fraustiz sends the queries to the HID collection that answers).

## Animations (v0.9.0)

The Animations list and the tray hold 19 built-in animations — things to look at, no data — each with its own JSON
profile:

- **SteelClock animations:** Matrix Rain, Hyperspace, Star Wars Intro, Game of Life, Hacker Code.
- **GxOled effects** (`internal/widget/gxeffects`): **Fire**, **Snowfall** (the snow settles and melts), **Pong** (two
  computer players, scores up to 9), **Bounce** (a box with a text, like a DVD logo; the text comes from the profile's
  `text.format`, at most 16 characters) — and since v0.9.0 **Fireworks** (four kinds of bursts, streaks, twinkling
  sparks), **Rain** (three depths, wind, splashes, now and then a lightning bolt), **Aquarium** (fish, bubbles,
  seaweed), **Lava Lamp** (blobs that merge and part), **Plasma** (the demo-scene plasma as moving contour lines),
  **3D Wireframe** (cube, octahedron, icosahedron and a turning 4D tesseract).
- **Games that play themselves** (v0.9.0): **Snake** (finds its food and avoids trapping itself), **Breakout** (the
  paddle aims, a cleared wall comes back), **Falling Blocks** (a Tetris-like well; the computer places the pieces and
  clears lines) and **Maze** (carved, then solved).

v0.8.0's clocks and system presets (Segment / Analog / Binary Clock, Matrix + Clock, Fire + Clock, System Dashboard,
CPU, Memory, GPU, Disk I/O, Network, Battery, Keyboard Indicators, Volume, Volume Meter) were removed from the list:
the clock styles are on the Clock page (the segment clock as the **Segment** style, with a steady colon) and the
volume is a widget. The SteelClock widget types stay in the helper, so imported profiles that use them still work. A
settings file that names a removed animation shows the clock.

The built-in profiles cannot be overwritten: editing one and saving under a new name or with a new first widget makes
a custom copy.

## Profiles: what works without code

A profile is SteelClock JSON. Since v0.8.0:

- Up to **8 widgets** of these types, each with its own `position` (`x`, `y`, `w`, `h`, `z`), clipped to the screen:
  `matrix`, `hyperspace`, `starwars_intro`, `game_of_life`, `hacker_code`, `gx_fire`, `gx_snow`, `gx_pong`,
  `gx_bounce`, `gx_fireworks`, `gx_snake`, `gx_breakout`, `gx_blocks`, `gx_plasma`, `gx_wireframe`, `gx_rain`,
  `gx_lava`, `gx_maze`, `gx_aquarium`, `clock`, `cpu`, `memory`, `disk`, `network`, `gpu`, `fps`, `battery`,
  `keyboard`, `keyboard_layout`, `volume`, `volume_meter`. A widget with `"style": {"background": -1}` is transparent (its black pixels leave the
  layers below visible). Any of them may be the first widget.
- **Any display size** from 1 × 1 to 512 × 512 (`display.width` / `display.height`): a profile made for another
  SteelSeries screen (128 × 40 keyboards, 128 × 36, 128 × 52 …) is centred on the 128 × 64 OLED; a larger one is scaled
  down keeping its shape.
- `refresh_rate_ms` 10 – 1000, at most 64 KiB per file. Values that cost memory or time are capped by the helper:
  `graph.history` ≤ 1024, `text.size` ≤ 128, clock segment / dot sizes ≤ 512, `update_interval` ≥ 0.05 s,
  `poll_interval` ≥ 0.02 s.
- `config_name` is the profile's name in GxOled's lists (SteelClock uses the same key). **+ New** starts a clean
  profile called *New Profile*; the name field at the top of the editor renames it at any time.

Example — Game of Life with a clock in the lower right corner:

```json
{
  "config_name": "Life and time",
  "refresh_rate_ms": 33,
  "display": {"width": 128, "height": 64, "background": 0},
  "widgets": [
    {"type": "game_of_life", "position": {"x": 0, "y": 0, "w": 128, "h": 64, "z": 0}},
    {"type": "clock", "position": {"x": 64, "y": 44, "w": 64, "h": 20, "z": 1}}
  ]
}
```

A `text.font` must be a font **name** — a bitmap font (`3x5`, `5x7`, `pixel3x5`, `pixel5x7`) or a font installed in
Windows (`consolas`, `arial` …) — never a path or a Windows device name (`CON`, `COM1` …).

**Import is lenient**: a SteelClock profile that also holds widgets GxOled does not run is imported without them, and
GxOled names what it took out and why — `weather`, `telegram`, `spotify`, `doom` … need the internet; `hwmon`,
`clipboard`, `winamp`, `beefweb`, `bluetooth` read other programs or private data; `screen_mirror` and
`audio_visualizer` run from their own pages. The **editor is strict** and says what is wrong; the Go helper checks
everything again. Also refused: font paths, more than 8 widgets, sizes above 512 px, files above 64 KiB.

## What a JSON file cannot do

A JSON profile only chooses and arranges widgets that are compiled into the helper. A new effect (a new algorithm)
needs new code; GxOled has **no** plugin runtime that could load such code without a new build. In particular,
**Lottie** animations (also `.json` files, from After Effects / LottieFiles) are vector animations, not SteelClock
profiles: convert one to a GIF (LottieFiles offers that) and play it from **GIF Studio**.

## Türkçe özet

- **Eklentiler** sekmesi: *Sistem izleyici* (4 görünüm: 3 sütun, çubuklar, ikiye bölünmüş, geçmiş grafiği) ve
  *Hesap makinesi* (v0.8.0); *Ses seviyesi* (v0.9.0: Windows ana ses seviyesi + canlı sol / sağ seviye göstergesi);
  *Ekran yansıtma* ve *Webcam yansıtma* (v0.7.0). Biri çalışırken OLED onundur; pencere sürüklenirken de akmaya devam
  eder (v0.9.0).
- Sistem izleyici CPU yükünü, belleği ve GPU yükünü kendisi ölçer (NVIDIA ve AMD'de GPU sıcaklığı da). Windows işlemci
  sıcaklığını sıradan programlara vermez: **CPU sıcaklığı** ve **FPS** için çalışan bir sensör uygulaması gerekir:
  **MSI Afterburner** (İzleme'de *CPU temperature* işaretli; v0.9.0), **Core Temp** (v0.9.0), **RTSS** (FPS),
  **HWiNFO** (*Shared Memory Support* açık; ücretsiz sürüm 12 saat sonra kapatır), **AIDA64** (*External Applications
  → shared memory*), **LibreHardwareMonitor** (*Remote Web Server*, yalnızca 127.0.0.1). **HWMonitor**'un başka
  programların okuyabileceği bir arayüzü yok; desteklenmiyor. Olmayan değer `--`.
- **Hesap makinesi**: sayfadaki tuşlar veya klavye; hesap makinesi çalışırken **sayısal tuş takımı** her uygulamada
  yalnızca ona yazar (kapatılabilir). Ctrl+Insert ile her yerden açılıp kapanır (varsayılan kapalı). v0.9.0: ekrana
  sığmayan sonuçlar `9.9999998E15` gibi yazılır (önceden baştaki rakamlar kesiliyordu), sonuçtan devam ederken tam
  değer kullanılır.
- **Medya** sekmesi: 3 medya görünümü (Klasik, Modern Kart, Ortalanmış Stüdyo) ve ilerleme çubuğu. VLC 3 Windows'a
  bilgi vermediği için ilerleme göstermez. v1.1.0: *Ses kaynağı* — **Otomatik** (varsayılan) sesin çaldığı çıkışı izler
  (SteelSeries Sonar, Voicemeeter), **Manuel** bilgisayarın çıkışlarını listeler; görselleştirici yalnızca seçileni dinler.
- **Pil göstergesi** (v1.1.0, *Ekran* sekmesi ve tepsi menüsü): kulaklık pili sol üstte, yedek pil sağ üstte, baz
  istasyonunun kendi ekranındaki gibi, her ekranın üzerinde. Kapalı (varsayılan), Değişince (2, 3, 4 ya da 5 sn),
  Kulaklık pili azalınca (8'de 2 ve altı), Her zaman (yüksek yanık izi riski).
- **Animasyonlar**: 19 hazır animasyon — SteelClock'un 5 animasyonu, Ateş, Kar Yağışı, Pong, Seken Logo ve v0.9.0'da
  Havai Fişek, Yağmur, Akvaryum, Lav Lambası, Plazma, 3B Tel Kafes ile kendi kendine oynayan Yılan, Tuğla Kırma, Düşen
  Bloklar ve Labirent. Saatler Saat sayfasında (Segment), ses seviyesi Eklentiler'de. **+ Yeni** her zaman *New
  Profile* adlı temiz bir profil açar; ad, düzenleyicinin üstündeki alandan her an değiştirilir.
- JSON profil derlenmiş 31 eklenti türünden en çok 8 katman içerebilir; başka ekran boyutları (ör. 128 × 40) ortalanır.
  İçe aktarmada çalışmayan eklentiler (hava durumu, Telegram …) çıkarılıp adlarıyla bildirilir. **Lottie** JSON'ları
  SteelClock profili değildir: GIF'e çevirip GIF Studio'dan oynatın.
