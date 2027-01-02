"""Reproduce the placement of resources inside a split box (#2870).

    python3 -B rust/migration/random/boxed-figures.py > "$d/cases.json"
    bun rust/migration/tree/reference.mjs "$d/cases.json" "$d/ref.ndjson"
    "$native" "$d/cases.json" "$d/native.ndjson"
    WIDE=1 EDITS=12 "$native" "$d/cases.json" "$d/edited.ndjson"
    python3 -B rust/migration/random/boxed-figures.py "$d/ref.ndjson" "$d/native.ndjson"

Use the 1.149.1 reference, fonts and document_tree example in REVIEW.md.
"""
from collections import Counter
from copy import deepcopy
from itertools import product
import json
from pathlib import Path
import sys

import faults

TREE = Path(__file__).resolve().parents[1] / 'tree'
sys.path.insert(0, str(TREE))
import compare

FIGURE = '::resource{id="a"}'
CITE = 'Vea la :ref{id="a"}.'
PARAGRAPH = ('La mañana es apacible. El barco toma rumbo al puerto. La carrera se disputa al sur de Valencia. '
             'Las olas avanzan hacia la costa con lentitud.')


def divided(case):
    lead, rest = case['markdown'].split(':::callout')
    start, tail = rest.split('\n:::')
    attr, body = start.split('\n', 1)
    left, right = body.split('\n\n' + CITE)
    sizes = [0, 1, 3]
    for how, place, depth, shift, grid in product(['cite', 'embed'], ['here', 'top', 'bottom', 'auto'],
                                                 sizes, sizes, ['single', 'double']):
        row = deepcopy(case)
        row['key'] = f'{how} {place} {depth} {shift} {grid}'
        picture = row['resources'][0]
        if place == 'auto':
            del picture['placement']
        else:
            picture['placement']['position'] = place
        row['config']['layout']['layoutType'] = grid
        mid = CITE if how == 'cite' else FIGURE
        content = ['Primera.'] + [left.strip()] * shift + [mid, 'Última.'] + [right.strip()] * depth
        row['markdown'] = lead + ':::callout' + attr + '\n' + '\n\n'.join(content) + '\n:::' + tail
        yield row


def variants(case):
    shapes = ['only', 'start', 'nested', 'group', 'parallel', 'repeated', 'first', 'last', 'cited',
              'page', 'groupPage', 'parallelPage', 'nestedPage', 'wrap', 'side', 'float', 'keep', 'style']
    for how, place, n in product(shapes, ['top', 'bottom', 'auto', 'here'], [1, 8, 17, 26]):
        row = deepcopy(case)
        row['key'] = f'{how} {place} {n}'
        picture = row['resources'][0]
        cfg = row['config']
        style = cfg['calloutStyles'][0]
        picture['placement'] = dict(position=place)
        if how == 'style':
            del picture['placement']
            cfg['resourceTypes'] = [dict(id='figure', name='Figura', shortName='Fig.',
                                         defaultPlacement=dict(position=place))]
        if how == 'page' or how.endswith('Page'):
            picture['placement']['span'] = 'page'
            how = how.removesuffix('Page')
        if how == 'side':
            picture['placement']['span'] = 'side'
            cfg['layout'].update(layoutType='oneAndHalf', sideColumnPercent=30, sideColumnRole='floats')
        if how == 'wrap':
            picture['placement'].update(wrap='start', width=0.35)
        if how == 'float':
            style['placement'] = 'top'
        if how == 'keep':
            style['keepTogether'] = True
        lead = CITE if how == 'first' else 'Antes del viaje.'
        tail = CITE if how == 'last' else 'Fin de la historia.'
        opening = CITE if how == 'cited' else 'Primero.'
        mid = FIGURE
        if how == 'nested':
            mid = f':::callout{{type="note"}}\nDentro.\n\n{mid}\n\nSigue.\n:::'
        if how == 'repeated':
            mid += '\n\nEntre dos figuras.\n\n' + FIGURE
        words = [PARAGRAPH] * n
        content = [opening] + words + [mid, 'Segundo.'] + [PARAGRAPH] * 8
        if how == 'only':
            content = [FIGURE]
        if how == 'start':
            content = [mid] + words
        mark = '::::' if how == 'nested' else ':::'
        if how in ('group', 'parallel'):
            split = f' breaks={n + 2}' if how == 'parallel' else ''
            fence = f'columns{{count=2{split}}}'
        else:
            fence = 'callout{type="note"}'
        body = '\n\n'.join(content)
        row['markdown'] = f'{lead}\n\n{mark}{fence}\n{body}\n{mark}\n\n{tail}'
        yield row


