#!/usr/bin/env python3
"""Keep where 1.x paints each letter of some short cases, for
`crates/engine/tests/painted_letters.rs`.

    letters.py CASES.jsonl PDFS TREES > letters-sample.json

PDFS are the files of glyphs.mjs and TREES those of reference.mjs, both for
CASES and with the faces of `letters-faces.json` in POSTEXT_BOOK_FACES. Each
letter goes with its page and its origin in points. `turned` has the pieces of
a line whose direction the tree of 1.x tells, with their widths.
"""
import json
import sys

import fitz

import glyphs


def turned(value, out):
    if isinstance(value, dict):
        for s in value.get('segments') or []:
            if 'orientation' in s:
                out.append([s['text'], s['orientation'], round(s['width'], 3)])
        for v in value.values():
            turned(v, out)
    elif isinstance(value, list):
        for v in value:
            turned(v, out)
    return out


rows = []
with open(sys.argv[1]) as cases, open(sys.argv[3]) as trees:
    for n, (line, tree) in enumerate(zip(cases, trees)):
        case, tree = json.loads(line), json.loads(tree)
        assert case['key'] == tree['key']
        pages = tree['tree']['pages']
        letters = []
        with fitz.open(f'{sys.argv[2]}/{n}.pdf') as doc:
            for page in doc:
                # A file cannot always name one glyph of several for a letter.
                name = lambda c: '' if c in (0x034F, 0xFFFD) else chr(c)
                found = sorted(((round(x, 2), round(y, 2), name(c)) for _, c, (x, y) in glyphs.painted(doc, page)))
                letters += [[page.number, c, x, y] for x, y, c in found]
        rows.append({'key': case['key'], 'markdown': case['markdown'], 'config': case['config'], 'letters': letters, 'turned': turned(pages, [])})
print('[' + ',\n'.join(json.dumps(r, ensure_ascii=False, separators=(',', ':')) for r in rows) + ']')
