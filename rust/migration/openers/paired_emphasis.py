"""Time the same old fixed returns in both readers. Verify every revision first."""
from argparse import ArgumentParser
import json
from pathlib import Path
from statistics import median

from exchange import check, digest
from figure_checks import timing
from figure_fields import fingerprint

FILES = Path(__file__).resolve().parents[1] / 'results' / 'word'
ORDER = 'ABBA' * 3


def inputs(original, selected, prepare, suite):
    control = json.loads((FILES / f'{suite}-before.json').read_text())
    all_cases = json.loads((original / 'wanted.json').read_text())
    requests = (original / 'requests').read_bytes()
    check(control['inputs'] == fingerprint(all_cases), 'test inputs changed')
    check(control['requests'] == digest(requests), 'test requests changed')
    fixed = {json.loads(r)['id']: r for r in requests.splitlines(True) if '-facsimile-' in json.loads(r)['id']}
    check(len(fixed) == (32 if suite == 'bidi-reviews-edges' else 298), 'unexpected case count')
    if prepare:
        selected.mkdir()
        (selected / 'requests').write_bytes(b''.join(fixed.values()))
    check((selected / 'requests').read_bytes() == b''.join(fixed.values()), 'selected requests changed')
    for key in fixed:
        path = selected / (key + '.docx')
        if prepare:
            with path.open('xb') as f:
                f.write((original / path.name).read_bytes())
        check(all_cases[key]['archive'] == digest(path.read_bytes()), key, 'archive changed')
    return list(all_cases), list(fixed)


def read(path, keys):
    rows = [json.loads(r) for r in path.read_text().splitlines()]
    check([r['id'] for r in rows] == keys, path, 'wrong order')
    return rows, {r['id']: r['result'] for r in rows}


def compare(original, selected, prefix, before, guarded, keys, fixed, suite):
    # One control run plus four warm-ups before the 101 recorded observations.
    result = dict(order=ORDER, cases=len(fixed), samples=101, warmups=5,
                  requests=digest((selected / 'requests').read_bytes()))
    for host in ('wasm', 'native', 'direct', 'bare'):
        versions = result[host] = {}
        kind = 'wasm' if host in ('wasm', 'native') else 'direct'
        for label, name, reference in [('A', 'before', before), ('B', 'retained' if suite == 'bidi-reviews-edges' else 'guarded', guarded)]:
            control = json.loads((FILES / f'{suite}-{name}.json').read_text())
            _, baseline = read(original / f'{reference}-{host}.jsonl', keys)
            check(fingerprint(baseline) == control[kind]['hash'], reference, host, 'revision baseline')
            expected = {k: baseline[k] for k in fixed}
            series = []
            for n, which in enumerate(ORDER):
                if which != label:
                    continue
                rows, actual = read(selected / f'{prefix}{label}{n}-{host}.jsonl', fixed)
                check(actual == expected, label, n, host, 'review mismatch')
                series.append(timing(rows)['facsimile'])
            stats = dict(ms=[round(median(v), 6) for v in zip(*(s['ms'] for s in series), strict=True)])
            for key in ('allocations', 'requestedBytes'):
                if key in series[0]:
                    stats[key] = median(s[key] for s in series)
            versions[label] = dict(control=fingerprint(expected), runs=series, medians=stats)
            print(host, label, stats)
    return result


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('original', type=Path, help='all legacy returns with complete revision controls')
    parser.add_argument('selected', type=Path, help='directory for the fixed-layout subset')
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument('--prepare', action='store_true')
    action.add_argument('--compare', nargs=3, metavar=('PREFIX', 'BEFORE', 'GUARDED'))
    parser.add_argument('--boundaries', action='store_true', help='use the 64 continuation tests')
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    suite = 'bidi-reviews-edges' if args.boundaries else 'proof-reviews'
    all_keys, fixed_keys = inputs(args.original, args.selected, args.prepare, suite)
    if args.compare:
        data = compare(args.original, args.selected, *args.compare, all_keys, fixed_keys, suite)
        if args.output:
            with args.output.open('x') as out:
                print(json.dumps(data, indent=2, allow_nan=False), file=out)
