# README pictures

Every picture of the README is drawn by GxOled's own code and regenerated with one command:

```sh
python3 tools/make_readme_images.py
```

It needs Rust (cargo), Go and Pillow, and writes:

| File | What it is |
| --- | --- |
| `docs/images/gxoled-advanced-main.gif` | The tour of the settings window at the top of the README (900 px wide) |
| `docs/images/gallery/01.png` … `09.png` | The settings window pages: General (with the theme gallery), Clock, Animations, GIF Studio, Media, Widgets, Display (scrolled to the battery indicator), About, and the Media page in the Arctic theme in Turkish, with the list of audio outputs |
| `docs/images/oled/clock-*.png` | The 12 clock styles |
| `docs/images/oled/anim-*.gif` | The 19 animations |
| `docs/images/oled/monitor-*.png`, `calculator.png`, `volume.gif`, `media-*.png`, `gif-studio-sample.gif` | The widget, media and GIF Studio screens |
| `docs/images/oled/battery-clock.png`, `battery-animation.gif` | The battery indicator over a clock and over an animation (v1.1.0) |
| `docs/images/oled-slideshow.gif` | All OLED screens one after the other, with their names |

How they are made:

- The settings window pages come from the interface code itself (crate `gxoled_ui`), rendered without a window by
  `gxoled_ui/examples/readme_shots.rs`. Its model is filled the way the application fills it for a default settings
  file (`gxoled_app/src/modern_ui.rs`, `snapshot` and `thumbnails`); the frame Windows draws around the window is
  not part of the picture.
- The clocks, the media screens, the System Monitor, the calculator, the volume widget and GIF Studio's sample come
  from `gxoled_draw` and `gxoled_studio`, through the same example.
- The animations are frames of the Go helper (`go_animations`, built for the host) at the refresh rate of their
  profiles.
- The script only frames, scales and encodes them (Pillow): an OLED is shown twice its size (three times in the
  slideshow) in a dark bezel.

Keep the files small — every visitor of the README loads them: the whole set is about 6.5 MB. A picture made by hand
can replace any of the files, but it is overwritten the next time the script runs.

