#!/usr/bin/env python3
"""Compare the letters that two engines paint, glyph by glyph.

    glyphs.py CASES.jsonl REFERENCE NATIVE [--far POINTS] [--show N]

REFERENCE holds the PDF files of glyphs.mjs and NATIVE those of the example
document_tree with `--pdf`, `<number of the case>.pdf` in both. One row for
each case: the glyphs with ink of 1.x, how many of them the native page has
too, how many only one of the two has, and how far apart their origins are
in points: the median, the 99th percentile, the greatest, and how many stand
more than 0.05 points away.

A printed face keeps only the glyphs used and numbers them anew, so a glyph
is known by its outline. Two numbers with the same drawing (a Latin and a
Cyrillic `A`) count as one. A glyph is matched with the nearest free one of
the same outline and size on the same page, up to `--far` points away.
Needs PyMuPDF and fontTools.
"""
import argparse
import collections
import io
import json
import math
import os

import fitz
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.ttLib import TTFont


def outlines(data, kept={}):
    """The outline and the width of each glyph of a printed face, by its number."""
    if data not in kept:
        font = TTFont(io.BytesIO(data), fontNumber=0)
        glyphs, em = font.getGlyphSet(), font['head'].unitsPerEm
        found = []
        for name in font.getGlyphOrder():
            pen = DecomposingRecordingPen(glyphs)
            glyphs[name].draw(pen)
            # Curves of two kinds and points a unit away are one drawing.
            ends = [tuple(round(v / em * 250) for v in points[-1]) for _, points in pen.value if points and points[-1]]
            found.append((tuple(dict.fromkeys(ends)), glyphs[name].width / em))
        kept[data] = found
    return kept[data]


def bare(name):
    """The name of a face without the letters of its subset."""
    name = name.split('+')[-1]
    head, _, tail = name.rpartition('-')
    return head if tail.isdigit() else name


def painted(doc, page):
    """The glyphs with ink of a page: outline, character, size and origin."""
    faces = {}
    for xref, kind, _, name, *_ in page.get_fonts(full=True):
        data = doc.extract_font(xref)[3]
        if data:
            faces.setdefault(name.split('+')[-1], []).append(data)
    out = []
    for span in page.get_texttrace():
        if span['type'] == 3 or not span['opacity']:
            continue
        # MuPDF cuts a long name, and two faces can have the same one.
        name = span['font'].split('+')[-1]
        among = [outlines(data) for own, all_of in faces.items() if own.startswith(name) for data in all_of]
        for char, number, origin, box in span['chars']:
            if number < 0:
                continue  # The other letters of a ligature.
            wide = math.dist(box[:2], box[2:]) if span['dir'][1] else box[2] - box[0]
            drawn = [face[number] for face in among if number < len(face)]
            shape = min(drawn, key=lambda g: abs(g[1] * span['size'] - wide))[0] if drawn else None
            if shape == ():
                continue
            out.append(((bare(name) if shape is None else shape, round(span['size'], 1)), char, origin))
    return out


def matched(a, b, far):
    """How far apart the glyphs of both pages are, and those of one only."""
    free = collections.defaultdict(list)
    for shape, char, at in b:
        free[shape].append((at, char))
    apart, lost = [], []
    pairs = []
    for i, (shape, char, at) in enumerate(a):
        pairs += [(math.dist(at, to), i, shape, j) for j, (to, _) in enumerate(free[shape]) if math.dist(at, to) <= far]
    pairs.sort(key=lambda p: p[0])
    used, taken = set(), set()
    for d, i, shape, j in pairs:
        if i not in used and (shape, j) not in taken:
            used.add(i)
            taken.add((shape, j))
            apart.append((d, chr(a[i][1]), a[i][2]))
    lost = [(chr(char), at) for i, (_, char, at) in enumerate(a) if i not in used]
    extra = [(chr(char), at) for shape, l in free.items() for j, (at, char) in enumerate(l) if (shape, j) not in taken]
    return apart, lost, extra


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('cases')
    ask.add_argument('reference')
    ask.add_argument('native')
    ask.add_argument('--far', type=float, default=3)
    ask.add_argument('--show', type=int, default=0)
    ask = ask.parse_args()
    print('| Chapter | Pages | Glyphs of 1.x | In both | Only in 1.x | Only in the native engine | Median | 99 % | Greatest | Over 0.05 |')
    print('| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |')
    total, every = [0] * 5, []
    for n, line in enumerate(open(ask.cases)):
        key = json.loads(line)['key']
        files = [f'{folder}/{n}.pdf' for folder in (ask.reference, ask.native)]
        if not all(map(os.path.exists, files)):
            print(f'| {key} | not printed by both |')
            continue
        a, b = map(fitz.open, files)
        glyphs, apart, lost, extra = 0, [], [], []
        for p in range(max(len(a), len(b))):
            one, two = (painted(d, d[p]) if p < len(d) else [] for d in (a, b))
            glyphs += len(one)
            for all_of, found in zip((apart, lost, extra), matched(one, two, ask.far)):
                all_of += [(p + 1, *f) for f in found]
        far = sorted(d for _, d, *_ in apart) or [0]
        over = sum(d > 0.05 for d in far)
        pages = len(a) if len(a) == len(b) else f'{len(a)} and {len(b)}'
        print(f'| {key} | {pages} | {glyphs} | {len(apart)} | {len(lost)} | {len(extra)} | {far[len(far) // 2]:.3f} '
              f'| {far[int(len(far) * .99)]:.3f} | {far[-1]:.3f} | {over} |')
        total = [x + y for x, y in zip(total, (glyphs, len(apart), len(lost), len(extra), over))]
        every += far
        if ask.show:
            for page, d, char, at in sorted(apart, key=lambda f: -f[1])[:ask.show]:
                print(f'    page {page} {char!r} at {at[0]:.1f} {at[1]:.1f}: {d:.3f}')
            for name, some in (('1.x', lost), ('native', extra)):
                print(f'    only {name}:', ' '.join(f'{p}:{c!r}@{x:.0f},{y:.0f}' for p, c, (x, y) in some[:ask.show]))
    every.sort()
    if every:
        print(f'| all | | {total[0]} | {total[1]} | {total[2]} | {total[3]} | {every[len(every) // 2]:.3f} '
              f'| {every[int(len(every) * .99)]:.3f} | {every[-1]:.3f} | {total[4]} |')


if __name__ == '__main__':
    main()
