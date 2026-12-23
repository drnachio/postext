"""Interleave two Rust revisions and require each run to match its recorded state hash."""
from argparse import ArgumentParser
import json
from pathlib import Path
from statistics import median

from mixed import check, digest, read, timed


def measure(folder, files):
    controls = [json.loads(p.read_text()) for p in files]
    # The ordinary page probe hashes each document first. Keep both
    # published hash schemes so the historical baselines stay usable.
    nested = 'native' in controls[0]
    if nested:
        check(controls[0]['reference'] == controls[1]['reference'], 'ordinary page reference')
        inputs = controls[0]['reference']['inputs']
    else:
        for prop in ('inputs', 'reference'):
            check(controls[0][prop] == controls[1][prop], prop)
        inputs = controls[0]['inputs']
    result = dict(order='ABBA' * 3, samples=101, warmups=5, inputs=inputs)
    for target in ('direct', 'bare'):
        summary = result[target] = {}
        for label, expected in zip('AB', controls, strict=True):
            runs = []
            target_hash = expected['native' if nested else 'direct']
            for n, key in enumerate(result['order']):
                if key != label:
                    continue
                path = folder / f'{label}{n}-{target}.jsonl'
                measurements = read(path)
                payloads = {k: digest(r['control']) if nested else r['control'] for k, r in measurements.items()}
                check(digest(payloads) == target_hash, path)
                runs.append(timed(measurements))
            data = {}
            for field, ops in runs[0].items():
                data[field] = {}
                for name in ops:
                    samples = zip(*(r[field][name] for r in runs), strict=True)
                    data[field][name] = [round(median(s), 7) for s in samples]
            print(target, label, data)
            summary[label] = dict(control=target_hash, runs=runs, medians=data)
    return result


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('controls', type=Path, nargs=2)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    evidence = measure(args.folder, args.controls)
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(evidence, indent=2, allow_nan=False), file=out)
