#!/usr/bin/env python3
"""Keep the parts of 1.x document trees that need no normalisation, for the
cases where the native tree has the same ones, as the reference of
`crates/engine/tests/document_tree.rs`.

    sample.py REFERENCE NATIVE COUNT > sample.json
    sample.py REFERENCE NATIVE COUNT CASES > composed-sample.json

With CASES each tree goes with its case, and keeps the frames of its pages.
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


def main():
    out = []
    cases = {}
    if len(sys.argv) > 4:
        KEEP.update(COMPOSED)
        cases = {c['key']: c for c in json.load(open(sys.argv[4]))['cases']}
    with open(sys.argv[1]) as one, open(sys.argv[2]) as two:
        for a, b in zip(one, two):
            a, b = json.loads(a), json.loads(b)
            if b['tree'] and 'die long' not in a['key']:
                tree = {'pages': kept(a['tree']['pages'], 'pages')}
                if same(tree, {'pages': kept(b['tree']['pages'], 'pages')}):
                    out.append((len(json.dumps(tree)), a['key'], tree))
    print(len(out), 'cases with the same parts', file=sys.stderr)
    families = {}
    for case in sorted(out, key=lambda c: c[0]):
        families.setdefault(''.join(c for c in case[1] if not c.isdigit())[:22 if cases else 10], case)
    chosen = random.Random(1).sample(sorted(families.values()), min(int(sys.argv[3]), len(families)))
    if cases:
        chosen = [{**cases[key], 'tree': tree} for _, key, tree in sorted(chosen, key=lambda c: c[1])]
        return json.dump(chosen, sys.stdout, ensure_ascii=False, separators=(',', ':'))
    json.dump({key: tree for _, key, tree in sorted(chosen, key=lambda c: c[1])}, sys.stdout, ensure_ascii=False, separators=(',', ':'))


main()
