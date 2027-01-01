"""Reproduce the two checks for #2858. From the repository root, with the
fonts and 1.x build of tree/reference.mjs and two document_tree binaries:

    d=$(mktemp -d)
    python3 -B rust/migration/random/endnotes.py > "$d/cases.jsonl"
    bun rust/migration/tree/reference.mjs "$d/cases.jsonl" "$d/ref.jsonl"
    "$before" "$d/cases.jsonl" "$d/before.jsonl"
    "$native" "$d/cases.jsonl" "$d/native.jsonl"
    python3 -B rust/migration/random/endnotes.py "$d"

Use the engine from 80013e130e for 'before'. No tree is updated.
"""
from collections import Counter
import json
from pathlib import Path
import sys

import documents
import faults


def cases():
    for seed in [61, 62, 63, 64, 95, 96]:
        for n in range(200):
            yield documents.case('note-figures', seed, n)


def intersects(page):
    """Check the entire note area and the rule, including the space between lines."""
    for note in page.get('footnoteAreas', []):
        areas = [note['bbox']]
        if rule := note.get('rule'):
            areas.append({**rule, 'height': rule['lineWidthPx']})
        for item in page.get('floats', []):
            if item['type'] != 'resource':
                continue
            b = item['bbox']
            for a in areas:
                if all(min(a[k] + a[w], b[k] + b[w]) - max(a[k], b[k]) > .01
                       for k, w in [('x', 'width'), ('y', 'height')]):
                    return True
    return False


def translated(a, b, delta, path):
    """Only the resource and its captions, cells and continuation may move."""
    if a == b:
        return
    if isinstance(a, dict):
        assert a.keys() == b.keys(), path
        for field in a:
            translated(a[field], b[field], delta, path + '.' + field)
    elif isinstance(a, list):
        for x, y in zip(a, b, strict=True):
            translated(x, y, delta, path + '[]')
    else:
        # Row edges are relative. Subtracting the origin can lose a few ulps.
        assert path.endswith(('.y', '.baseline', '.table.rowEdges[]')), path
        diff = 0 if path.endswith('.table.rowEdges[]') else delta
        assert abs(b - a - diff) < 1e-9, (path, a, b, diff)


def check(folder):
    totals = Counter()
    streams = [(folder / (name + '.jsonl')).open(encoding='utf-8') for name in ['ref', 'before', 'native']]
    for case, *rows in zip(cases(), *streams, strict=True):
        key = case['key']
        ref, old, new = map(json.loads, rows)
        assert all(t['key'] == key for t in (ref, old, new)), key
        a, b = old['tree'], new['tree']
        report = faults.counts(b)
        assert not report['overlaps'] and not report['off the sheet'], (key, report)
        assert not any(map(intersects, b['pages'])), key
        totals.update(report)
        totals['1.x overlaps'] += faults.counts(ref['tree'])['overlaps']
        totals['previous overlaps'] += faults.counts(a)['overlaps']
        for left, right in zip(a['pages'], b['pages'], strict=True):
            for x, y in zip(left.pop('floats', []), right.pop('floats', []), strict=True):
                if x == y:
                    continue
                dy = y['bbox']['y'] - x['bbox']['y']
                assert x['type'] == 'resource' and dy > 0, (key, dy)
                translated(x, y, dy, key)
                totals['moved'] += 1
        assert a == b, key
    print(dict(totals))


if __name__ == '__main__':
    if len(sys.argv) == 1:
        for case in cases():
            print(json.dumps(case, ensure_ascii=False))
    else:
        check(Path(sys.argv[1]))
