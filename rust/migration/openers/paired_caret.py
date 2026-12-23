"""Aggregate alternating 1.x caret runs. Guard input and geometry before timing."""
from argparse import ArgumentParser
import json
from pathlib import Path
from statistics import median
from mixed import check, digest, read, timed


def compare(folder):
    order = 'ABBA' * 3
    results = dict(order=order, samples=101, warmups=5)
    files = Path(__file__).resolve().parents[1] / 'results' / 'typography'
    for host in ['wasm', 'native']:
        versions = results[host] = {}
        for label, suffix in [('A', 'before'), ('B', 'direct')]:
            control = json.loads((files / ('closing-caret-' + suffix + '.json')).read_text())
            series = []
            for n, which in enumerate(order):
                if which != label:
                    continue
                d = folder / (which + str(n)) / host
                cases = read(d / 'caret-inputs.jsonl')
                rows = read(d / 'caret-results.jsonl')
                check(digest(cases) == control['inputs'] and list(cases) == list(rows), 'inputs')
                check(all(r['host'] == host for r in rows.values()), host)
                check(digest({k: r['control'] for k, r in rows.items()}) == control['controls'], suffix)
                series.append(timed(rows)['ms'])
            stats = {k: [median(xs) for xs in zip(*(s[k] for s in series), strict=True)] for k in series[0]}
            versions[label] = dict(control=control['controls'], runs=series, medians=stats)
            print(host, label, stats)
    return results


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    result = compare(args.folder)
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2, allow_nan=False), file=out)
