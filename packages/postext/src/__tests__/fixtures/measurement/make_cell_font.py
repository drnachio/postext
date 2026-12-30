"""Rebuild the tiny fixed-advance faces used by the caret and story tests."""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def build(width, units=1000):
    name = f"Unit{width}"
    font = FontBuilder(units, isTTF=True)
    order = [".notdef", "space", "cell"]
    font.setupGlyphOrder(order)
    characters = {n: "space" if n == 32 else "cell" for n in range(32, 256 if width in (160, 500, 700, 800, 875, 1000) else 127)}
    if width == 500:
        characters.update({n: "cell" for n in range(0x600, 0x700)})
    if width in (700, 800, 875, 1000):
        characters[0x2022] = "cell"  # List markers use the same test face.
    font.setupCharacterMap(characters)
    shape = TTGlyphPen(None)
    shape.moveTo((30, 0))
    shape.lineTo((30, 560))
    shape.lineTo((width - 30, 560))
    shape.lineTo((width - 30, 0))
    shape.closePath()
    font.setupGlyf({
        ".notdef": TTGlyphPen(None).glyph(),
        "space": TTGlyphPen(None).glyph(),
        "cell": shape.glyph(),
    })
    font.setupHorizontalMetrics({n: (width, 30 if n == "cell" else 0) for n in order})
    font.setupHorizontalHeader(ascent=800, descent=-200)
    font.setupNameTable({"familyName": name, "styleName": "Regular", "psName": name})
    font.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    font.setupPost()
    font.font["head"].created = font.font["head"].modified = 2082844800
    font.font.recalcTimestamp = False
    font.save(str(Path(__file__).with_name(name + ".ttf")))


if __name__ == "__main__":
    build(160)  # 10.5pt at 300dpi
    build(350)  # 20pt at 72dpi
    build(210)  # 8pt at 300dpi
    build(1120, 1024)  # 6.4pt footnotes at 72dpi
    build(500)  # half-em Latin and Arabic advances in reflowable EPUB tests
    for advance in (700, 800, 875, 1000):  # IDML 10pt/8pt normal and bold at 72dpi
        build(advance)
