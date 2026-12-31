"""Small, reproducible WOFF2 faces for the marks missing from two books."""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont


def outline(*contours):
    pen = TTGlyphPen(None)
    for first, *points in contours:
        pen.moveTo(first)
        for point in points:
            pen.lineTo(point)
        pen.closePath()
    return pen.glyph()


def write_face(out, family, marks, license_text):
    face = FontBuilder(1000, isTTF=True)
    names = {code: f"uni{code:04X}" for code in marks}
    face.setupGlyphOrder([".notdef", *names.values()])
    face.setupCharacterMap(names)
    shapes = {".notdef": outline(), **{names[c]: glyph for c, (_, glyph) in marks.items()}}
    face.setupGlyf(shapes)
    metrics = {names[c]: (width, glyph.xMin) for c, (width, glyph) in marks.items()}
    face.setupHorizontalMetrics({".notdef": (500, 0), **metrics})
    face.setupHorizontalHeader(ascent=900, descent=-250)
    compact = family.replace(" ", "")
    face.setupNameTable({
        "familyName": family, "styleName": "Regular", "fullName": family + " Regular",
        "psName": compact + "-Regular", "version": "Version 1.0", "licenseDescription": license_text,
    })
    face.setupOS2(sTypoAscender=900, sTypoDescender=-250, usWinAscent=900, usWinDescent=250)
    face.setupPost()
    face.font["head"].created = face.font["head"].modified = 3850070400
    face.font.recalcTimestamp = False
    face.font.flavor = "woff2"
    file = f"fonts/{compact}-Regular.woff2"
    face.save(Path(out) / file)
    return {"name": family, "variants": [{"weight": 400, "style": "normal", "file": file}]}


def arrows(out):
    """Provide both directions for the arrow in the Arabic credits."""
    right = [(54, 277), (812, 277), (645, 439), (680, 474), (950, 250),
             (680, 26), (645, 61), (812, 223), (54, 223)]
    left = [(1000 - x, y) for x, y in reversed(right)]
    return write_face(out, "Postext Arrows", {
        0x2190: (1000, outline(left)), 0x2192: (1000, outline(right)),
    }, "MIT License")


def reactions(out, font_dir):
    """Two original reaction signs and four letters in italic Open Sans."""
    top = [(48, 338), (804, 338), (680, 488), (737, 488),
           (952, 295), (952, 292), (48, 292)]
    bottom = [(1000 - x, 500 - y) for x, y in top]
    implies = [(48, 344), (952, 344), (856, 512), (911, 512), (1172, 250),
               (911, -12), (856, -12), (952, 156), (48, 156), (48, 200),
               (1021, 200), (1080, 250), (1021, 300), (48, 300)]
    marks = {0x21CC: (1000, outline(top, bottom)), 0x27F9: (1220, outline(implies))}
    with TTFont(Path(font_dir) / "OpenSans-400i.ttf") as font:
        scale = 1000 / font["head"].unitsPerEm
        glyphs = font.getGlyphSet()
        for code in map(ord, "αοςτ"):
            glyph = glyphs[font.getBestCmap()[code]]
            recording = DecomposingRecordingPen(glyphs)
            glyph.draw(recording)
            pen = TTGlyphPen(None)
            recording.replay(TransformPen(pen, (scale, 0, 0, scale, 0, 0)))
            marks[code] = (round(glyph.width * scale), pen.glyph())
    license_text = (Path(font_dir) / "OFL-OpenSans.txt").read_text(encoding="utf-8")
    return write_face(out, "Postext Reactions", marks, license_text)
