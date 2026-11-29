# Widgets, Audio Visualizer and Hacker Code (v0.7.0)

## Where things are

| Feature | Page | Source of the frames | Owns the OLED |
| --- | --- | --- | --- |
| **Screen Mirror** | Widgets | embedded Go helper, SteelClock `screen_mirror` | yes, until stopped |
| **Webcam Mirror** | Widgets | GxOled (`gxoled_app/src/webcam.rs`), Media Foundation | yes, until stopped |
| **Audio Visualizer** | Media | embedded Go helper, SteelClock `audio_visualizer` | while media plays |
| **Hacker Code** | Animations | embedded Go helper, SteelClock `hacker_code` | yes, like every animation |

One source shows at a time. A widget, an animation and a playing GIF exclude each other (starting one stops the
others; choosing a clock style stops them). The visualizer is part of the media display: it never interrupts a GIF,
an animation or a widget. The screensaver (idle) stops every source and releases the camera; it starts again when you
come back. Burn-in protection stays with GxOled: *OLED screen shift* applies to every source as before.

The tray has the same choices: *Widgets* (Off / Clock, Screen Mirror, Webcam Mirror), *Audio visualizer while media
plays*, and *Hacker Code* under *Animation → SteelClock 128x64*. The classic settings window has Hacker Code in its
profile list; the widgets and the visualizer switch are in the modern window and the tray only.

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
on, a new track shows title and artist for 5 seconds, then the visualizer. Sound that does not come from a media
session (a game, a video call) shows no visualizer, because nothing reports "playing".

## Profiles: what works without code

A profile is SteelClock JSON (128 × 64, `refresh_rate_ms` 10 – 1000). Since v0.7.0 it may hold up to 8 widgets of the
animation types `matrix`, `hyperspace`, `starwars_intro`, `game_of_life` and `hacker_code`, each with its own
`position` (`x`, `y`, `w`, `h`, `z`), clipped to the screen; a widget with `"style": {"background": -1}` is
transparent (its black pixels leave the layers below visible). The first widget decides which animation the profile
belongs to. Example — Game of Life with Hacker Code in the lower right corner:

```json
{
  "refresh_rate_ms": 33,
  "display": {"width": 128, "height": 64, "background": 0},
  "widgets": [
    {"type": "game_of_life", "position": {"x": 0, "y": 0, "w": 128, "h": 64, "z": 0}},
    {"type": "hacker_code", "position": {"x": 64, "y": 32, "w": 64, "h": 32, "z": 1}, "text": {"font": "3x5"}}
  ]
}
```

A `text.font` must be a font **name** — a bitmap font (`3x5`, `5x7`, `pixel3x5`, `pixel5x7`) or a font installed in
Windows (`consolas`, `arial` …) — never a path.

Refused (by the Animations editor / import and again by the helper): font paths, other widget types, `screen_mirror` and
`audio_visualizer` inside an animation profile (they read the screen or the sound and run only from their own page),
more than 8 widgets, sizes above 512 px, files above 64 KiB.

## What a JSON file cannot do

A JSON profile only chooses and arranges widgets that are compiled into the helper. A new effect (a new algorithm)
needs new code, and v0.7.0 has **no** plugin runtime that could load such code without a new GxOled build. The
suggested design for that — a sandboxed WebAssembly plugin with a versioned interface, a manifest with declared
capabilities, user approval and typed host data providers for CPU / GPU / memory / network / disk monitors — was not
implemented in this release. The Widgets page is where such monitors are planned to appear.

## Türkçe özet

- **Eklentiler** sekmesi: *Ekran yansıtma* (SteelClock'un `screen_mirror` eklentisi) ve *Webcam yansıtma* (GxOled'in
  kendi kodu, Media Foundation). Biri çalışırken OLED onundur; animasyon, GIF veya saat seçince durur, ekran koruyucuda
  kamera bırakılır. Kamera yalnızca eklenti çalışırken açıktır; görüntü kaydedilmez, gönderilmez.
- **Medya** sekmesi: *Ses görselleştirici* (varsayılan açık). Müzik çalarken (Windows medya oturumu "çalıyor" derken)
  sesin spektrumunu gösterir. *Medya bilgilerini göster* de açıksa yeni parçada önce 5 saniye başlık ve sanatçı görünür.
- **Animasyonlar**: *Hacker Code* diğer animasyonlar gibi listede ve tepsi menüsünde.
- JSON profil yalnızca uygulamada derlenmiş olan eklentileri seçip yerleştirebilir (en çok 8 katman). Yeni bir efekt
  için yeni kod gerekir; derlemeden eklenti yükleyen bir eklenti sistemi bu sürümde yoktur.
