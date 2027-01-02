"""Recheck the 17 shorter printed texts in the book review (#2862, #2877).

From rust/migration with the environment of random/README.md, run
    python3 -B random/shorter.py
Use the 1.149.1 reference and a native document_tree with CSL enabled.
"""
from collections import Counter
import json
from pathlib import Path
import re
import tempfile

import faults
import run
from stalled import letters


# How the old box was divided, followed by the native divisions. An
# additional full copy in the old output can stand between two fragments.
CALLOUTS = {
    'grid-sections 61/19': ((158, 67), (225,)),
    'grid-keep 64/165': ((134, 91), (75, 150)),
    'grid-balance 64/155': ((95, 130), (225,)),
    'grid-gutters 61/11': ((75, 150), (225,)),
    'grid-gutters 62/52': ((50, 94, 81), (50, 175)),
    'grid-gutters 63/89': ((78, 147), (225,)),
    'grid-floats 61/159': ((37, 188), (225,)),
    'grid-floats 63/81': ((225,), (225,)),
}

# Letters only, in their printed order. The first eight differences
# affect bibliography entries. The last is a shortened note.
CITATIONS = {
    'medley 62/29': 'T Bob Iron',
    'medley 62/62': 'Bob T Iron',
    'medley 63/15': 'Ann M Salt',
    'medley 63/21': 'Ann M Salt',
    'medley 63/60': 'E Cam and T Bob On sand M Ann Salt',
    'medley 64/73': 'References T Bob Iron',
    'medley 64/142': 'Ann M Salt',
    'medley 64/143': 'E Cam and T Bob On sand M Ann Salt',
    'medley 64/169': 'Bob Iron',
}


def cases():
    for key in (*CALLOUTS, *CITATIONS):
        kind, address = key.split()
        seed, index = map(int, address.split('/'))
        yield run.made(kind, seed, index)


def printed(tree):
    return letters(''.join(text for page in tree['pages'] for _, text, _ in faults.rows(page)))


def parts(tree):
    for page in tree['pages']:
        columns = [b for col in page['columns'] for b in col['blocks']]
        for block in columns + (page.get('floats') or []):
            yield letters(''.join(line['text'] for line in block.get('lines') or []))


def fragments(key, tree, passage, sizes, extra):
    remaining = Counter(parts(tree))
    at = 0
    for size in sizes:
        piece = passage[at:at + size]
        remaining[piece] -= 1
        assert remaining[piece] >= 0, (key, at, size)
        at += size
    assert at == len(passage) and remaining[passage] == extra, (key, remaining[passage])


def check(case, old, new):
    key = case['key']
    assert key == old['key'] == new['key']
    a, b = old['tree'], new['tree']
    first, second = printed(a), printed(b)
    if key in CITATIONS:
        assert case['config']['parts']['page'] is False
        passage = letters(CITATIONS[key])
        assert passage in first and first.replace(passage, '', 1) == second, key
        if key == 'medley 64/169':
            notes = [line.strip() for p in b['pages'] for _, line, _ in faults.rows(p)]
            assert '2 Tom Bob, Iron (2021).' in notes and '3 Bob, Iron.' not in notes
    else:
        source = '\n'.join(c['markdown'] for c in case.get('chapters') or [case])
        boxes = re.findall(r':::callout[^\n]*\n(.*?)\n:::', source, re.S)
        found = {letters(text) for text in boxes if len(letters(text)) == 225}
        assert len(found) == 1, (key, found)
        passage = found.pop()
        before, after = CALLOUTS[key]
        # A second chapter can legitimately contain another whole copy.
        copies = sum(letters(box) == passage for box in boxes)
        fragments(key, a, passage, before, copies)
        fragments(key, b, passage, after, copies - 1)
        # Floats and continued boxes can move relative to one another.
        start = 'theriverrises'
        assert first.count(start) == second.count(start) + 2 == letters(source).count(start) + 2, key
        assert Counter(first) == Counter(second + passage), key
    return len(first) - len(second)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as work:
        inputs = [json.dumps(case, ensure_ascii=False) + '\n' for case in cases()]
        before = run.trees(['node', 'reference.mjs'], inputs, Path(work), 30)
        after = run.trees([run.NATIVE], inputs, Path(work), 30)
        differences = [check(case, json.loads(a), json.loads(b))
                       for case, a, b in zip(cases(), before, after, strict=True)]
        assert sum(differences) == 1915
        print(f'{len(CALLOUTS)} repeated boxes, {len(CITATIONS)} hidden citations, '
              f'{sum(differences)} printed letters accounted for')
