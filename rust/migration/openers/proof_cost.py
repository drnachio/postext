"""Balance writer order across both Rust targets and both JS hosts."""
from argparse import ArgumentParser
import json
from pathlib import Path
from statistics import median

from exchange import check
from figure_fields import timing
from proof_returns import CASES, FILES

# Each of the six possible orders appears once. 1.x changes in C alone.
ORDER = 'ABCCBABCAACBCABBAC'


def compare(folder, earlier, latest):
    controls = {
        'A': dict(direct=earlier/'upright', bare=earlier/'uprightw', wasm=earlier/'wasm', native=earlier/'native'),
        'B': dict(direct=earlier/'aligned', bare=earlier/'alignedw'),
        'C': dict(direct=latest/'isolated', bare=latest/'isolatedw', wasm=latest/'wasm', native=latest/'native'),
    }
    runs = {letter: {host: [] for host in roots} for letter, roots in controls.items()}
    for n, letter in enumerate(ORDER):
        run = folder / f'{letter}{n}'
        for host, reference in controls[letter].items():
            result = run / host
            for case in CASES:
                for file in FILES:
                    name = Path(case) / file
                    check((result / name).read_bytes() == (reference / name).read_bytes(),
                          run, host, name, 'archive changed')
            runs[letter][host].append(timing(result, CASES, FILES))
    medians = {}
    for letter, sets in runs.items():
        medians[letter] = {}
        for host, trials in sets.items():
            check(len(trials) == 6, letter, host, 'incomplete')
            summary = {file: {key: round(median(row[file][key] for row in trials), 6)
                              for key in trials[0][file]} for file in FILES}
            medians[letter][host] = summary
            print(letter, host, summary['facsimile.docx'])
    return dict(order=ORDER, unit='ms', samples=101, warmups=5, runs=runs, medians=medians)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    for key in ('folder', 'earlier', 'latest'):
        parser.add_argument(key, type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    evidence = compare(args.folder, args.earlier, args.latest)
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(evidence, indent=2), file=out)
