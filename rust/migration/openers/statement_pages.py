"""Compare inserted statement paragraphs and their neighbours, including zero-width sources."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from mixed import check, digest, read, timed


def channels(state):
    boxes, rows = state['boxes'], state['rows']
    lines = [line for r in rows for line in r['lines']]
    return {
        'pages': state['pages'],
        'frames': [[b['page'], b['frame']] for b in boxes],
        'headings': [[b['title'], b['labels'], b['rules']] for b in boxes],
        'order': [[r['page'], r['column'], r['index'], r['kind'], r['generated']] for r in rows],
        'generated': [r for r in rows if r['generated']],
        'markers': [r['marker'] for r in rows if r['marker'] is not None],
        'text': [l['text'] for l in lines],
        'sources': [l['source'] for l in lines],
        'positions': [[l['frame'], l['baseline']] for l in lines],
        'warnings': state['warnings'],
    }


def count(state, totals):
    totals['states'] += 1
    totals['pages'] += len(state['pages'])
    totals['boxes'] += len(state['boxes'])
    for r in state['rows']:
        totals['blocks'] += 1
        totals['lines'] += len(r['lines'])
        totals['markers'] += int(r['marker'] is not None)
        if r['generated']:
            totals['detached'] += 1
            for line in r['lines']:
                a, b = line['source']
                check(a == b, ('editable generated line', line))
                totals['detachedLines'] += 1


def main(group='statements', expected=31, fields_of=channels, coverage=None, description=__doc__, verify=None):
    parser = ArgumentParser(description=description)
    for name in ('folder', 'direct', 'bare'):
        parser.add_argument(name, type=Path)
    for name in ('before', 'output', 'check'):
        parser.add_argument('--' + name, type=Path)
    parser.add_argument('--require', action='store_true')
    if verify:
        parser.add_argument('--verify', action='store_true')
    parser.add_argument('--math', type=Path, help='same 1.x inputs composed with the math engine ready')
    args = parser.parse_args()
    cases, other = (read(args.folder / h / 'mixed-inputs.jsonl') for h in ('wasm', 'native'))
    check(cases == other and len(cases) == expected, group + ' input set')
    runs = {h: read(args.folder / h / 'mixed-results.jsonl') for h in ('wasm', 'native')}
    runs.update(direct=read(args.direct), bare=read(args.bare))
    check(all(list(s) == list(cases) for s in runs.values()), 'input order')
    counts, matched, changes = Counter(), Counter(), {}
    actual = Counter()
    for key, row in cases.items():
        if group in ('cuts', 'nested', 'columns'):
            selected = row['inspectMixed']['inspectContent']
        elif group in ('side', 'directnotes', 'turns'):
            selected = row['inspectTailbands']
        else:
            selected = row['inspect' + group.title()]
        check(key.startswith(group + '/') and selected, key)
        left = row['markdown'].encode('utf-16-le')[:2 * row['at']].decode('utf-16-le')
        check(len(left.encode()) == row['inspectMixed']['start'], (key, 'edit offset'))
        for h in ('wasm', 'native'):
            check(runs[h][key]['host'] == h, key)
        host, node, direct, bare = [r[key]['control'] for r in runs.values()]
        check(host == node and len(host) == 2, (key, '1.x hosts'))
        check(direct == bare and len(bare) == 2, (key, 'Rust targets'))
        for i, (a, b) in enumerate(zip(host, direct, strict=True)):
            count(a, counts)
            count(b, Counter())
            x, y = fields_of(a), fields_of(b)
            if coverage:
                coverage(key, a, b, actual)
            matched['all'] += int(x == y)
            fields = []
            for name in x:
                matched[name] += int(x[name] == y[name])
                if x[name] != y[name]:
                    fields.append(name)
            if fields:
                changes[key + ('/edit' if i else '/open')] = fields
            if not coverage:
                check(bool(fields) == (a != b), (key, 'unclassified change'))
    def state_hash(host):
        return digest({k: r['control'] for k, r in runs[host].items()})
    result = dict(inputs=digest(cases), reference=state_hash('wasm'), direct=state_hash('direct'),
                  totals=dict(counts), equal=dict(matched), different=changes)
    if coverage:
        result['coverage'] = dict(actual)
        print(result['coverage'])
    print(result['totals'], result['equal'])
    if args.math:
        check(group == 'statements', group)
        ready = {}
        for h in ('wasm', 'native'):
            check(read(args.math / h / 'mixed-inputs.jsonl') == cases, h)
            warmed = read(args.math / h / 'mixed-results.jsonl')
            check(list(warmed) == list(cases), h)
            for key, item in warmed.items():
                reference = runs[h][key]['control']
                observed = item['control']
                if key == 'statements/formula':
                    check(reference != observed and observed == runs['direct'][key]['control'], (h, key))
                else:
                    check(reference == observed, (h, key))
            ready[h] = digest({k: r['control'] for k, r in warmed.items()})
        check(ready['wasm'] == ready['native'], ready)
        result['mathReady'] = ready['wasm']
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('inputs', 'reference', 'totals'):
            check(old[field] == result[field], field)
    if args.require:
        check(not changes, changes)
    if verify and args.verify:
        verify(result)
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
