# Settings window (modern interface, v0.5.3; the only one since v1.1.0)

Since v0.5.3 the settings windows have a modern look (sidebar, cards, a live 128 × 64 OLED mirror). It is the *look*
of the windows, not the application: Rust is still the only OLED writer, the window's controls send the same
`MenuEvent`s as the tray menu, and profile files, config keys and GIF handling are shared. **v1.1.0 removed the classic
Win32 window** (until then it could be chosen as *Classic* and was the fall-back); its place on the General page is
taken by the themes. The key `ui_style` of older settings files is ignored, and so are `--classic-ui` / `--modern-ui`.

## Themes (v1.1.0)

**General → Theme** shows every theme as a small picture of the window in its colours; a click switches at once and
is saved (`theme = "Arctic"` in `%APPDATA%\GxOled\config.toml`, the names below without spaces):

| Theme | Look |
| --- | --- |
| **Dark** (default) | Near-black surfaces, orange accent — the design reference |
| **Light** | White and light grey, orange accent |
| **OLED Black** (`Black`) | Pure black surfaces, orange accent: the window disappears into a dark room like the OLED itself |
| **Arctic** | Deep navy, ice-blue accent with dark text on it |
| **Crimson** | Warm near-black, red accent |
| **Violet** | Dark plum, lavender accent with dark text on it |
| **Sand** | Warm paper tones, burnt-orange accent |

Every theme keeps the same colour roles, so each control works in all of them; a test checks that no theme is harder
to read than Dark and Light (text, secondary text, hints and text on the accent, WCAG contrast). The Windows title bar
follows the theme (dark or light frame, caption colour on Windows 11), and so does the profile editor's text box.

**Türkçe özet:** Klasik ayar penceresi v1.1.0'da kaldırıldı; yerini *Genel → Tema* aldı: Koyu (varsayılan), Açık,
OLED Siyah, Arktik, Kızıl, Mor ve Kum. Seçim anında uygulanır ve kaydedilir.

**If the window fails:** a panic inside the interface never takes GxOled down. It is caught, the window is not used
again in this session, a message says so once, and the tray menu keeps working; restarting GxOled tries again.

## Behaviour worth knowing

* **Resizing zooms, it does not re-flow.** The settings window is always laid out for a 1450-unit-wide design and
  the whole picture is scaled to the window width (no lower or upper limit; the window opens at 1015 × 682 and the minimum size is 800 × 538).
  Every card, icon and caption keeps its place and proportions; a window that is too short for a page scrolls
  vertically. (`gxoled_ui::Ui::scale_for`, covered by `layout_is_identical_at_every_window_size`.)
* **The OLED mirror shows the real screen.** The render thread hands every frame it composes (clock, GIF, media text,
  notification, OLED pixel shift, Go animation) to the window. The panel is titled *Live OLED* while those frames
  are real, so a GIF appears when it is started and disappears when it is stopped, exactly as on the device. When no
  device frame exists (base station disconnected, or showing its own volume screen) it shows what the configured GIF
  or clock would look like and the panel is titled *OLED preview*.
* **Nothing runs for a window nobody sees.** The mirror, the editor previews and the pixel buffers exist only while a
  settings window can be seen — shown and **not minimised** (since v0.6.2; Windows still calls a minimised window
  "visible", so v0.6.1 kept working for it). When it is closed or minimised the buffers are freed (they are rebuilt in
  about 15 ms when it is shown or restored), the previews stop, a decoded GIF is dropped and the main loop falls back
  from a 10 ms to a 50 ms rhythm (it still wakes exactly at each full second for the OLED clock). On Windows the
  working set is trimmed afterwards. See the CHANGELOG entry "lower resource use" (v0.6.1) for the figures and for
  what is *not* measured.
* **The header shows the connection.** A green dot and the real model name (*Arctis Nova Pro Wired*, *… Wireless (Xbox)*,
  *Nova Elite*, …) while a base station is connected, a grey dot and *Waiting for device…* otherwise (v0.6.2; the dot used to stay green after the base station was unplugged).
* **General → Settings Summary** lists the choices made on that page (opening mode, language, theme, start with
  Windows, what happens when GxOled closes). It is read-only; the controls are the cards on the left.

## What is where

