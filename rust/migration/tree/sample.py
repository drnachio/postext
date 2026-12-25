#!/usr/bin/env python3
"""Keep the parts of 1.x document trees that need no normalisation, for the
cases where the native tree has the same ones, as the reference of
`crates/engine/tests/document_tree.rs`.

    sample.py REFERENCE NATIVE COUNT > sample.json
"""
import json
import random
import sys

KEEP = {'pages', 'columns', 'blocks', 'floats', 'lines', 'segments', 'bbox', 'text', 'kind', 'width', 'height', 'fontString',
        'color', 'type', 'index', 'x', 'y', 'baseline', 'hyphenated', 'isLastLine', 'href', 'pageLabel', 'pageNumberValue',
        'listDepth', 'bulletText', 'headingLevel', 'headingStyleId', 'resourceBlock', 'table', 'cells', 'row', 'col',
        'rowSpan', 'colSpan', 'columnEdges', 'rowEdges', 'header', 'sourceStart', 'sourceEnd', 'contentIndex', 'part'}


def kept(value, path=''):
    if isinstance(value, dict):
        return {k: kept(v, k) for k, v in value.items() if k in KEEP and not (k in ('header', 'footer') and path == 'pages')}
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
        families.setdefault(''.join(c for c in case[1] if not c.isdigit())[:10], case)
    chosen = random.Random(1).sample(sorted(families.values()), min(int(sys.argv[3]), len(families)))
    json.dump({key: tree for _, key, tree in sorted(chosen, key=lambda c: c[1])}, sys.stdout, ensure_ascii=False, separators=(',', ':'))


main()
