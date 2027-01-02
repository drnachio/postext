"""Replay the 78 inputs without a 1.149.1 result in decision 596 (#2864).

    python3 -B rust/migration/random/stalled.py > "$d/cases.jsonl"
    "$native" "$d/cases.jsonl" "$d/native.jsonl"
    python3 -B rust/migration/random/stalled.py "$d/native.jsonl"

Use the document_tree example and fonts of run.py. For historical comparisons
use run.trees with a four-second wait per result. Do not send these inputs to
the old reference process without a limit.
"""
from collections import Counter, defaultdict
import json
import re
import sys

import faults
import run


# Indices of the affected inputs, in seed order from 61 to 64.
INDICES = {
    'grid-sections': [
        [80, 127, 181], [1, 37, 89, 125, 193], [40, 87, 92, 186], [12, 29, 42, 69, 90, 99],
    ],
    'holes': [
        [30, 58, 65, 91, 104, 163, 196, 198], [13, 17, 36, 45, 77, 151],
        [9, 15, 97, 113, 139, 153, 199], [82, 87, 112, 119, 123, 170, 177, 180],
    ],
    'mixed': [
        [2, 47, 52, 86, 113, 119, 135, 138, 143, 159], [54, 64, 85, 91, 107, 199],
        [26, 75, 94, 95, 107, 152, 162, 176], [38, 83, 86, 91, 159, 167, 174],
    ],
}


def cases():
    for kind, seeds in INDICES.items():
        for seed, indices in enumerate(seeds, 61):
            for index in indices:
                yield run.made(kind, seed, index)


def letters(text):
    return ''.join(c.lower() for c in text if c.isalpha())


def author_text(case):
    """The subset written by these generators. Compare each side of a
    generated reference separately. The two hidden part bodies have no page.
    """
    for chapter in case.get('chapters') or [case]:
        hidden = False
        for line in chapter['markdown'].splitlines():
            if line.startswith(':::part{') and case['config'].get('parts', {}).get('page') is False:
                hidden = True
            if line == ':::':
                hidden = False
            if hidden or line.startswith((':::', '::resource', '$$', '```', 'a+b=c')):
                continue
            content = re.sub(r'\[\^[^]]+\]:?|\{style=\w+\}', '', line)
            for part in re.split(r':ref\{.*?\}', content):
                if letters(part):
                    yield letters(part)


def check(case, tree):
    key = case['key']
    assert tree['converged'] and tree['pages'], key
    assert not faults.misprinted(tree), key
    blocks = defaultdict(list)
    equations = []
    for page in tree['pages']:
        body = [block for column in page['columns'] for block in column['blocks']]
        for block in body + page.get('floats', []):
            if block['type'] == 'mathDisplay':
                equations.append(block['tex'].strip())
            # Rejoin continued paragraphs and the columns of a designed frame.
            name = re.sub(r'(-cont-.*|-c[0-9]+$)', '', block['id'])
            blocks[name].extend(letters(line['text']) for line in block.get('lines', []))
    text = [''.join(rows) for rows in blocks.values()]
    parts = sorted(author_text(case), key=len, reverse=True)
    for part in parts:
        # Count each occurrence once, including repeated list items.
        for i, block in sorted(enumerate(text), key=lambda pair: len(pair[1])):
            if part in block:
                text[i] = block.replace(part, '|', 1)
                break
        else:
            raise AssertionError((key, part))
    count = sum(ch['markdown'].count('a+b=c') for ch in case.get('chapters') or [case])
    assert equations == ['a+b=c'] * count, key
    counts = faults.counts(tree)
    assert not counts['overlaps'], key
    # This book requests a picture taller than the frame with fitting disabled.
    if counts['off the sheet']:
        assert key == 'grid-sections 61/181' and counts['off the sheet'] == 1, key
    return dict(counts, books=1, passages=len(parts), equations=count)


if __name__ == '__main__':
    if len(sys.argv) == 1:
        for document in cases():
            print(json.dumps(document, ensure_ascii=False))
    else:
        totals = Counter()
        notices = Counter()
        with open(sys.argv[1], encoding='utf-8') as stream:
            for document, row in zip(cases(), map(json.loads, stream), strict=True):
                assert row['key'] == document['key']
                totals.update(check(document, row['tree']))
                notices.update(w['kind'] for w in row['tree'].get('contentWarnings', []))
        print(dict(totals))
        print(dict(notices))
