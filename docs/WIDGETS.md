# Widgets, system monitor, calculator and animation profiles (v0.7.0 – v0.8.0)

## Where things are

| Feature | Page | Source of the frames | Owns the OLED |
| --- | --- | --- | --- |
| **System Monitor** (v0.8.0) | Widgets | GxOled (`gxoled_draw/src/monitor.rs`, readings in `gxoled_app/src/hwmon.rs`) | yes, until stopped |
| **Calculator** (v0.8.0) | Widgets | GxOled (`gxoled_draw/src/calc.rs`) | yes, until stopped |
| **Screen Mirror** | Widgets | embedded Go helper, SteelClock `screen_mirror` | yes, until stopped |
| **Webcam Mirror** | Widgets | GxOled (`gxoled_app/src/webcam.rs`), Media Foundation | yes, until stopped |
| **Media styles** (v0.8.0) | Media | GxOled (`gxoled_draw/src/media.rs`) | while media plays |
| **Audio Visualizer** | Media | embedded Go helper, SteelClock `audio_visualizer` | while media plays |
| **Animations, effects, presets** | Animations | embedded Go helper (SteelClock widgets + GxOled effects) | yes, like every animation |

One source shows at a time. A widget, an animation and a playing GIF exclude each other (starting one stops the
others; choosing a clock style stops them). The media display (a media style or the visualizer) never interrupts a
GIF, an animation or a widget. The screensaver (idle) stops every source and releases the camera; it starts again when
you come back. Burn-in protection stays with GxOled: *OLED screen shift* applies to every source as before.

The tray has most of the same choices: *Widgets* (Off / Clock, Screen Mirror, Webcam Mirror, System Monitor,
Calculator), *Audio visualizer while media plays*, and the animations, effects and combinations under *Animation →
128x64 animations*. The media styles, the monitor layouts, the clock / system presets and the custom profiles are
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
**GPU temperature and load on NVIDIA** through the driver's own `nvml.dll` (loaded from System32 only). The OLED is
updated once a second.

**CPU temperature** and the **frame rate** need a sensor app that already runs with the rights to read the hardware
and publishes its readings for other programs. GxOled reads them only if the app is running and its switch is on
(all four are on by default). GxOled's own values come first; the apps fill what is still missing:

| App | What GxOled reads | What you switch on in the app |
| --- | --- | --- |
| **RivaTuner Statistics Server** (RTSS, also with MSI Afterburner) | frame rate of the game in the foreground | nothing: while RTSS runs it publishes the frame rate of every game it hooks |
| **HWiNFO** | CPU / GPU temperature and load, memory | *Settings → Shared Memory Support* (the free version switches it off after 12 hours) |
| **AIDA64** | CPU / GPU temperature and load, memory | *Preferences → Hardware Monitoring → External Applications → Enable shared memory* |
| **LibreHardwareMonitor / OpenHardwareMonitor** | CPU / GPU temperature and load, memory | *Options → Remote Web Server → Run* (port 8085; GxOled only connects to `127.0.0.1`) |
| **CPUID HWMonitor** | — | not supported: it offers no interface other programs can read |

A value nobody provides (or a value that makes no sense, such as NaN) is shown as `--`. Memory is shown in GB of
1024³ bytes, as in the original (a 32 GiB PC shows "32GB"). Nothing is written to the sensor apps, nothing leaves the
PC.

## Calculator (v0.8.0)

OLED_Customizer's `widget_192`: an expression line and the result on the OLED (`12+7*3` → `33`), with the usual
precedence, parentheses and a decimal point (shown as a comma in Turkish). Keys:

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

## Media styles (v0.8.0)

What the OLED shows while media plays (Media page): **Classic** (title and artist as
before), **Modern Card**, **Compact Bar**, **Centered Studio** and **Ultra Minimal** — after OLED_Customizer's
`widget_49`, `widget_52`, `widget_53` and `widget_98`. All of them show the title (scrolling when it is long) and a
progress bar that moves while the media plays; Modern Card and Centered Studio add the artist and the time played /
length, Compact Bar the times next to the title, Ultra Minimal the artist. The clock style **Minimal Pill**
(`widget_34`) uses its bottom bar the same way: the progress of the playing video or song, an empty bar otherwise.

The progress comes from Windows' media session (`GlobalSystemMediaTransportControls`): YouTube, Netflix and other
sites in Chrome, Edge and Firefox, Spotify, the Windows Media Player, and most players that show their controls in
Windows' volume pop-up. VLC 3 does not report to that session at all. A player that reports the title but no position
gets an empty (dotted) bar and no times. Video apps and browsers show a play symbol, music players a note — no brand
logos.

## Screen Mirror

SteelClock's widget, unchanged. Settings: scale (*Fit* = whole screen with black bands, *Fill* = cropped, *Stretch*),
dither (*Floyd–Steinberg*, *Ordered*, *None*), display (*Primary* or *All displays* side by side) and 10 / 15 / 30
captures per second. GxOled turns these into a SteelClock profile (`ScreenMirrorSettings::profile_json`) and passes it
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