| Part | Location | OS dependency |
| --- | --- | --- |
| UI toolkit: model, layout, SVG scene, interaction state machine, `resvg` rendering | `gxoled_ui/` | none (runs and is tested on Linux) |
| Win32 host: window class, input, DPI, DWM title-bar colours, native text control of the editor | `gxoled_app/src/modern_window.rs` | Windows (`windows-sys`) |
| Bridge: control ids → `MenuEvent`, profile list/editor logic, OLED mirror, list of audio outputs | `gxoled_app/src/modern_ui.rs` | Windows |
| The application's one door to the window; a failure is caught and reported once | `gxoled_app/src/settings_ui.rs` | Windows |
| Message pump, tray-click hook, links, message boxes, donation QR code (v1.1.0, from the classic window) | `gxoled_app/src/shell.rs` | Windows |
| The profile list and profile files (v1.1.0, from the classic window) | `gxoled_app/src/profile_files.rs` | Windows |
| Themes | `gxoled_ui/src/theme.rs` (`ThemeId`, one `Palette` per theme) | none |
| Frame tap, shared clock composition, device-free GIF preview | `gxoled_draw/src/lib.rs` (`DrawDevice::latest_frame`, `clock_screen`, `GifPreview`) | none |

Rendering: each window is described as SVG (generated in Rust), rasterised by `resvg` with embedded Inter fonts and
inlined Lucide icons, and blitted with `StretchDIBits`. The live OLED mirror and the QR code are raster overlays
blitted nearest-neighbour. Repaints are event-driven; the OLED mirror updates only its own rectangle.

## Verification status

| Level | What |
| --- | --- |
| Unit-tested | `gxoled_ui`: layout (including identical layout at every window size, both languages), hit testing, keyboard/mouse/scroll/slider/profile-list behaviour, editor surface. `gxoled_draw`: every clock style renders, styles differ, the clock follows the time and the burn-in offset, the GIF preview timing. `gxoled_app`: control-id → event table, config snapshot, volume-time choices, version label, clock placement, status-icon rules, config-file and start-up-entry handling. The `gxoled_ui`, `gxoled_draw`, `gxoled_studio` and `gxoled_lib` tests run in the Linux and the Windows CI job; the `gxoled_app` tests run in the Windows job (on Linux they need `--features gxoled_app/sdl3-static`, which builds SDL3 and needs `cmake` and the X11 development packages). |
| Rendered and reviewed | All pages and the editor, English and Turkish, at several sizes/DPIs (PNG review on Linux); since v1.1.0 every page in all seven themes (a test renders them). |
| Compiled on Windows | Windows MSVC `cargo check`, `cargo test`, `cargo build` in CI for the commit named in the release notes. |
| **Not verified on a physical PC/base station** | Window creation/behaviour on a real desktop, DPI changes between monitors, DWM caption colours (Windows 11), the native text control of the editor, modal file dialogs, repaint cost while hovering, the live OLED mirror against a real base station (the frame tap is plain code but only runs with a device). |

## Not in the modern interface (yet)

* A custom (frameless) title bar — the native frame is used and coloured through DWM.
* Layers, text layers and a timeline in GIF Studio (see [`GIF-STUDIO.md`](GIF-STUDIO.md)).

## Third-party material

See [`../THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md).

## GIF Studio page (v0.6.0)

The *GIF Studio* page contains the GIF editor described in [`GIF-STUDIO.md`](GIF-STUDIO.md). Its two previews (source and OLED result) are separate raster regions that are repainted on their own (`Ui::live_rects_px`), like the *Live OLED* mirror, so animating them does not re-render the page.

## Widgets page and Media page (v0.7.0 – v1.1.0)

The sidebar has an eighth page, *Widgets* (*Eklentiler*), between *Media* and *About*: Screen Mirror and Webcam Mirror
(v0.7.0), System Monitor and Calculator (v0.8.0), Volume (v0.9.0), each with its settings as chips, a start / stop button and a
*Running* badge; the monitor's layouts are shown as small OLED pictures and the calculator has an on-screen keypad. The *Media* page
has the *Audio Visualizer* switch, since v0.8.0 a gallery of media styles and since v1.1.0 the *Audio source* card
(*Automatic* follows the output that plays; *Manual* lists the outputs of the PC, listed again every 3 s while the page
is on screen). The *Display* page has the *Battery indicator* card since v1.1.0. The clock gallery shows each style as
the real OLED picture, in one order shared with the tray (`ConfigClockStyle::ALL`, v1.0.0). While the window is dragged or sized, Windows runs its own message loop; since v0.9.0 a timer
in that loop keeps the *Live OLED* mirror moving (`Hooks::on_modal_tick`). Everything is described in
[`WIDGETS.md`](WIDGETS.md).
