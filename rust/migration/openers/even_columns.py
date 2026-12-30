#!/usr/bin/env python3
"""Write the places that 1.x gives to the books of `tests/even_columns.rs`.

    even_columns.py [CASES.json]

A book needs `name`, `config`, `chapters` and `resources`; `pages` is written
again. In a book with a `fault`, which says what 1.x does wrong, `own` has the
places of the native engine. Only such a book needs its example. In a book
with `heights` the heights of its columns are written again too.
The variables are those of `random/README.md`.
"""
import json, os, pathlib, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
CASES = HERE.parents[1] / 'crates/engine/tests/even_columns/cases.json'


def rows(page):
    """The lines of a page, and what it shows without any."""
    row = lambda box, text: [round(box['x'], 1), round(box['y'], 1), text.strip()[:10]]
    out = []
    for block in [b for c in page['columns'] for b in c['blocks']] + page.get('floats', []):
        lines = [l for l in block.get('lines', []) if l['text'].strip()]
        if (not lines or block['type'] == 'resource') and block['bbox']['height'] > .05:
            out.append(row(block['bbox'], block.get('resourceId') or block['type']))
        out += [row(l['bbox'], l['text']) for l in lines]
    blank = [[0, 0, k] for k in ('blankForParity', 'blankForForce') if page.get(k) is True]
    return blank + sorted(out, key=lambda r: (r[1], r[0]))


def main():
    path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else CASES
    books = json.loads(path.read_text(encoding='utf-8'))
    for b in books:
        chapters = [{'file': f'{n}.md', 'title': 'T', 'markdown': text} for n, text in enumerate(b['chapters'])]
        b['case'] = {'key': b['name'], 'markdown': '', 'config': b['config'], 'resources': b['resources'], 'chapters': chapters}
    with tempfile.TemporaryDirectory() as folder:
        given, out = pathlib.Path(folder) / 'cases.jsonl', pathlib.Path(folder) / 'trees'
        given.write_text(''.join(json.dumps(b.pop('case')) + '\n' for b in books), encoding='utf-8')
        read = lambda: [json.loads(line) for line in out.read_text(encoding='utf-8').splitlines()]
        subprocess.run(['node', 'reference.mjs', given, out], cwd=HERE.parent / 'tree', check=True)
        trees = read()
        own = trees
        if any('fault' in b for b in books):
            subprocess.run([os.environ['NATIVE'], given, out], check=True)
            own = read()
    for b, t, o in zip(books, trees, own, strict=True):
        b['pages'] = [rows(p) for p in t['tree']['pages']]
        if 'heights' in b:
            b['heights'] = [[round(c['bbox']['height'], 1) for c in p['columns']] for p in t['tree']['pages']]
        if 'fault' in b:
            b['own'] = [rows(p) for p in o['tree']['pages']]
    path.write_text('[\n' + ',\n'.join(json.dumps(b, ensure_ascii=False) for b in books) + '\n]\n', encoding='utf-8')


if __name__ == '__main__':
    main()