SteelClock's widget with SteelClock's 128 × 64 profile, unchanged: 32 bars, logarithmic frequency scale, smoothing,
frequency compensation, dynamic scaling and peak hold, from a WASAPI loopback capture of the default output device.
It runs while the Windows media session reports *playing* (the trigger *Show media metadata* uses). With both switches
on, a new track shows title and artist (in the chosen media style) for 5 seconds, then the visualizer. Sound that does
not come from a media session (a game, a video call) shows no visualizer, because nothing reports "playing".

## Animations, effects and presets (v0.8.0)

The Animations list and the tray now hold 24 built-in animations, each with its own JSON profile:

- **SteelClock animations:** Matrix Rain, Hyperspace, Star Wars Intro, Game of Life, Hacker Code.
- **GxOled effects** (new code in the helper, `internal/widget/gxeffects`): **Fire**, **Snowfall** (the snow settles
  and melts), **Pong** (two computer players, scores up to 9) and **Bounce** (a box with a text, like a DVD logo;
  the text comes from the profile's `text.format`, at most 16 characters).
- **Clocks and combinations:** Segment Clock (SteelClock's clock profile), Analog Clock, Binary Clock, Matrix + Clock,
  Fire + Clock.
- **SteelClock presets**, their 128 × 64 profiles as published: CPU, Memory, GPU, Disk I/O, Network, Battery (the
  PC's battery, e.g. a laptop's), Keyboard Indicators (Caps / Num / Scroll Lock), Volume, Volume Meter (the peak
  level of what plays, per channel, as Windows reports it — a number, not the sound); plus a GxOled **System
  Dashboard** that puts the clock, CPU and memory on one screen.

The system widgets (clock, CPU, memory, disk, network, GPU, FPS, battery, keyboard, volume) are updated on their own
at their `update_interval`, as in SteelClock: a reading that fails for a moment (a drive that cannot be read, RTSS
closing) keeps the last picture instead of stopping the animation. The helper only reads: the disk counters come
from a read-only query per drive, and no system setting is changed.

The built-in profiles cannot be overwritten: editing one and saving under a new name or with a new first widget makes
a custom copy.

## Profiles: what works without code

A profile is SteelClock JSON. Since v0.8.0:

- Up to **8 widgets** of these types, each with its own `position` (`x`, `y`, `w`, `h`, `z`), clipped to the screen:
  `matrix`, `hyperspace`, `starwars_intro`, `game_of_life`, `hacker_code`, `gx_fire`, `gx_snow`, `gx_pong`,
  `gx_bounce`, `clock`, `cpu`, `memory`, `disk`, `network`, `gpu`, `fps`, `battery`, `keyboard`, `keyboard_layout`,
  `volume`, `volume_meter`. A widget with `"style": {"background": -1}` is transparent (its black pixels leave the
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
  *Hesap makinesi* (v0.8.0); *Ekran yansıtma* ve *Webcam yansıtma* (v0.7.0). Biri çalışırken OLED onundur.
- Sistem izleyici CPU yükünü, belleği ve GPU yükünü kendisi ölçer (NVIDIA'da GPU sıcaklığı da). **CPU sıcaklığı** ve
  **FPS** için çalışan bir sensör uygulaması gerekir: **RTSS** (FPS), **HWiNFO** (*Shared Memory Support* açık),
  **AIDA64** (*External Applications → shared memory*), **LibreHardwareMonitor** (*Remote Web Server*, yalnızca
  127.0.0.1). **HWMonitor**'un başka programların okuyabileceği bir arayüzü yok; desteklenmiyor. Olmayan değer `--`.
- **Hesap makinesi**: sayfadaki tuşlar veya klavye; hesap makinesi çalışırken **sayısal tuş takımı** her uygulamada
  yalnızca ona yazar (kapatılabilir). Ctrl+Insert ile her yerden açılıp kapanır (varsayılan kapalı).
- **Medya** sekmesi: 5 medya görünümü (Klasik, Modern Kart, Kompakt Çubuk, Ortalanmış Stüdyo, Ultra Minimal) ve
  ilerleme çubuğu; saat stili *Minimal Çerçeve*'nin alt çubuğu da çalan video / müziğin ilerlemesidir. VLC 3 Windows'a
  bilgi vermediği için ilerleme göstermez.
- **Animasyonlar**: 24 hazır animasyon (Ateş, Kar Yağışı, Pong, Seken Logo, saatler, Matrix + Saat, Ateş + Saat,
  SteelClock'un CPU / bellek / GPU / disk / ağ / pil / klavye / ses profilleri, Sistem Paneli). **+ Yeni** her zaman
  *New Profile* adlı temiz bir profil açar; ad, düzenleyicinin üstündeki alandan her an değiştirilir.
- JSON profil derlenmiş 21 eklenti türünden en çok 8 katman içerebilir; başka ekran boyutları (ör. 128 × 40) ortalanır.
  İçe aktarmada çalışmayan eklentiler (hava durumu, Telegram …) çıkarılıp adlarıyla bildirilir. **Lottie** JSON'ları
  SteelClock profili değildir: GIF'e çevirip GIF Studio'dan oynatın.
