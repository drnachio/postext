"""Independent, fixture-specific proof of the #2530 differences.

Compare actual embedded contours. Numeric glyph identifiers in two
subsets do not identify the same glyph. This check is specific to
the JP TrueType control and its single-substitution vertical feature.
"""
from collections import Counter
import hashlib
from io import BytesIO
from pathlib import Path

from fontTools.ttLib import TTFont


SOURCE = (Path(__file__).resolve().parents[2] /
          "packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf")


def outline(font, name):
    table = font["glyf"]
    points, ends, flags = table[name].getCoordinates(table)
    return tuple(points), tuple(ends), bytes(flags)


def substitutions(font):
    gsub = font["GSUB"].table
    result = {}
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag == "vert":
            for k in record.Feature.LookupListIndex:
                lookup = gsub.LookupList.Lookup[k]
                assert lookup.LookupType == 1
                for part in lookup.SubTable:
                    result.update(part.mapping)
    assert result
    return result


def proof(host, native, vertical, from_vmtx=False):
    font = TTFont(SOURCE)
    letters = font.getBestCmap()
    em = font["head"].unitsPerEm
    assert em == 1000 and "VORG" not in font
    variants = substitutions(font) if vertical else {}
    drawn = Counter()
    deltas = []
    labels = []
    changed = []

    def records(page):
        programs = {page.parent.extract_font(f[0])[3] for f in page.get_fonts() if "Noto" in f[3]}
        assert len(programs) == 1
        face = TTFont(BytesIO(programs.pop()))
        order = face.getGlyphOrder()
        by_size = {18: [], 9: []}
        for s in page.get_texttrace():
            size = s["size"]
            for char, glyph, origin, _ in s["chars"]:
                by_size[size].append((chr(char), origin, outline(face, order[glyph])))
        return by_size

    if vertical:
        assert any(f[5] == "Identity-V" for f in native.get_fonts())
    else:
        assert all(f[5] != "Identity-V" for f in native.get_fonts())
    a, b = records(host), records(native)
    for size, rows in b.items():
        for i, (old, new) in enumerate(zip(a[size], rows, strict=True)):
            char, (x, y), shape = new
            nominal = letters[ord(char)]
            # Only brackets and Japanese stops in this book request a
            # vertical alternate. Reproduce the earlier TTB-only experiment
            # separately. Its wider set of substitutions is pinned in #2530.
            alternate = from_vmtx or char in "「」。"
            expected = variants.get(nominal, nominal) if alternate else nominal
            assert char == old[0] and shape == outline(font, expected), (size, i, char)
            if shape == old[2]:
                drawn["same"] += 1
            else:
                assert from_vmtx and vertical and shape != outline(font, nominal)
                assert old[2] == outline(font, nominal)
                drawn["alternate"] += 1
            # This subset uses vmtx. Its vertical origin is the upper
            # bound of the outline plus the top side bearing.
            glyph = font["glyf"][expected]
            origin = glyph.yMax + font["vmtx"][expected][1]
            dy = (origin - 880) * size / em if vertical and from_vmtx else 0
            ox, oy = old[1]
            assert abs(x - ox) < 0.0001 and abs(y - oy - dy) < 0.0001, (size, i, char, x - ox, y - oy, dy)
            if dy:
                deltas.append([size, i, char, origin, dy])
            if dy or shape != old[2]:
                for name, pos in [(expected, (x, y)), (nominal if old[2] != shape else expected, (ox, oy))]:
                    bounds = font["glyf"][name]
                    changed.append((pos[0] + bounds.xMin * size / em, pos[1] - bounds.yMax * size / em,
                                    pos[0] + bounds.xMax * size / em, pos[1] - bounds.yMin * size / em))
            if size == 9:
                labels.append((char, x + glyph.xMin * size / em, y - glyph.yMax * size / em,
                               x + glyph.xMax * size / em, y - glyph.yMin * size / em))
    # The fifth reading spans four cells, after four pairs of kana.
    target = labels[8:12]
    assert "".join(g[0] for g in target) == "せんせい"
    rect = native.get_links()[0]["from"]
    old = host.get_links()[0]["from"]
    expected = (min(old.x0, *(g[1] for g in target)), min(old.y0, *(g[2] for g in target)),
                max(old.x1, *(g[3] for g in target)), max(old.y1, *(g[4] for g in target)))
    assert all(abs(a - b) < 0.0001 for a, b in zip(expected, rect, strict=True)), (expected, rect)
    return {"font": hashlib.sha256(SOURCE.read_bytes()).hexdigest(),
            "outlines": dict(drawn), "verticalOrigins": deltas}, changed
