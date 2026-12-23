"""Summarise independent ABBA runs of the retained callout requests."""
from argparse import ArgumentParser
import json
from pathlib import Path
from statistics import median


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--output', type=Path)
    parser.add_argument('--check', type=Path)
    parser.add_argument('--columns', action='store_true')
    parser.add_argument('--side', action='store_true')
    args = parser.parse_args()
    order = 'abba' * 3
    runs = []
    for i, group in enumerate(order):
        record = json.loads((args.folder / f'{i}{group}.json').read_text())
        assert record['samples'] == 1001 and record['legacy'] == (group == 'a')
        runs.append(record['record'])
    summary = {}
    for group in ('a', 'b'):
        summary[group] = {}
        for host in ('node', 'wasm'):
            values = {}
            rows = [r[host] for g, r in zip(order, runs, strict=True) if g == group]
            expected = {'fragment', 'caret', 'select', 'page'}
            if args.side:
                expected.update(('diagnostic', 'diagnostics'))
            elif group == 'b':
                expected.update(('child', 'notices') if args.columns else ('line',))
            assert len(rows) == 6 and all(set(r) == expected for r in rows)
            for op in rows[0]:
                lengths = {r[op]['bytes'] for r in rows}
                assert len(lengths) == 1
                ms = [round(median(r[op]['ms'][k] for r in rows), 7) for k in range(3)]
                assert 0 < ms[0] <= ms[1] <= ms[2]
                values[op] = dict(bytes=lengths.pop(), ms=ms)
                print(group, host, op, values[op])
            summary[group][host] = values
        for key in summary[group]['node']:
            assert summary[group]['node'][key]['bytes'] == summary[group]['wasm'][key]['bytes']
    proof = dict(order=order, samples=1001, warmups=25, medians=summary, runs=runs)
    if args.check:
        old = json.loads(args.check.read_text())
        for group, hosts in summary.items():
            for host, ops in hosts.items():
                for op, row in ops.items():
                    assert old['medians'][group][host][op]['bytes'] == row['bytes']
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(proof, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main()
