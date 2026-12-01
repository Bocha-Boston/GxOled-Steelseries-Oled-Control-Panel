#!/usr/bin/env python3
"""Generate `gxoled_draw/src/faces_data.rs`: monochrome glyph tables for the OLED widget designs.

The widget designs of v0.8.0 (clock styles, media styles, system monitor, calculator) use four small text faces.
They are rendered ONCE here with FreeType's monochrome (hinted, not anti-aliased) rasteriser and stored as bit rows,
so the program draws them pixel-exactly without a font engine and the output never depends on the PC's fonts.

Sources (all under licences that allow this use in a GPL-3.0 program; see THIRD_PARTY_NOTICES.md):

  face    font file                                   size  licence
  SANS11  DejaVu Sans Bold (DejaVuSans-Bold.ttf)      11    Bitstream Vera + Arev licences, public domain (DejaVu)
  SANS9   DejaVu Sans Bold (DejaVuSans-Bold.ttf)       9    "
  PIX5    Tiny5, The Tiny5 Project Authors (Gissio) 8    SIL OFL 1.1 (@fontsource/tiny5)
  SEG14   DSEG14 Classic Regular by keshikan (dseg)   10    SIL OFL 1.1 (Reserved Font Name "DSEG")

DejaVu 2.37 comes with Debian's fonts-dejavu-core; Tiny5 is the WOFF of the npm package @fontsource/tiny5 5.3.0
(subsets latin, latin-ext, cyrillic, greek); DSEG is the npm package dseg 0.46.0. The SHA-256 of every input is
written into the generated file. The sizes are those of OLED_Customizer's GDI fonts (Verdana Bold at -11 and -9 px
em height = 8 and 7 px capitals); a dotted capital I (U+0130), whose dot the hinting drops at these sizes, gets a
dot of the stem's width two rows above it, like the other accents. Usage:

  python3 tools/make_oled_fonts.py DejaVuSans-Bold.ttf DSEG14Classic-Regular.ttf tiny5-*-400-normal.woff
"""

import hashlib
import os
import sys

from PIL import ImageFont

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "gxoled_draw", "src", "faces_data.rs")

ASCII = [chr(c) for c in range(0x20, 0x7F)]
LATIN1 = [chr(c) for c in range(0xA0, 0x100)]
LATIN_EXT_A = [chr(c) for c in range(0x100, 0x180)]
GREEK = [chr(c) for c in range(0x391, 0x3CA)]
CYRILLIC = [chr(c) for c in range(0x400, 0x460)]
PUNCT = ["–", "—", "‘", "’", "“", "”", "•", "…"]
TEXT_SET = ASCII + LATIN1 + LATIN_EXT_A + GREEK + CYRILLIC + PUNCT
SEG_SET = [chr(c) for c in range(0x20, 0x60)]  # digits, upper case, punctuation (lower case maps to upper)


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def glyph(fonts, ch):
    """Render `ch` with the first font that has it. Returns (adv, x, y, w, h, rows) or None."""
    for font in fonts:
        if ch != " " and not _has_glyph(font, ch):
            continue
        adv = int(round(font.getlength(ch, mode="1")))
        mask, (ox, oy) = font.getmask2(ch, mode="1", anchor="ls")
        w, h = mask.size
        rows = []
        for y in range(h):
            bits = 0
            for x in range(w):
                if mask.getpixel((x, y)):
                    bits |= 1 << x
            rows.append(bits)
        if ch == "\u0130" and len(rows) > 2 and rows[0] == 0 and rows[1] == 0 and rows[-1]:
            # The box keeps two rows above the stem for the dot, but the hinted dot is gone: draw it.
            rows[0] = rows[-1]
        # Trim empty rows and columns (the rasteriser's box can be larger than the ink).
        while rows and rows[0] == 0:
            rows.pop(0)
            oy += 1
        while rows and rows[-1] == 0:
            rows.pop()
        if not rows:
            return (adv, 0, 0, 0, 0, [])
        left = min((r & -r).bit_length() - 1 for r in rows if r)
        right = max(r.bit_length() for r in rows)
        rows = [r >> left for r in rows]
        return (adv, ox + left, oy, right - left, len(rows), rows)
    return None


