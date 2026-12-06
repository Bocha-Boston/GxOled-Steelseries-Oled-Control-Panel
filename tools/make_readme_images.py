#!/usr/bin/env python3
"""Regenerate the README pictures with the application's own drawing code.

Nothing here is drawn by hand: the settings window pages come from the interface code (crate ``gxoled_ui``), the
OLED pictures from ``gxoled_draw`` / ``gxoled_studio`` (both through ``gxoled_ui/examples/readme_shots.rs``) and the
animations from the Go helper itself. This script only frames, scales and encodes them.

    python3 tools/make_readme_images.py

Needs Rust (cargo), Go and Pillow. Writes:

- ``docs/images/gxoled-advanced-main.gif``  a tour of the settings window (top of the README)
- ``docs/images/gallery/01.png`` … ``09.png``  the settings window pages
- ``docs/images/oled/*.png|gif``  every clock, animation, widget and media screen, the GIF Studio sample and the
  battery indicator
- ``docs/images/oled-slideshow.gif``  all of them, one after the other, with their names
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
IMAGES = ROOT / "docs" / "images"
OLED_DIR = IMAGES / "oled"
FONTS = ROOT / "gxoled_ui" / "fonts"

# (helper name, title, warm-up frames skipped, frames kept, keep every n-th frame)
ANIMATIONS = [
    ("matrix", "Matrix Rain", 60, 90, 1),
    ("hyperspace", "Hyperspace", 30, 90, 1),
    ("starwars", "Star Wars Intro", 40, 70, 1),
    ("life", "Game of Life", 80, 40, 1),
    ("hacker", "Hacker Code", 30, 100, 1),
    ("fire", "Fire", 30, 80, 1),
    ("snow", "Snowfall", 200, 80, 1),
    ("pong", "Pong", 40, 120, 1),
    ("bounce", "Bounce", 10, 80, 1),
    ("fireworks", "Fireworks", 40, 120, 1),
    ("snake", "Snake", 30, 120, 1),
    ("breakout", "Breakout", 60, 200, 2),
    ("blocks", "Falling Blocks", 100, 100, 1),
    ("plasma", "Plasma", 10, 80, 1),
    ("wireframe", "3D Wireframe", 10, 120, 1),
    ("rain", "Rain", 40, 90, 1),
    ("lava", "Lava Lamp", 40, 80, 1),
    ("maze", "Maze", 0, 300, 3),
    ("aquarium", "Aquarium", 40, 100, 1),
]

# The profiles' refresh rates (go_animations/profiles/128x64).
REFRESH_MS = {
    "matrix": 33, "hyperspace": 33, "starwars": 50, "life": 100, "hacker": 30, "fire": 40, "snow": 40, "pong": 25,
    "bounce": 40, "fireworks": 33, "snake": 70, "breakout": 20, "blocks": 60, "plasma": 40, "wireframe": 33,
    "rain": 33, "lava": 50, "maze": 30, "aquarium": 40,
}

CLOCKS = [
    ("digital-standard", "Digital Standard"),
    ("digital-big", "Digital Big"),
    ("monochrome-bold", "Monochrome Bold"),
    ("segment", "Segment"),
    ("casio-digital-dial", "Casio Digital Dial"),
    ("analog-round", "Analog Round"),
    ("analog-square", "Analog Square"),
    ("modern-round", "Modern Round"),
    ("modern-square", "Modern Square"),
    ("clean-digital", "Clean Digital"),
    ("left-calendar", "Left Calendar"),
    ("right-calendar", "Right Calendar"),
]
MEDIA = [("media-classic", "Classic"), ("media-modern-card", "Modern Card"), ("media-centered-studio", "Centered Studio")]
MONITORS = [
    ("monitor-three-columns", "3 columns"),
    ("monitor-meter-bars", "Meter bars"),
    ("monitor-compact-split", "Compact split"),
    ("monitor-history", "History graphs"),
]
PAGES = [  # gallery slot, ui frame set, caption
    ("01", "general", "General"),
    ("02", "clock", "Clock"),
    ("03", "animations", "Animations"),
    ("04", "gif-studio", "GIF Studio"),
    ("05", "media", "Media"),
    ("06", "widgets", "Widgets"),
    ("07", "display", "Display"),
    ("08", "about", "About"),
    ("09", "media-arctic-tr", "Arctic theme, Türkçe"),
]

LIT = (240, 240, 236)
BEZEL = (16, 16, 18)
EDGE = (46, 46, 52)
TITLE = (245, 245, 245)
SUB = (150, 150, 158)
ACCENT = (255, 107, 0)
PAD = 12


def run(cmd: list[str], cwd: Path, **kw) -> subprocess.CompletedProcess:
    print("+", " ".join(cmd), flush=True)
    return subprocess.run(cmd, cwd=cwd, check=True, **kw)


# ───────────────────────── reading the raw output ─────────────────────────


def go_frames(data: bytes) -> list[bytes]:
    """1,024-byte MSB-first frames of the Go helper → 8,192 bytes of 0 / 1 each."""
    out = []
    for i in range(0, len(data) - 1023, 1024):
        f = data[i : i + 1024]
        out.append(bytes((f[p >> 3] >> (7 - (p & 7))) & 1 for p in range(128 * 64)))
    return out


def oled_frames(directory: Path) -> dict[str, tuple[list[bytes], int]]:
    frames = {}
    for line in (directory / "manifest.tsv").read_text().splitlines():
        name, count, delay = line.split("\t")
        data = (directory / f"{name}.bits").read_bytes()
        frames[name] = ([data[i * 8192 : (i + 1) * 8192] for i in range(int(count))], int(delay))
    return frames


def ui_frames(directory: Path, name: str, limit: int | None = None) -> list[Image.Image]:
    """The frames of one page (read on demand: a page is about 4 MB per frame)."""
    for line in (directory / "manifest.tsv").read_text().splitlines():
        entry, w, h, count, _ = line.split("\t")
        if entry != name:
            continue
        w, h, size = int(w), int(h), int(w) * int(h) * 4
        frames = []
        with open(directory / f"{name}.rgba", "rb") as f:
            for _ in range(min(int(count), limit or int(count))):
                frames.append(Image.frombytes("RGBA", (w, h), f.read(size)).convert("RGB"))
        return frames
    raise KeyError(name)


# ───────────────────────── pictures ─────────────────────────


def font(weight: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONTS / f"Inter-{weight}.otf"), size)


def rounded_mask(size: tuple[int, int], radius: int) -> Image.Image:
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] - 1, size[1] - 1), radius, fill=255)
    return mask


def screen(bits: bytes, scale: int) -> Image.Image:
    """The 128 × 64 frame, `scale` times, lit pixels in OLED white."""
    mono = Image.frombytes("L", (128, 64), bytes(b * 255 for b in bits)).resize((128 * scale, 64 * scale), Image.NEAREST)
    out = Image.new("RGB", mono.size, (0, 0, 0))
    out.paste(LIT, mask=mono)
    return out


def tile(bits: bytes, scale: int = 2, caption: str | None = None, counter: str | None = None) -> Image.Image:
    """The OLED in a dark bezel with rounded corners (RGBA); with a caption band for the slideshow."""
    sw, sh = 128 * scale, 64 * scale
    band = 46 if caption else 0
    w, h = sw + 2 * PAD, sh + 2 * PAD + band
    card = Image.new("RGBA", (w, h), BEZEL + (255,))
    draw = ImageDraw.Draw(card)
    draw.rounded_rectangle((0, 0, w - 1, h - 1), 16, outline=EDGE, width=1)
    card.paste(screen(bits, scale), (PAD, PAD))
    if caption:
        category, _, name = caption.partition(" · ")
        x, y = PAD + 2, sh + 2 * PAD + 4
        draw.text((x, y), category.upper(), font=font("SemiBold", 12), fill=ACCENT)
        draw.text((x, y + 17), name, font=font("SemiBold", 17), fill=TITLE)
        if counter:
            f = font("Medium", 13)
            draw.text((w - PAD - 2 - draw.textlength(counter, font=f), y + 21), counter, font=f, fill=SUB)
    card.putalpha(rounded_mask(card.size, 16))
    return card


# A fixed palette for every OLED GIF: transparent corners, black, OLED white, the bezel, the edge, the caption colours
# and a few steps between the bezel and them, for smoother text.
PALETTE_COLORS = [(255, 0, 255), (0, 0, 0), LIT, BEZEL, EDGE, TITLE, SUB, ACCENT, (72, 72, 78), (120, 120, 126), (190, 190, 194), (120, 56, 10), (190, 84, 6)]


def to_palette(card: Image.Image) -> Image.Image:
    """RGBA card → P image with PALETTE_COLORS (anti-aliased caption text snaps to the nearest colour)."""
    pal = Image.new("P", (1, 1))
    flat = [c for rgb in PALETTE_COLORS for c in rgb] + [0, 0, 0] * (256 - len(PALETTE_COLORS))
    pal.putpalette(flat)
    rgb = Image.new("RGB", card.size, PALETTE_COLORS[0])
    rgb.paste(card, mask=card.getchannel("A").point(lambda a: 255 if a >= 128 else 0))
    return rgb.quantize(palette=pal, dither=Image.Dither.NONE)


def save_gif(path: Path, frames: list[Image.Image], delays: list[int] | int) -> None:
    if isinstance(delays, int):
        delays = [delays] * len(frames)
    # Browsers stretch delays under 20 ms; GIF counts in 10 ms.
    delays = [max(20, round(d / 10) * 10) for d in delays]
    # Each frame is stored as the rectangle that changed (the corners never change, so they stay transparent).
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=delays, loop=0, transparency=0, optimize=False)


def save_png(path: Path, card: Image.Image) -> None:
    card.save(path, optimize=True)


def window_shot(frame: Image.Image) -> Image.Image:
    """A settings window page with rounded corners and a soft shadow, on a transparent background."""
    from PIL import ImageFilter

    m, r = 28, 14
    w, h = frame.size
    mask = Image.new("L", (w + 2 * m, h + 2 * m), 0)
    ImageDraw.Draw(mask).rounded_rectangle((m, m + 6, m + w - 1, m + h + 5), r, fill=120)
    shot = Image.new("RGBA", mask.size, (0, 0, 0, 0))
    shot.putalpha(mask.filter(ImageFilter.GaussianBlur(12)))
    page = frame.convert("RGBA")
    page.putalpha(rounded_mask(frame.size, r))
    shot.alpha_composite(page, (m, m))
    return shot


# ───────────────────────── main ─────────────────────────


def main() -> int:
    for tool in ("cargo", "go"):
        if shutil.which(tool) is None:
            print(f"{tool} is needed", file=sys.stderr)
            return 1
    tmp = Path(tempfile.mkdtemp(prefix="gxoled-readme-"))
    try:
        exe = tmp / ("renderer.exe" if os.name == "nt" else "renderer")
        run(["go", "build", "-trimpath", "-o", str(exe), "./cmd/renderer"], ROOT / "go_animations", env={**os.environ, "CGO_ENABLED": "0"})
        go_dir = tmp / "go"
        go_dir.mkdir()
        anims: dict[str, list[bytes]] = {}
        for name, _, skip, keep, every in ANIMATIONS:
            raw = run([str(exe), "--animation", name, "--frames", str(skip + keep)], tmp, capture_output=True).stdout
            (go_dir / f"{name}.raw").write_bytes(raw)
            anims[name] = go_frames(raw)[skip:][::every]
        run(["cargo", "run", "--release", "--locked", "-p", "gxoled_ui", "--example", "readme_shots", "--", str(tmp / "shots"), str(go_dir)], ROOT)
        oled = oled_frames(tmp / "shots" / "oled")
        ui_dir = tmp / "shots" / "ui"

        OLED_DIR.mkdir(parents=True, exist_ok=True)
        for old in OLED_DIR.glob("*"):
            old.unlink()

        # Single pictures for the README gallery.
        for slug, _ in CLOCKS:
            save_png(OLED_DIR / f"clock-{slug}.png", tile(oled[f"clock-{slug}"][0][0]))
        for slug, _ in MEDIA + MONITORS:
            save_png(OLED_DIR / f"{slug}.png", tile(oled[slug][0][0]))
        calc, _ = oled["calculator"]
        save_png(OLED_DIR / "calculator.png", tile(calc[-1]))
        for slug, delay_scale in (("volume", 1), ("gif-studio-sample", 1), ("battery-animation", 1)):
            frames, delay = oled[slug]
            save_gif(OLED_DIR / f"{slug}.gif", [to_palette(tile(f)) for f in frames], delay * delay_scale)
        save_png(OLED_DIR / "battery-clock.png", tile(oled["battery-clock"][0][0]))
        for name, _, _, _, every in ANIMATIONS:
            save_gif(OLED_DIR / f"anim-{name}.gif", [to_palette(tile(f)) for f in anims[name]], REFRESH_MS[name] * every)

        # The slideshow: everything, with its name.
        slides: list[tuple[str, list[bytes], list[int]]] = []
        for slug, title in CLOCKS:
            frames, _ = oled[f"clock-{slug}"]
            slides.append((f"Clock · {title}", frames[:2], [700, 700]))
        for slug, title in MEDIA:
            frames, delay = oled[slug]
            slides.append((f"Media · {title}", frames[::2][:15], [delay * 2] * 15))
        for slug, title in MONITORS:
            frames, _ = oled[slug]
            slides.append((f"System Monitor · {title}", frames[:2], [700, 700]))
        slides.append(("Widget · Calculator", calc, [350] * (len(calc) - 1) + [1200]))
        frames, delay = oled["volume"]
        slides.append(("Widget · Volume", frames[:50], [delay] * 50))
        frames, delay = oled["gif-studio-sample"]
        slides.append(("GIF Studio · Sample GIF", frames, [delay] * len(frames)))
        frames, _ = oled["battery-clock"]
        slides.append(("Battery indicator · over a clock", frames[:2], [900, 900]))
        frames, delay = oled["battery-animation"]
        slides.append(("Battery indicator · over an animation", frames, [delay] * len(frames)))
        for name, title, _, _, every in ANIMATIONS:
            frames = anims[name][: max(1, 1800 // (REFRESH_MS[name] * every))]
            slides.append((f"Animation · {title}", frames, [REFRESH_MS[name] * every] * len(frames)))
        pictures, delays = [], []
        for i, (caption, frames, frame_delays) in enumerate(slides):
            for f, d in zip(frames, frame_delays):
                pictures.append(to_palette(tile(f, 3, caption, f"{i + 1} / {len(slides)}")))
                delays.append(d)
        save_gif(IMAGES / "oled-slideshow.gif", pictures, delays)

        # The settings window: gallery pictures and the tour.
        for slot, name, _ in PAGES:
            save_png(IMAGES / "gallery" / f"{slot}.png", window_shot(ui_frames(ui_dir, name, 1)[0]))
        tour_w = 900
        tour, tour_delays, page_starts = [], [], []
        for name, count, hold in (
            ("clock", 4, 1000),
            ("animations", 40, 66),
            ("gif-studio", 36, 60),
            ("media", 6, 500),
            ("widgets", 3, 1000),
            ("display", 1, 2200),
            ("general", 1, 2200),
            ("about", 1, 2200),
            ("media-arctic-tr", 1, 2600),
        ):
            page_starts.append(len(tour))
            for f in ui_frames(ui_dir, name, count):
                tour.append(f.resize((tour_w, round(f.height * tour_w / f.width)), Image.LANCZOS))
                tour_delays.append(hold)
        # One palette for the whole tour, from a strip of the first frame of every page.
        strip = Image.new("RGB", (tour_w, tour[0].height * len(page_starts)))
        for i, start in enumerate(page_starts):
            strip.paste(tour[start], (0, i * tour[0].height))
        palette = strip.quantize(colors=255, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
        tour = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in tour]
        tour[0].save(IMAGES / "gxoled-advanced-main.gif", save_all=True, append_images=tour[1:], duration=tour_delays, loop=0)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    total = 0
    for path in sorted([*IMAGES.glob("*.gif"), *(IMAGES / "gallery").glob("*.png"), *OLED_DIR.glob("*")]):
        total += path.stat().st_size
        print(f"{path.relative_to(ROOT)}  {path.stat().st_size / 1024:.0f} KB")
    print(f"total {total / 1024 / 1024:.1f} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
