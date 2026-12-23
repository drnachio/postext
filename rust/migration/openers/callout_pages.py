"""Audit positioned title origins, headers and label geometry across four engines."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from mixed import check, digest, read, timed


def channels(state):
    boxes = state['boxes']
    return {
        'pages': state['pages'],
        'frames': [[b['page'], b['frame']] for b in boxes],
        'headers': [[t['lines'] for t in b['title']] for b in boxes],
        'sources': [[t['source'] for t in b['title']] for b in boxes],
        'labels': [b['labels'] for b in boxes],
        'rules': [b['rules'] for b in boxes],
    }


def count(state, totals):
    totals['states'] += 1
    totals['pages'] += len(state['pages'])
    for box in state['boxes']:
        totals['frames'] += 1
        totals['labels'] += len(box['labels'])
        totals['rules'] += len(box['rules'])
        for t in box['title']:
            totals['headers'] += 1
            totals['lines'] += len(t['lines'])
            totals['authored'] += int(t['source'] is not None)


def main():
    parser = ArgumentParser(description=__doc__)
    for name in ('folder', 'direct', 'bare'):
        parser.add_argument(name, type=Path)
    for name in ('before', 'output', 'check'):
        parser.add_argument('--' + name, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    cases, other = (read(args.folder / h / 'mixed-inputs.jsonl') for h in ('wasm', 'native'))
    check(cases == other and len(cases) == 40, 'callout input set')
    runs = {h: read(args.folder / h / 'mixed-results.jsonl') for h in ('wasm', 'native')}
    runs.update(direct=read(args.direct), bare=read(args.bare))
    check(all(list(s) == list(cases) for s in runs.values()), 'input order')
    counts, matched, changes = Counter(), Counter(), {}
    for key, row in cases.items():
        check(key.startswith('tabs/') and row['inspectCallouts'], key)
        left = row['markdown'].encode('utf-16-le')[:2 * row['at']].decode('utf-16-le')
        check(len(left.encode()) == row['inspectMixed']['start'], (key, 'edit offset'))
        for h in ('wasm', 'native'):
            check(runs[h][key]['host'] == h, key)
        host, node, direct, bare = [r[key]['control'] for r in runs.values()]
        check(host == node and len(host) == 2, (key, '1.x hosts'))
        check(direct == bare and len(bare) == 2, (key, 'Rust targets'))
        for i, (a, b) in enumerate(zip(host, direct, strict=True)):
            count(a, counts)
            x, y = channels(a), channels(b)
            matched['all'] += int(a == b)
            fields = []
            for name in x:
                matched[name] += int(x[name] == y[name])
                if x[name] != y[name]:
                    fields.append(name)
            if fields:
                changes[key + ('/edit' if i else '/open')] = fields
            check(bool(fields) == (a != b), (key, 'unclassified change'))
    def state_hash(host):
        return digest({k: r['control'] for k, r in runs[host].items()})
    result = dict(inputs=digest(cases), reference=state_hash('wasm'), direct=state_hash('direct'),
                  totals=dict(counts), equal=dict(matched), different=changes)
    print(result['totals'], result['equal'])
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('inputs', 'reference', 'totals'):
            check(old[field] == result[field], field)
    if args.require:
        check(not changes, changes)
    if args.check:
        old = json.loads(args.check.read_text())
        for field in result:
            check(old[field] == result[field], field)
    if args.output:
        result['medians'] = {h: timed(rows) for h, rows in runs.items()}
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main()
