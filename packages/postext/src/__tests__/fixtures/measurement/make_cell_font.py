"""Rebuild the deterministic test faces shared by the engine and its consumers."""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def build(width, units=1000, name=None, extra=()):
    name = name or f"Unit{width}"
    font = FontBuilder(units, isTTF=True)
    order = [".notdef", "space", "cell"]
    font.setupGlyphOrder(order)
    characters = {n: "space" if n == 32 else "cell" for n in range(32, 256 if width in (160, 168, 420, 500, 672, 700, 768, 800, 875, 1000) else 127)}
    if width == 500:
        characters.update({n: "cell" for n in range(0x600, 0x700)})
    if width in (700, 800, 875, 1000):
        characters[0x2022] = "cell"  # List markers use the same test face.
    characters.update({ord(c): "cell" for c in extra})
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


def metrics(name, chars, boxes):
    """Build the same advances and ink boxes as the PDF tests' Canvas stub."""
    font = FontBuilder(2000, isTTF=True)
    order = [".notdef", "space", *boxes]
    font.setupGlyphOrder(order)
    font.setupCharacterMap({32: "space", **chars})
    glyphs = {key: TTGlyphPen(None).glyph() for key in order[:2]}
    widths = {".notdef": (1000, 0), "space": (500, 0)}
    for key, (advance, left, bottom, right, top) in boxes.items():
        pen = TTGlyphPen(None)
        pen.moveTo((left, bottom))
        pen.lineTo((left, top))
        pen.lineTo((right, top))
        pen.lineTo((right, bottom))
        pen.closePath()
        glyphs[key] = pen.glyph()
        widths[key] = (advance, left)
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics(widths)
    font.setupHorizontalHeader(ascent=1750, descent=-250)
    font.setupNameTable({"familyName": name, "styleName": "Regular", "psName": name})
    font.setupOS2(sTypoAscender=1750, sTypoDescender=-250, usWinAscent=1750, usWinDescent=250)
    font.setupPost()
    font.font["head"].created = font.font["head"].modified = 2082844800
    font.font.recalcTimestamp = False
    font.save(str(Path(__file__).with_name(name + ".ttf")))


def pdf_faces():
    # The long stroke has a 0.8 em advance, with ink from 0.05 to 0.75 em.
    # At 16 px its top sits 4.6 px above the baseline, its bottom 3.8 px.
    cells = {i: "half" for i in range(33, 256)}
    cells.update({i: "half" for i in range(0x2010, 0x2030)})
    cells.update({i: "full" for i in range(0x3000, 0x3100)})
    cells.update({i: "full" for i in range(0xff01, 0xff61)})
    cells.update({i: "full" for i in range(0x4e00, 0xa000)})
    cells[0x2014] = "dash"
    metrics("TestCells", cells, {
        "half": (1000, 0, -250, 1000, 1750),
        "full": (2000, 0, -250, 2000, 1750),
        "dash": (1600, 100, 475, 1500, 575),
    })
    letters = {i: "capital" if 65 <= i <= 90 else "letter" for i in range(33, 256)}
    letters.update({ord(c): "thin" for c in "il.,;:!|'()"})
    letters.update({ord(c): "wide" for c in "mwMW"})
    metrics("TestWidths", letters, {
        "thin": (560, 0, -250, 560, 1750),
        "letter": (1000, 0, -250, 1000, 1750),
        "capital": (1320, 0, -250, 1320, 1750),
        "wide": (1600, 0, -250, 1600, 1750),
    })


if __name__ == "__main__":
    pdf_faces()
    # The PDF fixture's artificial Canvas measures every character at 7px.
    # Choose the em to make the advance exact at each tested size.
    build(700, 1200, "SevenAt12", "שלוםسلام")
    build(700, 1600, "SevenAt16")
    build(700, 1800, "SevenAt18", "示例市出版协会关于举办年中文排版实务培训班的通知")
    build(168, 1100)  # 7px at 11pt, 300dpi
    build(420)  # 0.42em in the Sandbox edition tests
    build(160)  # 10.5pt at 300dpi
    build(350)  # 20pt at 72dpi
    build(210)  # 8pt at 300dpi
    build(1120, 1024)  # 6.4pt footnotes at 72dpi
    build(672, 1024)  # 7px at 8pt, 96dpi
    build(768, 1024)  # 8px at 8pt, 96dpi
    build(240)  # 8px at 8pt, 300dpi
    build(500)  # half-em Latin and Arabic advances in reflowable EPUB tests
    for advance in (700, 800, 875, 1000):  # IDML 10pt/8pt normal and bold at 72dpi
        build(advance)
