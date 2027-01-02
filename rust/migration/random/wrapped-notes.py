"""Reproduce the bottom wrap and note checks (#2867).

    python3 -B rust/migration/random/wrapped-notes.py > "$d/cases.jsonl"
    "$before" "$d/cases.jsonl" "$d/before.jsonl"
    "$native" "$d/cases.jsonl" "$d/native.jsonl"
    python3 -B rust/migration/random/wrapped-notes.py "$d"

Use the document_tree example and fonts of run.py, with dd281f2655 for before.
"""
from collections import Counter, defaultdict
from copy import deepcopy
from itertools import product
import json
from pathlib import Path
import sys

import faults
import run


def sentence(count):
    words = 'The river rises in the hills and runs for many miles through a dry valley before it meets the sea '
    words += 'at a wide mouth where boats wait for the evening tide. '
    return ' '.join((words * 5).split()[:count]).rstrip('.') + '.'


def figure(n, h, place):
    svg = (f"<svg xmlns='http://www.w3.org/2000/svg' width='300' height='{h}' viewBox='0 0 300 {h}'>"
           f"<rect width='300' height='{h}' fill='#446688'/></svg>")
    return dict(id=f'f{n}', typeId='figure', kind='svg', svg=dict(source=svg, width=300, height=h),
                caption='The garden.', placement=place)


def cases():
    seed = run.made('wrap', 61, 131)
    first = ['same', 'opposite', 'plain', 'chapter', 'page', 'inline', 'callout']
    extra = ['pair', 'triple', 'stack', 'mirror', 'reversed', 'first', 'head', 'two']
    sets = [(first, [0, 14, 30, 61], [90, 200, 300], [20, 65, 112]), (extra, [0, 37], [100, 285], [20, 73, 125])]
    for choices in sets:
        for layout, side, kind, opening, height, size in product(['single', 'double'], ['start', 'end'], *choices):
            case = deepcopy(seed)
            config = case['config']
            config['layout']['layoutType'] = layout
            config['page']['width']['value'] = 900 if layout == 'double' else 488
            place = dict(position='bottom', wrap=side, width=.3)
            other = 'end' if side == 'start' else 'start'
            text = sentence(opening) + '\n\n' if opening else ''
            if kind == 'first':
                text = 'Begin here.[^a]\n\n' + text
            if kind == 'head':
                place['position'] = 'top'
            if kind == 'reversed':
                config['direction'] = 'rtl'
            if kind in ('mirror', 'chapter'):
                config['footnotes'] = dict(placement='chapterEnd')
            if kind == 'two':
                config['footnotes'] = dict(placement='spread')
            case['resources'] = pictures = []
            if kind in ('inline', 'callout'):
                attr = ' placement="bottom"' if kind == 'callout' else ''
                text += f':::callout{{type="note" wrap="{side}" width="0.3"{attr}}}\n{sentence(height // 5)}\n:::\n\n'
            else:
                pictures.append(figure(0, height, place))
                text += 'As :ref{id="f0"} shows. '
            if kind in ('same', 'opposite', 'plain') or kind in extra:
                second = dict(place, wrap=other, position='bottom')
                if kind == 'plain':
                    second = dict(position='auto')
                if kind == 'same':
                    second = place
                if kind == 'stack':
                    second = dict(place, width=.23)
                pictures.append(figure(1, 182, second))
                text += sentence(19) + '\n\nAs :ref{id="f1"} shows. '
                if kind in extra:
                    text += sentence(23) + '\n\n'
                    if kind == 'triple':
                        pictures.append(figure(2, 60, dict(place, width=.22)))
                        text += 'As :ref{id="f2"} shows. '
                    text += sentence(size) + '[^b]\n\n[^b]: ' + sentence(29)
                    if kind == 'first':
                        text += '\n\n[^a]: ' + sentence(34)
                    text += '\n\n' + sentence(48)
                else:
                    text += sentence(size) + '\n\n' + sentence(43)
            else:
                text += sentence(10) + '\n\n' + sentence(size) + '[^a]\n\n[^a]: ' + sentence(29)
            case['markdown'] = text
            case['key'] = f'{layout} {side} {kind} {opening} {height} {size}'
            yield case


def by_role(tree):
    text = [[], []]
    for page in tree['pages']:
        blocks = [b for c in page['columns'] for b in c['blocks']]
        for items, stream in zip([blocks, page.get('floats', [])], text):
            for block in items:
                for line in block.get('lines', []):
                    stream.extend(c for c in line.get('text', '') if c.isalpha())
    return text


def check(folder):
    totals = defaultdict(Counter)
    with (folder / 'before.jsonl').open() as before, (folder / 'native.jsonl').open() as native:
        for case, a, b in zip(cases(), map(json.loads, before), map(json.loads, native), strict=True):
            key = case['key']
            assert a['key'] == key == b['key'] and b['tree']['converged'], key
            old, new = (faults.counts(entry['tree']) for entry in (a, b))
            # A note may precede body text that now moves to the next page.
            assert by_role(a['tree']) == by_role(b['tree']), key
            assert old['letters'] == new['letters'] and not new['overlaps'] and not new['off the sheet'], key
            for name, result in [('before', old), ('native', new)]:
                totals[name].update(result)
                totals[name]['books'] += 1
                totals[name]['affected'] += bool(result['overlaps'])
    for name, counts in totals.items():
        print(name, dict(counts))


if __name__ == '__main__':
    if len(sys.argv) > 1:
        check(Path(sys.argv[1]))
    else:
        for document in cases():
            print(json.dumps(document, ensure_ascii=False))
