"""Protect the complete body and each citing ordinal when moving terminal notes."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from last_notes import collisions
from mixed import check
from note_anchors import alternate, capture


def definitions(state):
    return {n['id']: (n['index'], [(l['text'], l['source']) for l in n['lines']]) for n in state['notes']}


def compare(before, after, baseline):
    result = {}
    a, left = capture(before, 'wasm', 64)
    b, right = capture(after, 'wasm', 64)
    check(a == capture(before, 'native', 64)[0] and b == capture(after, 'native', 64)[0], 'host parity')
    check(a['inputs'] == b['inputs'] == baseline['inputs'] and a['output'] == baseline['reference'], 'recording')
    check(list(left) == list(right), 'order')
    changed, counts = {}, Counter()
    for key in left:
        for i, (x, y) in enumerate(zip(left[key]['control'], right[key]['control'], strict=True)):
            counts['states'] += 1
            counts['notes'] += len(y['notes'])
            check(x['citers'] == y['citers'] and definitions(x) == definitions(y), key)
            check(Counter(n['id'] for n in y['notes']) == Counter(list(y['citers'])), key)
            check(all(n['index'] == y['citers'][n['id']] for n in y['notes']), key)
            check(not collisions(y), key)
            check(all(x[k] == y[k] for k in x if k not in ('pages', 'areas', 'notes')), key)
            check(y['pages'][:len(x['pages'])] == x['pages'], key)
            check(0 <= len(y['pages']) - len(x['pages']) <= 1, key)
            for n in y['notes']:
                area, = [a[2] for a in y['areas'] if n['id'] in a[3] and a[:2] == [n['page'], n['column']]]
                check(all(l['frame']['y'] >= area['y'] - .01 and
                          l['frame']['y'] + l['frame']['height'] <= area['y'] + area['height'] + .01
                          for l in n['lines']), key)
            old = collisions(x)
            if x == y:
                check(not old, key)
                continue
            counts.update(old)
            if not old:
                check(i == 1 and key.endswith('/nested'), key)
                counts['gridClearance'] += 1
            counts['addedPages'] += len(y['pages']) - len(x['pages'])
            changed[key + ('/edit' if i else '/open')] = [x['areas'], y['areas']]
    check(counts == Counter(states=128, notes=256, BoxOverlaps=49, LineOverlaps=37,
                            gridClearance=4, addedPages=40), counts)
    check(len(changed) == 53, 'affected states')
    result.update(before=a, corrected=b, counts=counts, changes=changed)
    print(counts, len(changed), 'changes')
    return result


def main(comparison, description):
    parser = ArgumentParser(description=description)
    for name in ('before', 'after', 'baseline'):
        parser.add_argument(name, type=Path)
    for name in ('check', 'output', 'paired', 'cost'):
        parser.add_argument('--' + name, type=Path)
    args = parser.parse_args()
    if args.cost and not args.paired:
        parser.error('--cost needs --paired')
    result = comparison(args.before, args.after, json.loads(args.baseline.read_text()))
    if args.check:
        check(result == json.loads(args.check.read_text()), 'note record changed')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2, allow_nan=False), file=out)
    if args.paired:
        costs = alternate(result, args.paired, 64)
        if args.cost:
            with args.cost.open('x') as out:
                print(json.dumps(costs, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main(compare, __doc__)
