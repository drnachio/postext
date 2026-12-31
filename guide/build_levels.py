"""Rebuild the guide's exercise signs and the arrow in the Russian edition with fontTools and Brotli.

The drawings are original to this project. The markers occupy the
same 0.6 em as in the original guide, or 0.472 em in its Arabic edition.
"""
from math import cos, pi, sin
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def circle(pen, center, radius, clockwise):
    # Centre on the capitals of the instruction text. Eight quadratic arcs
    # keep the outline round at display sizes as well as in the book.
    def point(r, angle):
        return round(center + r * cos(angle)), round(355 + r * sin(angle))

    step = -pi / 4 if clockwise else pi / 4
    pen.moveTo(point(radius, 0))
    for i in range(8):
        control = point(radius / cos(step / 2), (i + 0.5) * step)
        pen.qCurveTo(control, point(radius, (i + 1) * step))
    pen.closePath()


def build(family, advance):
    face = FontBuilder(1000, isTTF=True)
    names = [".notdef", "blackcircle", "whitecircle"]
    cmap = {0x25CF: names[1], 0x25CB: names[2]}
    if family == "Guide Levels":
        cmap[0x2192] = "arrowright"
    face.setupGlyphOrder([".notdef", *cmap.values()])
    face.setupCharacterMap(cmap)
    shapes = {names[0]: TTGlyphPen(None).glyph()}
    radius = round(advance * 5 / 12)
    center = advance // 2
    for name in names[1:]:
        pen = TTGlyphPen(None)
        circle(pen, center, radius, True)
        if name == "whitecircle":
            circle(pen, center, round(radius * 0.7), False)
        shapes[name] = pen.glyph()
    metrics = {name: (advance, 0 if name == ".notdef" else center - radius) for name in names}
    if 0x2192 in cmap:
        pen = TTGlyphPen(None)
        pen.moveTo((48, 332))
        for point in [(818, 332), (624, 518), (660, 555), (952, 306),
                      (660, 57), (624, 94), (818, 280), (48, 280)]:
            pen.lineTo(point)
        pen.closePath()
        shapes["arrowright"] = pen.glyph()
        metrics["arrowright"] = (1000, 48)
    face.setupGlyf(shapes)
    face.setupHorizontalMetrics(metrics)
    face.setupHorizontalHeader(ascent=800, descent=-200)
    compact = family.replace(" ", "")
    face.setupNameTable({
        "familyName": family, "styleName": "Regular",
        "fullName": family + " Regular", "psName": compact + "-Regular",
        "version": "Version 1.0", "licenseDescription": "MIT License",
    })
    face.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    face.setupPost()
    face.font["head"].created = face.font["head"].modified = 3850070400
    face.font.recalcTimestamp = False
    face.font.flavor = "woff2"
    face.save(Path(__file__).parent / "fonts" / f"{compact.lower()}-400-normal.woff2")


if __name__ == "__main__":
    build("Guide Levels", 600)
    build("Guide Levels Narrow", 472)