_CMAPS = {}


def _has_glyph(font, ch):
    key = id(font)
    if key not in _CMAPS:
        from fontTools.ttLib import TTFont

        _CMAPS[key] = set(TTFont(font.path).getBestCmap().keys())
    return ord(ch) in _CMAPS[key]


def face(name, fonts, chars, comment, proportional=False):
    lines = [f"/// {comment}", f"pub static {name}: Face = Face {{"]
    cap = -glyph(fonts, "H")[2]
    desc = max(0, glyph(fonts, "g")[2] + glyph(fonts, "g")[4]) if glyph(fonts, "g") else 0
    lines.append(f"    cap: {cap},")
    lines.append(f"    descent: {desc},")
    lines.append("    glyphs: &[")
    count = 0
    for ch in sorted(set(chars)):
        g = glyph(fonts, ch)
        if g is None:
            continue
        adv, x, y, w, h, rows = g
        if proportional:
            # DSEG is monospaced like an LCD; a date reads better with the narrow "1" of DS-Digital.
            x, adv = 0, (w + 2 if w else 4)
        assert w <= 16, (name, ch, w)
        lit = "\\'" if ch == "'" else "\\\\" if ch == "\\" else ch
        data = ", ".join(f"0x{r:04x}" for r in rows)
        lines.append(f"        Glyph {{ ch: '{lit}', adv: {adv}, x: {x}, y: {y}, w: {w}, rows: &[{data}] }},")
        count += 1
    lines.append("    ],")
    lines.append("};")
    return "\n".join(lines), count


def main(argv):
    dejavu = next(a for a in argv if "DejaVuSans-Bold" in a)
    dseg = next(a for a in argv if "DSEG14Classic-Regular" in a)
    tiny = sorted(a for a in argv if "tiny5" in a)
    order = ["latin", "latin-ext", "greek", "cyrillic"]
    tiny.sort(key=lambda p: next((i for i, k in enumerate(order) if f"tiny5-{k}-400" in p), 99))
    for path in [dejavu, dseg] + tiny:
        if not os.path.isfile(path):
            sys.exit(f"missing {path}")

    out = [
        "// @generated by tools/make_oled_fonts.py - do not edit by hand.",
        "//",
        "// Monochrome glyph tables of the widget faces (see `faces.rs`). Inputs (SHA-256):",
    ]
    for path in [dejavu, dseg] + tiny:
        out.append(f"//   {os.path.basename(path)}  {sha256(path)}")
    out += [
        "//",
        "// DejaVu Sans Bold: Bitstream Vera and Arev (Tavmjong Bah) licences, DejaVu changes in the public domain.",
        "// Tiny5 (The Tiny5 Project Authors) and DSEG14 Classic (keshikan, Reserved Font Name \"DSEG\"): SIL Open Font",
        "// License 1.1. These tables are pictures of the glyphs at one size, not font files; they stay under their fonts'",
        "// licences (texts in THIRD_PARTY_NOTICES.md).",
        "#![allow(clippy::unreadable_literal)]",
        "use crate::faces::{Face, Glyph};",
        "",
    ]
    total = 0
    for name, fonts, chars, comment, *prop in [
        ("SANS11", [ImageFont.truetype(dejavu, 11)], TEXT_SET, "Bold sans, 8 px capitals (DejaVu Sans Bold at 11 px, as Verdana Bold -11)."),
        ("SANS9", [ImageFont.truetype(dejavu, 9)], TEXT_SET, "Bold sans, 7 px capitals (DejaVu Sans Bold at 9 px, as Verdana Bold -9)."),
        ("PIX5", [ImageFont.truetype(p, 8) for p in tiny], TEXT_SET, "Pixel font, 5 px capitals (Tiny5 at 8 px)."),
        ("SEG14", [ImageFont.truetype(dseg, 10)], SEG_SET, "14-segment LCD letters and digits, 10 px (DSEG14 Classic), spaced proportionally.", True),
    ]:
        text, count = face(name, fonts, chars, comment, bool(prop and prop[0]))
        out.append(text)
        out.append("")
        total += count
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(out))
    print(f"wrote {OUT}: {total} glyphs")


if __name__ == "__main__":
    main(sys.argv[1:])
