#!/usr/bin/env python3
"""Keep the parts of 1.x document trees that need no normalisation, for the
cases where the native tree has the same ones, as the reference of
`crates/engine/tests/document_tree.rs`.

    sample.py REFERENCE NATIVE COUNT > sample.json
    sample.py REFERENCE NATIVE COUNT CASES > composed-sample.json
    sample.py REFERENCE NATIVE lines CASES > book-sample.json
    sample.py REFERENCE NATIVE 0 CASES KEY... > detail-sample.json
    sample.py REFERENCE NATIVE 0 CASES KEY... > breaks-sample.json
    sample.py REFERENCE NATIVE 0 CASES KEY... > named-sample.json
    sample.py REFERENCE NATIVE 0 CASES KEY... > words-sample.json

With CASES each tree goes with its case, and keeps the frames of its pages.
With `lines` every case is kept, down to its lines without their pieces.
With keys, those cases also keep their notes, marks and comics, without the
parts that only `compare.py` can match, and the warnings about text beside an
object, figures that moved on and designs without room for their text. Their
blocks are in the order of the frames of the page.
"""
import json
import random
import sys

KEEP = {'pages', 'columns', 'blocks', 'floats', 'lines', 'segments', 'bbox', 'text', 'kind', 'width', 'height', 'fontString',
        'color', 'type', 'index', 'x', 'y', 'baseline', 'hyphenated', 'isLastLine', 'href', 'pageLabel', 'pageNumberValue',
        'listDepth', 'bulletText', 'headingLevel', 'headingStyleId', 'resourceBlock', 'table', 'cells', 'row', 'col',
        'rowSpan', 'colSpan', 'columnEdges', 'rowEdges', 'header', 'sourceStart', 'sourceEnd', 'contentIndex', 'part'}

# What a composed page adds.
COMPOSED = {'composed', 'frames', 'name', 'rect', 'declaredRect', 'rotate', 'scale', 'layer', 'push', 'collapsed', 'repeat', 'item', 'frame',
            'imageScale', 'writingMode', 'continuedFrom', 'continuesTo', 'continuationOf', 'spread', 'facingPage', 'variant', 'template',
            'fenceIndex', 'overflowPx', 'measure', 'hardBreak', 'decoration', 'elementId', 'baselineY', 'xOffset', 'tocPart', 'number', 'title'}

# What the cases that are named keep as well.
DETAIL = {'warichu', 'upper', 'lower', 'upperDy', 'lowerDy', 'runs', 'dx', 'dy',
          'kunten', 'kaeri', 'okuri', 'tate', 'sideMarker', 'inserted', 'highlights', 'marks', 'opacity', 'comic', 'panels', 'polygon',
          'balloons', 'designOverlay', 'paragraphLayout', 'indentEm', 'textAlign', 'footnoteNote', 'paragraphStyleId', 'justifiedSpaceRatio',
          'ragged', 'raggedSpaceRatio', 'letterSpacing', 'givenBreakHyphen', 'spaceBefore'}


def kept(value, path=''):
    if isinstance(value, dict):
        # A box has no text of its own, so its font is only written by 1.x.
        bare = value.get('type') in ('callout', 'resource') and 'composed' in KEEP
        return {k: kept(v, k) for k, v in value.items()
                if k in KEEP and not (k in ('header', 'footer') and path == 'pages') and not (bare and k in ('fontString', 'color'))
                and not (k == 'floats' and not v)}
    if isinstance(value, list):
        return [kept(v, path) for v in value]
    return round(value, 3) if isinstance(value, float) else value


def same(a, b):
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(map(same, a, b))
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return abs(a - b) <= 0.02
    return a == b


def agreed(a, b):
    if isinstance(a, dict) and isinstance(b, dict):
        both = {k: agreed(v, b[k]) for k, v in a.items() if k in b}
        return {k: v for k, v in both.items() if v is not None}
    if isinstance(a, list) and isinstance(b, list):
        return [agreed(x, y) for x, y in zip(a, b)] if len(a) == len(b) else None
    return a if same(a, b) else None


def ordered(page):
    """The blocks of a composed page in the order of its frames, as Rust
    writes them. 1.x writes first those of a frame that pushes others."""
    held = {b['id']: b for b in page.get('floats') or []}
    frames = (page.get('composed') or {}).get('frames') or []
    blocks = [held.pop(i) for f in frames for i in f['blockIds'] if i in held]
    return {**page, 'floats': blocks + list(held.values())} if blocks else page


def warned(tree, *kinds):
    return [w for w in tree.get('contentWarnings') or [] if w['kind'] in kinds]


def main():
    out = []
    cases = {}
    if len(sys.argv) > 4:
        KEEP.update(COMPOSED)
        cases = {c['key']: c for c in json.load(open(sys.argv[4]))['cases']}
    named = sys.argv[5:]
    if named:
        KEEP.update(DETAIL)
    lines = sys.argv[3] == 'lines'
    if lines:
        KEEP.difference_update({'segments', 'color', 'sourceStart', 'sourceEnd'})
    with open(sys.argv[1]) as one, open(sys.argv[2]) as two:
        for a, b in zip(one, two):
            a, b = json.loads(a), json.loads(b)
            if named and a['key'] not in named:
                continue
            if b['tree'] and 'die long' not in a['key']:
                if named:
                    a['tree']['pages'] = list(map(ordered, a['tree']['pages']))
                tree, own = ({'pages': kept(t['tree']['pages'], 'pages')} for t in (a, b))
                if named:
                    tree = {**agreed(tree, own), 'wraps': warned(a['tree'], 'textWrap')}
                    if notices := agreed(*(warned(t['tree'], 'resourceMoved', 'designTextTruncated') for t in (a, b))):
                        tree['notices'] = notices
                if named or same(tree, own):
                    out.append((len(json.dumps(tree)), a['key'], tree))
    print(len(out), 'cases with the same parts', file=sys.stderr)
    if named:
        chosen = [{**cases[key], 'tree': tree} for _, key, tree in out]
        print('left out:', set(named) - {c['key'] for c in chosen}, file=sys.stderr)
        return json.dump(chosen, sys.stdout, ensure_ascii=False, separators=(',', ':'))
    if lines:
        chosen = [{**cases[key], 'tree': tree} for _, key, tree in out]
        return json.dump(chosen, sys.stdout, ensure_ascii=False, separators=(',', ':'))
    families = {}
    for case in sorted(out, key=lambda c: c[0]):
        families.setdefault(''.join(c for c in case[1] if not c.isdigit())[:22 if cases else 10], case)
    chosen = random.Random(1).sample(sorted(families.values()), min(int(sys.argv[3]), len(families)))
    if cases:
        chosen = [{**cases[key], 'tree': tree} for _, key, tree in sorted(chosen, key=lambda c: c[1])]
        return json.dump(chosen, sys.stdout, ensure_ascii=False, separators=(',', ':'))
    json.dump({key: tree for _, key, tree in sorted(chosen, key=lambda c: c[1])}, sys.stdout, ensure_ascii=False, separators=(',', ':'))


main()
