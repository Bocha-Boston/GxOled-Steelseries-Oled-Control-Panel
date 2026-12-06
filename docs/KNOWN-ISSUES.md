# Known issues and limits

*State of v1.0.0.* This page lists what the v0.6.2 audit found and did **not** fix, what v0.7.0, v0.8.0, v0.9.0 and
v1.0.0 added to the list, and limits a user can run into.
What *was* fixed is in [`../CHANGELOG.md`](../CHANGELOG.md). Nothing here was tested on a real PC with a base station:
see [Not verified](#not-verified-on-real-hardware) at the end.

**Türkçe özet:** v0.6.2 öncesindeki derin denetimde bulunan sorunların büyük kısmı giderildi (ayrıntı: `CHANGELOG.md`).
Bu sayfa **giderilmeyenleri** ve kullanıcıyı etkileyebilecek sınırları listeler. En önemlileri: özel Go animasyon
profillerinde aşırı değerler yardımcı programı çökertebilir (artık fark edilip kapatılıyor, ama doğrulayıcı değerleri
hâlâ denetlemiyor); klasik pencere yüksek DPI'da küçük kalır (varsayılan modern pencerede sorun yok); Casio 12 saat
kipinde AM/PM işareti yok; GIF Studio çok büyük kaynaklarda ince çizgileri örnekleme hatasıyla bozabilir. Hiçbir şey
gerçek bir baz istasyonunda denenmedi. v0.7.0: Windows ile başlat sorunu giderildi; gömülü Go yardımcısının kaynaktan
derlendiği artık CI'da bayt bayt doğrulanıyor. Eklentiler (ekran / webcam yansıtma) ve ses görselleştirici gerçek bir
masaüstünde, kamerada ve müzikle denenmedi; derlemeden eklenti yükleyen bir eklenti sistemi yok (`docs/WIDGETS.md`).
Ekran ve webcam yansıtmanın gerçek bir bilgisayarda çalıştığını proje sahibi bildirdi (v0.8.0 öncesi). v0.8.0: sistem
izleyicide CPU sıcaklığı ve FPS yalnızca bir sensör uygulamasıyla (RTSS, HWiNFO, AIDA64, LibreHardwareMonitor) gelir;
HWMonitor desteklenmez; VLC 3 ilerleme bildirmez; OLED_Customizer'ın `widget_89` (Spectrum Ticker) tasarımı ve Lottie
JSON'ları yoktur. v0.8.0'ın hiçbir yeniliği gerçek bir baz istasyonunda denenmedi. v0.9.0: CPU sıcaklığı artık MSI
Afterburner ve Core Temp'ten de okunur; sensör uygulaması yoksa yine `--` görünür. Pencere sürüklenirken OLED ve
pencerenin OLED aynası akmaya devam eder; saat, medya ve bağlantı denetimi ise sürükleme bitene kadar bekler.
v0.9.0'ın yenilikleri de gerçek bir baz istasyonunda denenmedi.

## How this list was made

Six independent code reviews (CI / packaging / the Go renderer · the Win32 windows · the main loop · the drawing, HID,
CLI and GIF engines · app core, config, start-up, tray · the UI toolkit and the documentation) read the sources and the
docs; every finding was then checked against the code before it was fixed or listed here. These are **reviews plus Linux
unit tests plus a Windows type-check**, not runs on a Windows desktop. A finding can therefore be wrong about hardware
or Windows behaviour; where the reviewer was unsure the entry says so.

*User-visible* means a normal user can meet it. *Edge* needs hand-edited files or an unusual set-up. *Internal* is code
quality only.

## User-visible

- **Custom Go animation profiles with extreme values can crash, exhaust memory or spin the helper.** Examples (found on a
  Linux build of the same source): `position.h = 0` or `min_length > max_length` in *Matrix*, `position.w = 0` or
  `stars.brightness = 1` in *Star Wars*, a negative `position.w` or a size of 100000 in *Game of Life*, a count or
  `star_count` of two billion, `trail_length = 1e9` in *Hyperspace*. v0.6.2 notices a helper that **exits** (restarts it
  at most every 2 s; after three quick stops it returns to the clock and shows the helper's first error line). v0.7.0's
  renderer refuses positions of 0 or more than 512 px and more than 8 widgets, but the widget-specific numbers (counts,
  lengths, brightness) are still not checked, and a helper that stays **alive but silent** (a CPU spin, a huge
  allocation) is not detected.
  *Workaround:* keep custom values close to the shipped profiles. *Fix belongs in* `go_animations/cmd/renderer/main.go`
  (bounds checks and a `recover`; the upstream packages must stay byte-identical).
- **Imported profiles are stored pretty-printed.** The 64 KiB limit is checked on the text as imported; a minified
  ~48 KB profile can grow past 64 KiB when stored and is then refused by the helper (it shows up as the helper message above).
- **The classic settings window is not DPI-aware.** It is a fixed 1050 × 710 px window with an 18 px font; at 150 – 200 %
  scaling it looks small (`WM_DPICHANGED` is ignored on purpose). The modern window — the default — scales correctly.
- **Profile files need ASCII names.** Only `[A-Za-z0-9._-]`, at most 120 characters, are listed (`settings_window.rs`
  ~345). A hand-placed `Benim profilim.json` in the profile folder is silently ignored.
- **Casio clock, 12-hour mode: no AM/PM marker** (`gxoled_draw/src/casio.rs`), so `01:05` is ambiguous.
- **Command-line and config switches.** `--classic-ui` / `--modern-ui` are read after the single-instance check, so on an
  already running GxOled they are ignored (use the tray menu). A hand-written `[font]` table in `config.toml` needs both
  `path` and `size`; otherwise the file cannot be read and is copied to `config.toml.bad` (v0.6.2) before defaults are used.
- **Environment checks overwrite a saved setting.** When the OS reports that it cannot supply idle time (GNOME/X11
  without D-Bus), *Screensaver when idle* is set to off and the next save keeps it off (`main.rs`, tray set-up). *Show
  media* is no longer touched (v1.0.0): without media information its tray entry is only greyed out, and on Windows a
  failed request for the media session (e.g. at sign-in, with *Start with Windows*) is repeated every 30 s.
- **Start with Windows.** Fixed in v0.7.0 (it could not be switched off; Task Manager's mark was ignored; errors were
  swallowed). Left: only the current user's `Run` key is handled — an entry another tool put in the Startup folder, in
  `HKEY_LOCAL_MACHINE` or in the Task Scheduler is neither shown nor removed.
- **Media information.** On Linux and macOS a track without an artist (podcasts, many browser sources) is not shown;
  Windows shows it. Windows asks for the *current* media session only (`GetCurrentSession()`), so a paused browser session
  may hide a playing player — not verified. The start-up call into the media service has no time-out (a stalled service
  would delay the tray icon).
- **Wayland.** Requests created after start-up are never flushed, and one transient error switches idle tracking off for the
  session while the tray check box stays enabled (`gxoled_app/src/os/linux/`).
- **Window loops stall the main loop.** While a title-bar drag, a message box, a file dialog or a tray pop-up is open, the
  main loop waits. Since v0.9.0 the render thread draws the frames of animations and widgets itself, so the OLED keeps
  moving, and the modern window's OLED mirror is refreshed from a timer while it is dragged or sized; what still waits
  until the loop runs again: a change of the clock's burn-in position, the media screen's track change, hot-plug
  handling, the classic window's mirror, and the watchdog that restarts a stopped source. Shut-down, restart and log-off
  (`WM_ENDSESSION`) quit GxOled with its *when GxOled closes* action (`session.rs`); the end of the session waits at
  most 4 seconds for it, so if a window loop holds the main loop that long, the last frame can still stay on the OLED.
  `taskkill` without `/F` only closes (hides) a visible settings window; GxOled keeps running.

## Classic settings window (Windows)

- **A fast double-click on a button acts twice** (`BN_DOUBLECLICKED` is not filtered): *Delete* removes the profile and then
  reports that built-in profiles cannot be deleted, *Add GIF* / *Import* can open two dialogs, *Start / Stop GIF* toggles back.
- **Profile lists are loaded when a window is created** and refreshed only after that window's own actions. Delete or import in
  one window, switch the style, and the other window can still list the deleted file; *Use selected* would then start a missing
  profile and *Edit → Save* would recreate it from the default template.
- **Dialogs are not modal** (`MessageBoxW(NULL, …)`, file dialogs without an owner): a second click nests another dialog.
- **Light theme:** labels, radio buttons and check boxes get grey button-face boxes on the white panels.
- **Mixed English / Turkish.** The quit, screen-shift, burn-in and status-icon radios, the OLED panel captions, "Light" / "Dark"
  and the validation errors are English-only; two captions point to *General → Settings window*, which exists only in the modern
  window; the text of the creation dialog ("Future editing tools will live here") is stale; ids 711 / 715 / 717 are dead.
- **AltGr counts as Ctrl** in the shortcuts of both windows (Turkish-Q: AltGr + A / S selects all / saves, then the posted
  character replaces the selection with "æ" / inserts "ß").
- **Selection jumps** to the first row after *Delete* or after saving a built-in profile; a double-click in the list does
  not mean *Use selected* (it does in the modern window).
- **Check boxes can disagree with the settings:** *Start with Windows*, *Screensaver* and *Show media* are auto-check boxes. If the
  main loop rejects the change, the box stays in the wrong state until the next real change.
- **Keyboard:** no `IsDialogMessage`, so Tab does not move between controls and there is no focus rectangle; the mouse wheel
  over the brightness slider is swallowed. The profile editor shares the window procedure, so resizing it re-lays-out the
  settings window and the wheel scrolls the settings page.
- **Profile editor:** opening another profile replaces unsaved text without asking; *Reset* on a custom profile overwrites the
  file; *Format* can push a profile past 64 KiB (the editor counts UTF-16 units, the validator UTF-8 bytes). If the first
  creation of the editor window fails, every retry says "Unable to register editor window".
- **Possible flicker** in the classic OLED preview (drawn straight to the window DC) — unverified.

## Modern settings window

- **Small screens:** at 150 % scaling or more on a 1366 × 768 display the minimum size (800 × 538 logical px) is larger than the
  work area.
- **Editor text box** can flash light colours in dark mode while a modal file dialog is open (`WM_CTLCOLORSTATIC`).
- **Re-entrancy:** `ReleaseCapture()` delivers the click synchronously, so modal dialogs run *inside* it. It works, but code
  placed after it must not assume queued events. If a modal closure panicked, the busy flag would stay set (the fall-back to
  the classic window masks that).
- **Contrast.** Muted text on dark cards is 3.6 : 1, accent text on white and the light-theme green pill are 2.86 : 1, the
  error colour on white is 3.76 : 1 and the hover of the primary button 2.56 : 1 — below WCAG AA (4.5 : 1) in places.
- **Slider keys.** With a slider focused, Home / End / PageUp / PageDown scroll the page. Sliders with a range above 100 move by
  2 (speed by 4) per key press, so odd values — and odd frame numbers of the trim sliders on GIFs over 101 frames — cannot be
  reached with the keyboard.
- **No fallback font.** The embedded Inter subset covers Basic Latin, Latin-1, Latin Extended-A and punctuation. A GIF or
  profile named in Cyrillic, Greek or CJK, an emoji, "€" / "₺" and a localised Windows error text show as blanks or boxes.
- **`fit()` is slow on the first draw of a very long label** (a 120-character name costs about 100 text measurements once and
  the results are never evicted). A first-draw hitch, not a leak.
- **Studio page.** *Open project* and Play / Pause decode a released GIF on the UI thread just to learn whether one exists;
  open errors only reach `eprintln!` (invisible in the windowed build), so the editor shows an empty state without a reason;
  the preview clock restarts while the page is hidden (a GIF added from the tray starts mid-GIF); re-rendering a very long GIF
  runs on the UI thread and could make Windows mark the window "Not responding".
- **Small things:** the keyboard focus ring disappears on the hovered *Quit* button; the editor title is English-only.
- **Internal:** dead layout branches (`Layout::MAX_W`, `two_cols`), 29 of the 85 embedded icons are unused, render tests only prove
  "opaque and not flat" (no test fails if all text disappeared), no tests for `text_width`, `fit` or `Lang::upper`.

## GIF Studio and the engines

- **Thin lines in very large sources alias.** The sampler averages at most 4 × 4 taps per screen pixel; the 480 px working size
  is up to 7.5 × larger than the screen height, so a one-pixel line can flicker. The test that covers the sampler passes because 64 → 8
  and 480 → 8 happen to land on texel borders. Fix: shrink with an area filter before sampling and add a 63 → 8 test.
- **Resize on straight alpha.** GIFs larger than 480 px (and the thumbnails) are resized without premultiplying, so the colour hidden
  under transparent pixels can leak into edges.
- **`GifPreview` loops a play-once GIF** (the *OLED preview* of the live panel when no base station is connected); the OLED layer
  and the Studio previews honour *play once*.
- **Relative project paths** are resolved against the process's working directory, not the project file. The GIF a project names is
  read with `fs::read` after a size check, so a pipe or a file that keeps growing is not bounded.
- **CLI (`gxoled-cli`).** `-x -5` / `-y -5` are rejected by the argument parser; brightness `0` or `11+` and a missing device end in a
  panic (`unwrap`); an image whose extension is missing or unknown panics in `decode_frames`; the *fell behind* message tests the
  time before drawing; `-l 0` with no decoded frame spins a core. The CLI decodes GIFs through `gxoled_draw::decode_frames` (hard
  threshold, none of the Studio limits), not through `gxoled_studio`.
- **HID (hardware behaviour not verified).** A partial draw whose height is not a multiple of 8 carries zero padding rows that can clear
  up to 7 rows below it; `y` is sent unaligned; `h == 0` still sends reports; a failed report blocks the render thread about 385 ms
  (`retry_report`); `probe()` writes through the info handle, which `VOLUME_OSD_HANDOFF.md` says fails on Windows (12E5), so
  `DrawCommand::Probe` probably never works there; debug builds print every received report.
- **Connection errors are swallowed** (`gxoled_lib`: "Failed to connect to USB device" hides *permission denied* on Linux) and
  `Device::connect` builds a new `HidApi` (a full enumeration) every second on the UI thread while waiting for a base station.
- **Text baseline depends on the string.** Line bitmaps are cropped to the ink, so `aaa` and `Aaa` stacked at the same y differ by 2 px
  at size 16 and multi-line blocks get an uneven line pitch.
- **Internal:** dead code in `gxoled_draw` (`try_decode_gif_frames`, `casio_clock_preview`, `LayerId::none`, the `follow_fps` branch,
  public `texter`) and in `gxoled_app` (`media_visible = false` remnants in the clock layout, an unread `media_mode`, stale
  comments and a debug `println!` per menu event); `media_layers` is not cleared when media ends (a harmless message to the render
  thread every second) and the idle `clear_layers()` leaves `time_layers` stale (the clock recovers); two wrong comments in the
  dither tests (the assertions are right).

## Build, CI and packaging

- **Actions are pinned by tag** (`@v7` …), not by commit SHA. `build.yml` is read-only; `release.yml` needs
  `contents: write` for the whole run (since v0.6.2 the checkout no longer leaves the token in `.git/config` while dependency build
  scripts run).
- **Only `release.yml` publishes** (v1.0.0 removed `build.yml`'s legacy `v*` tag job, which would have uploaded the MinGW-built
  `gxoled.exe`, `gxoled-cli.exe` and the Flatpak with no checksums or notes if a tag had been pushed by hand). The official
  Windows EXE is the MSVC build of `release.yml`.
- **MinGW cross-build has no icon or version resource** (`build.rs` decides by the *host* OS). It is a CI build artifact only.
- **The Flatpak build fails** (the *Flatpak build* job of `build.yml`, Linux; inherited from ggoled). Every *Build* run
  since v0.7.0 (runs #73 – #91) failed; in the run whose jobs could be read (#90, `main` of v0.9.0) the Flatpak job was
  the only one that failed — "Process completed with exit code 1" after about 2½ minutes, most likely before the
  application is compiled. Its log could not be read from here (GitHub's pages were rate-limited and its API is closed
  to this session). GxOled Advanced is released for Windows only, so since v1.0.0 the job is marked `continue-on-error`:
  it still runs and shows its result, but no longer turns the whole run red. The Linux code itself compiles and its
  tests pass (`cargo test --workspace` on Linux).
- **No `cargo fmt --check`, no `clippy`, no `rust-version`.** `cargo fmt --check` differs in 491 places today; the code needs Rust 1.88 or
  newer (edition 2024, let-chains). CI applies `-D warnings` (through `setup-rust-toolchain`); `Validate-Windows.ps1` does not.
- **CI duplication:** `actions/cache` on `~/.cargo` and `target` overlaps the cache of `setup-rust-toolchain`, and push + pull-request
  runs everything twice for same-repository branches.
- **Flatpak.** `flatpak/build.sh` clones `flathub/shared-modules` at its moving HEAD and runs `cargo vendor` without `--locked`; the
  metainfo has no `<releases>`, `<url>` or content rating; the sandbox asks for `--device=all`. (Since v0.7.0 `.gitattributes`
  keeps `*.sh` files at LF line endings, so a Windows checkout no longer breaks `build.sh`.)
- **udev rules** use `MODE="0666"` (any local user may talk to the HID device); `TAG+="uaccess"` would be tighter. All six supported
  product IDs are covered since v0.6.2.
- **The embedded Go helper.** Since v0.7.0 it is built reproducibly: CI on Linux fails unless
  `go_animations/gxoled-animations.exe` is byte-identical to the build of the committed source, and the release workflow
  embeds a fresh build of the tagged source. The v0.7.0 release embeds the Windows build, which differs from the committed
  file only in the line endings of the embedded JSON profiles (a Windows checkout turned LF into CRLF; harmless for the
  JSON). `.gitattributes` now keeps `go_animations/` byte-exact on every checkout. Left:
  `gxoled_app/src/go_bridge.rs` reads the whole 4 MB EXE on every start of a source and replaces the extracted copy by
  remove-then-rename (a locked old copy or a virus scanner can make an update fail).
- **Third-party notices** list crates by licence; they do not reproduce each crate's own copyright line (a generated `cargo about`
  bundle would).

## Widgets, visualizer and the rest of v0.7.0

- **The visualizer follows the media session, not the sound.** It shows while Windows reports a media session as
  *playing* (as *Show media metadata* does). Sound without such a session (games, calls, some players) shows no
  visualizer; a paused player that keeps the session "playing" keeps it on. The capture starts on the default output
  device and moves to the loudest output that plays when the default one stays silent for 1.5 seconds; while two
  outputs play at once (e.g. Sonar's *Media* and the headset it mixes into), either can be the one shown.
- **Webcam Mirror:** cameras are chosen by number (1 – 3 in Windows' order), without their names; the rate is fixed at
  15 pictures per second; the conversion to RGB32 is done by Media Foundation in software, which costs some CPU on large
  camera modes (GxOled does not pick a smaller mode). A camera that is already used exclusively by another program, or
  blocked by Windows' camera privacy setting, cannot be opened (one message, back to the clock).
- **Screen Mirror** uses GDI capture (SteelClock's code): protected video shows black; at 30 captures per second on a
  4K display it is noticeably busier than at 10 – 15.
- **Classic settings window:** has Hacker Code (profile list) but not the Widgets page or the visualizer switch (they are
  in the modern window and the tray).
- **Waiting for the base station:** *Start with Windows* now reacts at once, but other switches that need the device
  (brightness, screen shift, GIF start / stop …) are still queued until the base station is found, as in v0.6.2.
- **Sample GIF:** supplied by the maintainer; its origin and licence are not documented in the repository.
- **Not in this release:** third-party plugin packages that add new effects without rebuilding GxOled. (System monitors
  and SteelClock's CPU / GPU / memory / network / disk widgets came in v0.8.0.) See `docs/WIDGETS.md`.

## System monitor, calculator, volume, media styles and animations (v0.8.0 – v0.9.0)

- **CPU temperature and the frame rate need a sensor app.** Windows gives a normal program no CPU temperature; GxOled
  reads it from MSI Afterburner, Core Temp (both since v0.9.0), HWiNFO, AIDA64 or LibreHardwareMonitor /
  OpenHardwareMonitor only while one of them runs with its sharing switched on, and the frame rate from RTSS,
  Afterburner, HWiNFO or AIDA64. Without them those values show `--` — GxOled does not install a kernel driver and does
  not show the ACPI "thermal zone" (on most desktops a fixed, made-up value). HWiNFO's free version switches its shared
  memory off after 12 hours. The sensor names GxOled looks for (Afterburner: "CPU temperature" or "CPU1 temperature" …;
  HWiNFO: "CPU Package", "CPU (Tctl/Tdie)", … "Core Max", the board's "CPU") are the English originals; a sensor that
  is named differently is not found. Which sensor of several is used is GxOled's choice, not the user's. The Afterburner
  and Core Temp layouts were written from their published SDK headers and tested with constructed data only.
- **FPS only for the window in front:** RTSS also measures browsers and chat apps; GxOled shows the frame rate only
  when the program in the foreground is one RTSS measures, so a game on a second monitor while you type elsewhere
  shows `--`.
- **CPUID HWMonitor is not supported**: it has no interface other programs can read (no shared memory, no web server).
- **GPU load without NVIDIA** comes from Windows' "GPU Engine" counters: the 3D engines' use summed over all programs
  (like Task Manager's "3D" graph), capped at 100 %. It can differ from the vendor tool's figure, and with several GPUs
  (e.g. integrated + dedicated) it adds them up. GPU temperature needs NVIDIA's or AMD's driver, or a sensor app. With
  NVML, the first GPU it lists is used; with ADL, the first Radeon graphics card, else the integrated Radeon GPU. Intel
  GPUs get no temperature without a sensor app.
- **LibreHardwareMonitor:** GxOled asks its web server on `127.0.0.1:8085` (fixed port). A server on another port is
  not found; while it does not answer, GxOled asks again only every 10 seconds.
- **Calculator keypad capture:** while it runs, the numeric keypad is the calculator's in every app (that is the point,
  but a spreadsheet user may be surprised; switch *Capture the numeric keypad* off). With Num Lock off the keypad sends
  arrow keys, which the calculator ignores. Ctrl+Insert (off by default) is "copy" in some apps. A program that runs
  as administrator does not pass its keys to a hook of a normal program, so the keypad stays with that program.
- **Media progress** comes from Windows' media session. VLC 3 does not report to it; players that report no position
  show an empty bar. The position is extrapolated between the player's updates (rate clamped to 0.25 – 4 ×), so after a
  seek the bar can lag for a moment until the player reports again.
- **Not recreated from OLED_Customizer:** `widget_89` (Spectrum Ticker). Its fonts (DS-Digital, Verdana Bold, Munro
  Small) are not used — the designs are drawn with open fonts at the same pixel sizes, placed so that the text lands
  on the same rows as in the original's preview; letters can be a pixel or two narrower or wider than Verdana's, and
  the seven-segment digits are GxOled's own drawing — and the battery icon was left out on request. Monochrome Bold (*Big Bold* before v1.0.0) puts
  AM / PM 4 rows higher than the original (inside the block that is placed on the screen); Clean Digital shows AM / PM
  although the original does so only without seconds (GxOled always shows them).
- **NVML on laptops with switchable graphics** (an assumption, not measured): asking the NVIDIA driver for the GPU
  temperature once a second may keep a sleeping NVIDIA GPU awake and cost battery. The same may hold for ADL and a
  Radeon graphics card in a laptop. Stop the System Monitor on battery if that matters.
- **Profiles from SteelClock:** widgets that need the internet or read other programs (weather, Telegram, Spotify,
  hwmon, clipboard …) are removed on import and named. **Lottie** JSON files are not SteelClock profiles; convert one to
  a GIF for GIF Studio. A new effect still needs new code in the helper.
- **Classic settings window:** has the clock styles and every animation (in its profile list), but not the media
  styles or the widgets (modern window and tray only).
- **Volume widget (v0.9.0):** shows the default output device of the *console* role (what the Windows volume flyout
  shows); a program routed to another device is not measured. The meter is Windows' peak meter of that device: with
  exclusive-mode audio (some games, ASIO) it can stay low. A change of the default device is followed within a second.
- **Pixel shift and full-screen frames:** the *High* shift moves every frame up to 4 px. GxOled's own widget screens
  (System Monitor, Calculator, Volume) keep 4 px clear of the edges since v0.9.0; SteelClock animations, imported
  profiles, the Screen / Webcam Mirror and the clock designs that use the whole width can lose up to 4 px at an edge in
  some shift phases. *Low* (1 px) or *Off* avoids it.
- **Battery indicator:** the byte layout (headset steps, spare steps, headset state 0x01 off / 0x02 cable / 0x08 on)
  comes from community reverse engineering (HeadsetControl, arctis-control) and was checked on one Arctis Nova Pro
  Wireless; the wired base stations have no spare battery, and the Nova Elite was not tested. The setting is in the
  modern window and the tray menu, not in the classic window. It covers what the two top corners hold on the screen
  underneath (the start or end of a long title, the top of a clock design), and it does not take part in the OLED
  shift: in *Always* its pixels stay lit in place, as on the stock screen.

## Release page

A Claude session can create a release but cannot edit or delete one (the GitHub API answers 403). The older releases `v0.6.1`, `v0.6.0`
and `v0.5.3` therefore keep their long descriptions until the owner replaces them:

```
gh release edit v0.6.1 --notes-file release-notes/v0.6.1.md
gh release edit v0.6.0 --notes-file release-notes/v0.6.0.md
gh release edit v0.5.3 --notes-file release-notes/v0.5.3.md
```

(or `gh release delete <tag>` — the tags and release branches stay). The repository description, topics and the social preview picture
(`docs/images/social-preview.png`, 1280 × 640) are also settings of the owner's GitHub account.

## Not verified on real hardware

Everything on this page and in the changelog was compiled and unit-tested (Linux; Windows in CI) or type-checked, never run on a PC with
a SteelSeries base station. Specifically **not** verified: how the new icons look in the tray, taskbar, title bars and Explorer (125 – 200 %
scaling included); the red tray icon and its tooltip when the DAC is unplugged; GIF and animation speed on the real OLED (the figures come
from a model of the render loop); the supervised Go helper with a bad profile; the *Start with Windows* repair; the minimised-window
behaviour; the movement of the two fixed clock styles on the real panel; v0.7.0's visualizer with real music, the screen and webcam
mirrors on a real desktop and camera (the owner has since reported that both mirrors work), the welcome GIF on a first start and the *Start with Windows* switch through a real sign-in; everything new in v0.8.0
on the real OLED and with real software: the six clock designs and the Casio thumbnail, the media styles with real players (YouTube,
Netflix, Spotify, VLC), the system monitor with each sensor app (HWiNFO, AIDA64, LibreHardwareMonitor, RTSS), NVML on a real NVIDIA card,
the GPU counters on AMD / Intel, the calculator's keypad hook and Ctrl+Insert, the new animations and presets on the panel, and the
renamed profiles and GIF Studio's *Remove* button on a real desktop; everything new in v0.9.0 on the real OLED and with real software:
the ten new animations, the Segment clock style, the Volume widget with real audio devices, MSI Afterburner and Core Temp as CPU
temperature sources, the OLED and mirror during a window drag, the red trash button in GIF Studio; everything changed in v1.0.0
on a real desktop: the new clock order in the gallery, tray and classic window, the trash can next to Play / Pause, the
new defaults (Centered Studio, 30 fps), the media setting surviving a sign-in, and the main loop's slower idle pace while
an animation or widget runs; file dialogs, DPI changes between monitors, DWM caption colours and the
native text control on a real desktop; the Nova Elite (`2244`, unofficial) and the Windows information-collection writes; the OSD hand-off
timing. GGIF-Studio's own repository could not be fetched during the audit, so "faithful to GGIF-Studio" rests on the documented option set
and algorithm, not on a line-by-line comparison.

If something here bites you, please open an issue on GitHub and say which window (classic / modern), which base station and whether it
was a fresh start.