def cases():
    samples = json.loads((TREE / 'book-sample.json').read_text())
    case = next(row for row in samples if row['key'] == 'figure cited in a divided box bottom 50')
    del case['tree']
    yield from divided(case)
    yield from variants(case)


def blocks(tree):
    for i, page in enumerate(tree['pages']):
        for j, column in enumerate(page['columns']):
            for block in column['blocks']:
                yield i, j, block


def boxes(tree):
    for i, page in enumerate(tree['pages']):
        for item in page.get('floats', []):
            if item['type'] == 'resource':
                yield ('float', i, item.get('columnIndex')), item
    for i, j, item in blocks(tree):
        if item['type'] == 'resource':
            body = item['resourceBlock']['bodyRect']
            assert body.get('x', 0) + body['width'] <= item['bbox']['width'] + 0.5
            yield ('inline', i, j), item


def misses(tree):
    """Children outside their container's source interval, including the second parallel stream."""
    for page in tree['pages']:
        for column in page['columns']:
            owners = {v['containerId']: v for v in column['blocks'] if v['type'] == 'callout'}
            for child in column['blocks']:
                if child['type'] != 'callout' and child.get('containerId') in owners:
                    parent = owners[child['containerId']]
                    yield child['sourceStart'] < parent['sourceStart'] or child['sourceEnd'] > parent['sourceEnd']


def lines(tree):
    # A shorter prefix in the first stream changes the physical order in
    # which the streams are traversed. Check each literal line in source order.
    content = [item for _, _, item in blocks(tree) if item.get('lines')]
    return [line['text'] for item in sorted(content, key=lambda x: x['sourceStart']) for line in item['lines']]


def fields(first, second, key):
    report = compare.Report(None)
    first.pop('blocks', None)
    compare.names.clear()
    a = compare.settle(first)
    compare.names.clear()
    report.walk(a, compare.settle(second), '', key)
    return {path.split('.')[-1] for path, _ in report.rows}


def shifts():
    """Checked variations in column cuts and spacing. Values in px at 144 dpi."""
    for name in ['first', 'last', 'cited', 'page', 'float', 'keep', 'style']:
        yield f'{name} here 8', 20.255905512
    yield 'first bottom 8', 0
    for name in ['parallel', 'parallelPage']:
        yield f'{name} here 26', 72
        for position in ['top', 'bottom', 'auto']:
            yield f'{name} {position} 26', (48 if name == 'parallelPage' else 0)


def check(reference, native):
    results = Counter()
    changes = dict(shifts())
    with open(reference) as old, open(native) as new:
        for case, x, y in zip(cases(), map(json.loads, old), map(json.loads, new), strict=True):
            key = case['key']
            assert x['key'] == y['key'] == key
            a, b = x['tree'], y['tree']
            assert a and b, key
            assert len(a['pages']) == len(b['pages']) and lines(a) == lines(b), key
            assert not any(misses(b)), key
            results['old source misses'] += sum(misses(a))
            results.update(faults.counts(b))
            for (p, left), (q, right) in zip(boxes(a), boxes(b), strict=True):
                assert p == q, key
                captions = lambda v: [l['text'] for l in v['resourceBlock'].get('captionLines', [])]
                assert captions(left) == captions(right), key
                for field in ['x', 'y', 'width', 'height']:
                    change = changes.get(key, 0) if field == 'y' else 0
                    assert abs(right['bbox'][field] - left['bbox'][field] - change) < 1e-6, (key, field)
            diff = fields(a, b, key)
            if not diff:
                results['equal'] += 1
            elif diff <= {'sourceStart', 'sourceEnd'}:
                results['source intervals'] += 1
            else:
                assert key in changes, (key, diff)
                del changes[key]
                results['column cuts'] += 1
    assert not changes, changes
    assert results == Counter(letters=1248656, pages=729, equal=373,
                              **{'source intervals': 43, 'column cuts': 16, 'old source misses': 261}), results
    print(results)


if __name__ == '__main__':
    if len(sys.argv) == 1:
        print(json.dumps({'cases': list(cases())}, ensure_ascii=False))
    else:
        check(*sys.argv[1:])
