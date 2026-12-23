"""Interleave two native callout writers and verify every result against its own record."""
from argparse import ArgumentParser
import json
from pathlib import Path
from statistics import median

from word_boxes import CASES, FILES, HERE, check, read, timing


def measure(directory, sections=None):
    order = 'ABBA' * 3
    runs = {'A': [], 'B': []}
    controls = {k: json.loads((HERE.parent / 'results' / 'word' / f'boxes-{suffix}.json').read_text())['direct']
                for k, suffix in [('A', 'before'), ('B', 'flow')]}
    if sections:
        from word_sections import CASES as cases
        controls = dict(zip('AB', sections, strict=True))
    else:
        cases = CASES
    for i, key in enumerate(order):
        d = directory / f'{key}{i}'
        if sections:
            for case in cases:
                for file in FILES:
                    name = Path(case) / file
                    check((d / name).read_bytes() == (controls[key] / name).read_bytes(), d, name, 'archive changed')
        else:
            _, observed = read(d)
            check(observed == controls[key], d, 'archive changed')
        runs[key].append(timing(d, cases))
    summary = {}
    for key, rows in runs.items():
        summary[key] = {file: {field: round(median(row[file][field] for row in rows), 6)
                               for field in rows[0][file]} for file in FILES}
        print(key, summary[key])
    return dict(order=order, samples=101, warmups=5, unit='ms', runs=runs, medians=summary)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--output', type=Path)
    parser.add_argument('--sections', type=Path, nargs=2, metavar=('BEFORE', 'AFTER'))
    args = parser.parse_args()
    evidence = measure(args.directory, args.sections)
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(evidence, indent=2), file=out)
