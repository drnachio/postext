"""Rebuild type for the guide layout tests with fontTools.

The Canvas stubs in the two tests are the source of the advances. No
outlines, OpenType tables or real fonts are needed. All faces draw boxes.
"""
import json
from pathlib import Path
import re
from zipfile import ZipFile

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

HERE = Path(__file__).parent
SANDBOX = HERE.parents[2]


def face(name, advances):
    font = FontBuilder(1000, isTTF=True)
    by_width = {a: f"cell{a}" for a in sorted(set(advances.values()))}
    order = [".notdef", "space", *by_width.values()]
    font.setupGlyphOrder(order)
    font.setupCharacterMap({n: "space" if n == 32 else by_width[a] for n, a in sorted(advances.items())})
    empty = TTGlyphPen(None).glyph()
    shapes = {".notdef": empty, "space": empty}
    widths = {".notdef": (500, 0), "space": (advances[32], 0)}
    for width, glyph in by_width.items():
        pen = TTGlyphPen(None)
        pen.moveTo((20, -200))
        pen.lineTo((20, 800))
        pen.lineTo((width - 20, 800))
        pen.lineTo((width - 20, -200))
        pen.closePath()
        shapes[glyph] = pen.glyph()
        widths[glyph] = (width, 20)
    font.setupGlyf(shapes)
    font.setupHorizontalMetrics(widths)
    font.setupHorizontalHeader(ascent=800, descent=-200)
    font.setupNameTable({"familyName": name, "styleName": "Regular", "psName": name})
    font.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    font.setupPost()
    font.font["head"].created = font.font["head"].modified = 2082844800
    font.font.recalcTimestamp = False
    font.save(str(HERE / (name + ".ttf")))


def guides():
    chars = set(range(32, 256)) | set(range(0x2000, 0x2070)) | set(range(0x3000, 0x3100))
    # Running heads and generated chapter numbers.
    chars.update(map(ord, "〇一二三四五六七八九十百千万零壹貳參肆伍陸柒捌玖拾佰仟萬"))
    with ZipFile(SANDBOX / "assets/postext-guide.postext") as bundle:
        for path in bundle.namelist():
            if path == "preset.json" or path.startswith(("chapters/ja/", "chapters/zh-Hans/")):
                chars.update(ord(c) for c in bundle.read(path).decode() if c >= " ")
    for lang in ("ja", "zh"):
        source = (SANDBOX / "src/defaultMarkdown" / (lang + "Layout.test.ts")).read_text()
        latin = json.loads(re.search(r"const LATIN = (.*);", source)[1])
        for kind in ("serif", "serifBold", "sans"):
            widths = json.loads(re.search(rf"  {kind}: (\[.*\]),", source)[1])
            advances = {c: 1000 if c >= 0x2e80 else 500 for c in chars}
            advances.update(zip(map(ord, latin), widths, strict=True))
            face("Guide-" + lang + "-" + kind, advances)
    # The serif above supplies code points outside the code font.
    face("Guide-mono", {c: 600 for c in chars if c < 0x2e80})


if __name__ == "__main__":
    guides()
