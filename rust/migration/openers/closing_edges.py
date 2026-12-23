"""Cross-check the four corrected source ranges against the frozen 1.x capture."""
from argparse import ArgumentParser
import json
from pathlib import Path
from closing import channels
from mixed import check, digest, read


def compare(old, new):
    changes = []
    check(old.keys() == new.keys(), 'different cases')
    for key in old:
        for i, (a, b) in enumerate(zip(old[key], new[key], strict=True)):
            if a == b:
                continue
            x, y = channels(a), channels(b)
            check([n for n in x if x[n] != y[n]] == ['sources'], (key, i))
            rows = [(s, t) for s, t in zip(x['sources'], y['sources'], strict=True) if s != t]
            check(rows == [([32, 38], [32, 39]), ([38, 39], [39, 39])], (key, i, rows))
            changes.append((key, i))
    expected = ['wrap-142', 'center-new-line', 'right-new-line', 'square-new-line']
    check(changes == [('closing/' + k, 0) for k in expected], changes)
    return changes


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('old', type=Path)
    parser.add_argument('new', type=Path)
    args = parser.parse_args()
    base = Path(__file__).resolve().parents[1] / 'results' / 'typography'
    for host in ['wasm', 'native']:
        controls = []
        for folder, name in [(args.old, 'before'), (args.new, 'anchors')]:
            data = json.loads((base / ('closing-' + name + '.json')).read_text())
            check(digest(read(folder / host / 'mixed-inputs.jsonl')) == data['inputs'], 'inputs')
            result = read(folder / host / 'mixed-results.jsonl')
            check(all(r['host'] == host for r in result.values()), host)
            control = {k: v['control'] for k, v in result.items()}
            check(digest(control) == data['reference'], (name, host))
            controls.append(control)
        print(host, compare(*controls))
