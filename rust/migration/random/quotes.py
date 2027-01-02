"""Reproduce the quotation and editing checks of decisions 610 and 611.

From the root with the faces, native executable and 1.x reference of run.py

    p=rust/migration/random/quotes.py
    python3 -B "$p" > "$d/quotes.jsonl"
    node rust/migration/tree/reference.mjs "$d/quotes.jsonl" "$d/old"
    "$native" "$d/quotes.jsonl" "$d/new"
    WIDE=1 EDITS=9 "$native" "$d/quotes.jsonl" "$d/unused" > "$d/edits"
    python3 -B "$p" "$d/old" "$d/new" "$d/edits"

Repeat with --variants on both Python invocations for the style and font
controls. Keep the keys stable as they also seed the edits.
"""
import argparse
from collections import Counter
import copy
import json
from pathlib import Path

import run


SAMPLES = (
    '）【”AVATAR', '“庭”AVATAR', '“庭”AVATAR。', '“A、B”AVATAR', '“A、B”AVATAR 。',
    'The “庭”AVATAR project', '“A”AVATAR 庭', 'AVATAR“庭”', 'AVATAR‘庭’',
    '庭“AVATAR”', '庭’sAVATAR', '庭’sAVATAR。', '“AAA”BB。', '“AA”**AVATAR** 庭',
    '“庭”**AVATAR**', '（庭）”AVATAR', '庭Wang’sBook', '庭Ty·Wang', '庭—AVATAR',
    '庭☀AVATAR', '庭…AVATAR', '“A、B”LongWord', 'A、B“庭”AVATAR', '（“B”）AVATAR',
    '…AVATAR。', '庭"x"AVATAR', '“A”AVATAR', '“A”AVATAR（', '庭AVATAR', '“庭”Room',
)

# The Latin-only negative control lacks 、。庭（. Still check every
# source character and edit. Flag any new difference outside this list.
MISSING = {
    3: (162, 168),
    5: (90, 96, 102, 114, 120, 132, 138, 174, 180, 186),
    12: (114, 120),
    24: tuple(range(90, 144, 6)),
    27: (144, 150),
}


def px(value):
    return {'value': value, 'unit': 'px'}


def cases(variants):
    base = run.made('cjk-lines', 2, 258)
    cfg = base['config']
    cfg['layout']['layoutType'] = 'single'
    margins = {side: px(40) for side in ('left', 'right', 'bottom', 'top')}
    cfg['page'].update(height=px(680), margins=margins)
    cfg['headings']['balancing'] = {'enabled': False}
    cfg['bodyText']['firstLineIndent'] = px(0)
    controls = {'default': {}, 'runt': {'tightenRunts': False, 'avoidRunts': False},
                'tight': {'tightenRunts': False}, 'hyphens': {'hyphenation': {'enabled': True}},
                'ja': {}, 'east': {'fontFamily': 'Noto Serif JP'}, 'face': {'fontFamily': 'EB Garamond'}}
    for index, text in enumerate(SAMPLES):
        if variants and index not in (3, 5, 12, 24, 27):
            continue
        for width in range(90, 222, 6):
            cfg['page']['width'] = px(80 + width)
            for name, changes in (controls if variants else {'': {}}).items():
                row = copy.deepcopy(base)
                row['config']['bodyText'].update(changes)
                if name == 'ja':
                    row['config']['locale'] = 'ja'
                row.update(key=f'{index} {width} {name}'.rstrip(), markdown=text)
                yield row


def lines(row, result):
    assert row['key'] == result['key'], (row['key'], result['key'])
    tree = result['tree']
    assert tree and len(tree['pages']) == 1, row['key']
    cuts = [line['text'] for col in tree['pages'][0]['columns'] for block in col['blocks']
            for line in block.get('lines', ()) if line['text'].strip()]
    source = row['markdown'].replace('**', '').replace(' ', '')
    actual = ''.join(line.removesuffix('-') for line in cuts).replace(' ', '')
    assert actual == source, (row['key'], source, actual)
    return cuts


def check(rows, old, new, edits):
    counts = Counter()
    with old.open() as a, new.open() as b, edits.open() as c:
        for row, left, right, log in zip(rows, a, b, c, strict=True):
            key = row['key']
            assert log.startswith(key + ' kept '), log
            sample, width, *option = key.split()
            before, after = (lines(row, json.loads(record)) for record in (left, right))
            if before == after:
                counts['equal cuts'] += 1
            elif (row['markdown'] == '…AVATAR。' and width in ('102', '108') and before == ['…', 'AVATAR', '。']
                  and after == ['…', 'AVATA-', 'R。']):
                counts['full stop retained'] += 1
            elif option == ['face'] and int(width) in MISSING.get(int(sample), ()):
                counts['missing glyphs'] += 1
            else:
                raise AssertionError((key, before, after))
    print(dict(counts))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--variants', action='store_true')
    parser.add_argument('paths', nargs='*', type=Path)
    args = parser.parse_args()
    inputs = cases(args.variants)
    if not args.paths:
        for item in inputs:
            print(json.dumps(item, ensure_ascii=False))
    elif len(args.paths) == 3:
        check(inputs, *args.paths)
    else:
        parser.error('give old trees, new trees and the edit log together')
