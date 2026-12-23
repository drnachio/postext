"""Pin every unchanged field when correcting the citation ordinal of a note float."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from statistics import median

from mixed import check, digest, read, timed


def capture(folder, host, size=58):
    inputs = read(folder / host / 'mixed-inputs.jsonl')
    rows = read(folder / host / 'mixed-results.jsonl')
    check(list(inputs) == list(rows) and len(rows) == size, host)
    check(all(r['host'] == host for r in rows.values()), host)
    return dict(inputs=digest(inputs), output=digest({k:r['control'] for k,r in rows.items()})), rows


def expected(folder):
    control, rows = capture(folder, 'wasm')
    check(control == capture(folder, 'native')[0], '1.x hosts')
    counts, fixes = Counter(), {}
    for key, row in rows.items():
        for phase, state in zip(('open', 'edit'), row['control'], strict=True):
            counts['states'] += 1
            check(Counter(list(state['citers'])) == Counter(n['id'] for n in state['notes']), key)
            for n in state['notes']:
                counts['notes'] += 1
                index = state['citers'][n['id']]
                if n['index'] != index:
                    counts['indices'] += 1
                    fixes.setdefault(key + '/' + phase, []).append([n['id'], n['index'], index])
                    n['index'] = index
    check(counts == dict(states=116, notes=200, indices=122) and len(fixes)==74, counts)
    return dict(before=control, corrected=dict(inputs=control['inputs'],
                output=digest({k:r['control'] for k,r in rows.items()})), counts=counts, changes=fixes)


def verify(reference, after):
    for h in ('wasm','native'):
        current, rows = capture(after,h)
        check(current == reference['corrected'], (h, 'expected only the 122 citing index changes', current))
        check(all(n['index']==s['citers'][n['id']] for r in rows.values()
                  for s in r['control'] for n in s['notes']), h)
    print('Both hosts match the independent correction in all 116 states.')


def alternate(reference, paired, size=58):
    result = dict(order='ABBA' * 3, samples=101, warmups=5, inputs=reference['before']['inputs'])
    for h in ('wasm','native'):
        summary = result[h] = {}
        for label, key in [('A','before'),('B','corrected')]:
            runs = []
            for n, letter in enumerate(result['order']):
                if letter != label:
                    continue
                folder = paired / f'{label}{n}'
                record, rows = capture(folder, h, size)
                check(record == reference[key], (folder, h))
                check(all(row['count'] == result['samples'] for row in rows.values()), (folder, 'sample count'))
                runs.append(timed(rows)['ms'])
            medians = {op:[round(median(v),7) for v in zip(*(run[op] for run in runs),strict=True)] for op in runs[0]}
            print(h, label, medians)
            summary[label] = dict(output=reference[key]['output'], runs=runs, medians=medians)
    return result


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    for name in ('check','output','after','paired','cost'):
        parser.add_argument('--'+name, type=Path)
    args = parser.parse_args()
    if args.cost and not args.paired:
        parser.error('--cost needs --paired')
    reference = expected(args.before)
    print(dict(reference['counts']), len(reference['changes']), 'affected states')
    if args.check:
        check(reference == json.loads(args.check.read_text()), 'before recording changed')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(reference,indent=2), file=out)
    if args.after:
        verify(reference, args.after)
    if args.paired:
        summary = alternate(reference,args.paired)
        if args.cost:
            with args.cost.open('x') as out:
                print(json.dumps(summary,indent=2),file=out)
