"""Audit mathematical proof marks at the original size and in two other measures."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from statistics import median
import runpy
from mixed import check, digest
from proof_squares import inputs

geometry = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'math-geometry-diff.py'))
paint = geometry['paint']
samples = geometry['samples']


def rows(path):
    with path.open() as f:
        return [json.loads(row) for row in f]


def logical(row):
    inner = row.get('math', row)
    return {k: inner.get(k) for k in ('mathml', 'unsupported', 'unknownMacros', 'labels', 'error')} | {
        k: row.get(k) for k in ('braille', 'ascii')}


def report(geom, source, direct, probe, timed):
    controls = list(inputs())
    n = len(controls)
    metrics = ('widthPx', 'heightPx', 'ascentPx', 'depthPx', 'viewBox', 'scale', 'error')
    def ink(row):
        return {k: row.get(k) for k in (*metrics, 'paths')}
    cases, timings = {}, {}
    for h in ('wasm', 'native', 'direct'):
        data = rows(geom / ((direct if h == 'direct' else h) + '.jsonl'))
        check(len(data) == n * (106 if timed else 1), ('sample count', h, len(data)))
        plain = rows(source / ((probe if h == 'direct' else h) + '-logical.jsonl'))
        check(len(plain) == n, ('logical count', h))
        for i, row in enumerate(data):
            expected = controls[i % n]
            check(all(row[k] == v for k, v in expected.items()), (h, i, expected))
            check(ink(row) == ink(data[i % n]), (h, i, 'unstable geometry'))
        cases[h] = []
        for i, row in enumerate(plain):
            check(all(row[k] == controls[i][k] for k in ('tex', 'display')), (h, i, 'different formula'))
            cases[h].append(ink(data[i]) | logical(row))
        if timed:
            per_case = [samples(data[5*n + i::n]) for i in range(n)]
            timings[h] = {k: list(map(median, zip(*(r[k] for r in per_case), strict=True))) for k in per_case[0]}
    check(cases['wasm'] == cases['native'], '1.x hosts')
    matched, totals, differences = Counter(), Counter(), []
    largest = 0.
    for i, (a, b) in enumerate(zip(cases['wasm'], cases['direct'], strict=True)):
        totals['cases'] += 1
        totals['originalPaths'] += len(a['paths'])
        totals['directPaths'] += len(b['paths'])
        fields = ['labels', 'mathml', 'unknownMacros', 'unsupported', 'braille', 'ascii', *metrics]
        bad = [name for name in fields if a[name] != b[name]]
        why = paint(a['paths'], b['paths'])
        if why:
            bad.append(why)
        else:
            for x, y in zip(geometry['coords'](a['paths']), geometry['coords'](b['paths']), strict=True):
                if isinstance(x, float):
                    largest = max(largest, abs(x-y))
        for name in fields:
            matched[name] += int(name not in bad)
        matched['paint'] += int(not why)
        matched['all'] += int(not bad)
        if bad:
            differences.append(dict(index=i, fields=bad))
    return dict(inputs=digest(controls), reference=digest(cases['wasm']), direct=digest(cases['direct']),
                totals=dict(totals), equal=dict(matched), largestPaintError=largest, different=differences), timings


def main():
    parser = ArgumentParser(description=__doc__)
    for name in ('geometry', 'logical'):
        parser.add_argument(name, type=Path)
    for name in ('direct', 'probe'):
        parser.add_argument(name)
    for name in ('check', 'output', 'before'):
        parser.add_argument('--' + name, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    result, timings = report(args.geometry, args.logical, args.direct, args.probe, bool(args.output))
    print(result['totals'], result['equal'], result['largestPaintError'])
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('inputs', 'reference'):
            check(result[field] == old[field], field)
    if args.require:
        check(not result['different'], result['different'])
    if args.check:
        old = json.loads(args.check.read_text())
        for field in result:
            check(result[field] == old[field], field)
    if args.output:
        result['medians'] = timings
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main()
