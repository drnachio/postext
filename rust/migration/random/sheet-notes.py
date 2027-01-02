"""Reproduce the template note checks (#2865) without updating any reference.

    python3 -B rust/migration/random/sheet-notes.py > "$d/cases.jsonl"
    "$before" "$d/cases.jsonl" "$d/before.jsonl"
    "$native" "$d/cases.jsonl" "$d/native.jsonl"
    python3 -B rust/migration/random/sheet-notes.py "$d"

Use e6b0831d6d for before, and the document_tree example and fonts of run.py.
Do not pass the full file to an unbounded 1.x process (#2864).
"""
from collections import Counter, defaultdict
from copy import deepcopy
from itertools import product
import json
import math
from pathlib import Path
import sys

import run


def cases():
    seed = run.made('mixed', 63, 152)
    for long in (False, True):
        modes = ['auto', 'turned', 'shrink'] if long else ['auto', 'fixed', 'shrink', 'warn', 'turned', 'column']
        lines = [1, 14, 20, 22, 24, 25] if long else [1, 14, 18, 20, 21, 22, 23, 24, 25]
        for layout, mode, size, count, after in product(['single', 'double'], modes, lines, [1, 3, 7], [0, 1]):
            case = deepcopy(seed)
            case.pop('chapters', None)
            case['resources'] = []
            config = case['config']
            config['layout']['layoutType'] = layout
            frame = dict(name='body', flow=True, width=dict(value=400, unit='px'), height='auto')
            config['pageTemplates'] = [dict(id='p', frames=[frame])]
            if mode in ('fixed', 'shrink', 'warn'):
                frame['height'] = dict(value={'fixed': 500, 'shrink': 450, 'warn': 140}[mode], unit='px')
            if mode == 'turned':
                frame['rotate'] = 5
            if mode == 'column':
                frame['columns'] = 2
            text = ''.join(f'Row {n+1}. \\\\\n' for n in range(size - 1))
            text += 'Read this' + ''.join(f'[^{n}]' for n in range(count)) + '.'
            tail = ('The river rises in the hills and runs for many miles through the dry valley '
                    'all the way to the sea. ') * (12 if count == 1 else 3) + 'The end.'
            definitions = '\n\n'.join(f'[^{n}]: Note number {n}.' + (' ' + tail if long else '') for n in range(count))
            following = 'After the page. ' + ('The mountain road takes us where the clouds begin. ' * 32 if long else '')
            case['markdown'] = '::::page{template=p}\n' + text + '\n::::\n\n' + definitions
            if after:
                case['markdown'] += '\n\n' + following
            case['key'] = f'{"long" if long else "short"} {layout} {mode} {size} {count} {after}'
            yield case


def bottom(page):
    """The exchange tree gives each frame's unscaled, unturned children."""
    frame, = page['composed']['frames']
    r = frame['rect']
    angle = math.radians(frame['rotate'])
    for child in page['floats']:
        if child['id'] not in frame['blockIds'] or not child['lines']:
            continue
        b = child['bbox']
        x = (b['x'] + b['width'] - r['x']) * frame['scale'] - r['width'] / 2
        y = (b['y'] + b['height'] - r['y']) * frame['scale'] - r['height'] / 2
        # The test turns clockwise by five degrees or leaves the frame upright.
        yield r['y'] + r['height'] / 2 + x * math.sin(angle) + y * math.cos(angle)


def read(tree, tally):
    sheet = tree['pages'][0]
    frame, = sheet['composed']['frames']
    if sheet.get('footnoteAreas'):
        tally['crossed'] += max(bottom(sheet)) > sheet['footnoteAreas'][0]['bbox']['y'] + .01
    tally['pages'] += len(tree['pages'])
    tally['warned'] += any(w['kind'] == 'frameOverflow' for w in tree.get('contentWarnings', []))
    text = defaultdict(str)
    wide = False
    for page in tree['pages']:
        blocks = [b for column in page['columns'] for b in column['blocks']]
        for block in blocks + page.get('floats', []):
            key = block.get('footnoteNote')
            for line in block.get('lines', []):
                text[key] += ''.join(c for c in line['text'] if c.isalnum())
                if key is not None and page['index'] and line['bbox']['width'] > block['bbox']['width'] + .5:
                    wide = True
    tally['wide'] += wide
    return text, frame['rect'], frame['scale'], frame['overflowPx'], frame['rotate']


def check(folder):
    totals = defaultdict(Counter)
    with (folder / 'before.jsonl').open() as before, (folder / 'native.jsonl').open() as native:
        for case, a, b in zip(cases(), map(json.loads, before), map(json.loads, native), strict=True):
            key = case['key']
            group = key.split()[0]
            assert a['key'] == key == b['key'] and b['tree']['converged'], key
            old = read(a['tree'], totals[group, 'before'])
            new = read(b['tree'], totals[group, 'native'])
            assert old == new, key
            count = int(key.split()[4])
            assert set(new[0]) == {None, *(str(i) for i in range(count))}, key
    for (group, engine), counts in totals.items():
        print(group, engine, dict(counts))
        if engine == 'native':
            assert not counts['crossed'] and not counts['wide']
            assert counts['warned'] == totals[group, 'before']['warned']


if __name__ == '__main__':
    if len(sys.argv) > 1:
        check(Path(sys.argv[1]))
    else:
        for document in cases():
            print(json.dumps(document, ensure_ascii=False))
