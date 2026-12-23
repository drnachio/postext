"""Preserve original side-share rejections separately from successful layouts."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from mixed import check, digest, read


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('direct', type=Path)
    parser.add_argument('bare', type=Path)
    for name in ('before', 'output', 'check'):
        parser.add_argument('--' + name, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    hosts = ('wasm', 'native')
    cases, peer = (read(args.folder / h / 'mixed-inputs.jsonl') for h in hosts)
    check(cases == peer and len(cases) == 64, 'share inputs')
    runs = {h: read(args.folder / h / 'mixed-results.jsonl') for h in hosts}
    runs.update(direct=read(args.direct), bare=read(args.bare))
    check(all(list(run) == list(cases) for run in runs.values()), 'share case order')
    count, detail = Counter(), {}
    for key, case in cases.items():
        check(key.startswith('shares/') and case['inspectShares'], key)
        a, b, x, y = [run[key]['control'] for run in runs.values()]
        check(a == b and x == y, (key, 'host disagreement'))
        check(len(a) == 2 and a[0]['issues'] == a[1]['issues'], key)
        count['inputs'] += 1
        count['warnedInputs'] += bool(a[0]['issues'])
        count['referenceWarnings'] += len(a[0]['issues'])
        for state in a:
            check(len(state['issues']) == len(state['messages']), key)
            check(all(c[2]['width'] >= 3.99 for c in state['frames']), (key, 'width'))
        if isinstance(x, dict):
            check(set(x) == {'error'} and x['error'], (key, x))
            detail[key] = x
            count['rejectedInputs'] += 1
            continue
        check(len(x) == 2, key)
        count['acceptedInputs'] += 1
        fields = {}
        for op, left, right in zip(('open', 'edit'), a, x, strict=True):
            count['states'] += 1
            # The baseline has no query for side-column diagnostics.
            # An absent issue list denotes zero emitted issues.
            right = {'issues': [], **right}
            count['completeStates'] += left == right
            mismatch = []
            for name in ('frames', 'columns', 'issues', 'messages'):
                if right.get(name) == left[name]:
                    count[name] += 1
                else:
                    mismatch.append(name)
            if mismatch:
                fields[op] = mismatch
        if fields:
            detail[key] = fields
    print(dict(count))
    if args.require:
        check(not detail, detail)
    def controls(name):
        return digest({k: r['control'] for k, r in runs[name].items()})
    result = dict(inputs=digest(cases), reference=controls('wasm'), direct=controls('direct'),
                  coverage=dict(count), different=detail)
    if args.before:
        prior = json.loads(args.before.read_text())
        for name in ('inputs', 'reference'):
            check(result[name] == prior[name], name)
    if args.check:
        check(result == json.loads(args.check.read_text()), args.check)
    if args.output:
        with args.output.open('x') as out:
            json.dump(result, out, sort_keys=True, indent=2)
            out.write('\n')


if __name__ == '__main__':
    main()
