#!/usr/bin/env python3
"""One row for each chapter whose tree is not that of 1.x.

    chapters.py REFERENCE NATIVE [--fields N] [--json FILE]

A row has the chapter, the number of values that differ, the first of them,
and whether a line of text stands elsewhere: the lines that are broken at
another word or are on another page or column, and the greatest distance, in
pixels of the page, of those that have the same words. The fields that differ
most follow with `--fields`. `compare.py` decides which values are the same.
"""
import argparse
import collections
import json
import multiprocessing

import compare

SHORT = [('.pages[].columns[].blocks[]', 'block'), ('.pages[].floats[]', 'float'), ('.pages[]', 'page'), ('.resourceBlock', ''),
         ('.lines[]', '.line'), ('.segments[]', '.piece'), ('.designOverlay.blocks[]', '.design')]


class Rows(compare.Report):
    """Every difference with the words around it."""

    def __init__(self):
        super().__init__(None)
        self.found, self.words = [], ''

    def add(self, path, how, a, b, key):
        for long, short in SHORT:
            path = path.replace(long, short)
        self.found.append((path, how, str(a)[:90], str(b)[:90], self.words))

    def walk(self, a, b, path, key):
        held = self.words
        if isinstance(a, dict) and isinstance(a.get('text'), str):
            self.words = a['text'][:40]
        super().walk(a, b, path, key)
        self.words = held


def lines(tree):
    """The lines of the text of each column and of each float, with their places."""
    out = []
    for n, page in enumerate(tree['pages']):
        groups = [c['blocks'] for c in page.get('columns', [])] + [page.get('floats') or [], (page.get('footnotes') or {}).get('blocks') or []]
        for g, blocks in enumerate(groups):
            for line in (l for b in blocks for l in b.get('lines') or [] if not b.get('hidden')):
                out.append(((n, g, ''.join(line['text'].split())), line['bbox']['x'], line['baseline']))
    return out


def moved(a, b):
    """The lines of `a` that `b` does not have, and how far the others are."""
    places = collections.defaultdict(list)
    for key, x, y in b:
        places[key].append((x, y))
    gone, far = 0, 0
    for key, x, y in a:
        if not places[key]:
            gone += 1
            continue
        apart = lambda p: max(abs(p[0] - x), abs(p[1] - y))
        near = min(places[key], key=apart)
        far = max(far, apart(near))
        places[key].remove(near)
    return gone, far


def row(pair):
    a, b = map(json.loads, pair)
    assert a['key'] == b['key'], (a['key'], b['key'])
    if not a['tree'] or not b['tree']:
        return a['key'], None if a['tree'] or b['tree'] else [], 0, 0
    a['tree'].pop('blocks', None)
    gone, far = moved(lines(a['tree']), lines(b['tree']))
    compare.names.clear()
    one = compare.settle(a['tree'])
    compare.names.clear()
    report = Rows()
    report.walk(one, compare.settle(b['tree']), '', a['key'])
    return a['key'], report.found, gone, far


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('reference')
    parser.add_argument('native')
    parser.add_argument('--fields', type=int, default=0)
    parser.add_argument('--json')
    args = parser.parse_args()
    with open(args.reference) as one, open(args.native) as two, multiprocessing.get_context('fork').Pool(3) as pool:
        rows = pool.map(row, zip(one, two), chunksize=4)
    if args.json:
        json.dump(rows, open(args.json, 'w'), ensure_ascii=False)
    print(f'{sum(r[1] == [] for r in rows)} of {len(rows)} trees are equal')
    for key, found, gone, far in rows:
        if found is None:
            print(f'| {key} | not composed |')
        elif found:
            path, how, a, b, words = found[0]
            place = f'{gone} lines broken elsewhere' if gone else f'{far:.2f} px' if far > 0.01 else 'no'
            print(f'| {key} | {len(found)} | `{path}` {how}: {a[:40]} > {b[:40]} ({words}) | {place} |')
            for (path, how), n in collections.Counter(f[:2] for f in found).most_common(args.fields):
                a, b, words = next(f[2:] for f in found if f[:2] == (path, how))
                print(f'      {n:5} {path} {how}  {a} > {b}  ({words})')


if __name__ == '__main__':
    main()
