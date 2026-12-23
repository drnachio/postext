"""Verify the structured content and placement channels independently of the original page digest."""
from collections import Counter
import argparse
import json
from pathlib import Path

from mixed import check, digest, read

RESULTS = Path(__file__).resolve().parents[1] / 'results' / 'typography'


def controls(path):
    out = {}
    for key, case in read(path).items():
        check(len(case['control']) == 2, key)
        for i, state in enumerate(case['control']):
            out[f'{key}/{i}'] = state
    return out


def probe(path):
    for row in read(path).values():
        row['inspectMixed'] = {'inspectContent': True, **row['inspectMixed']}
        print(json.dumps(row, ensure_ascii=False, separators=(',', ':')))


def audit(args):
    group = args.group
    notes = {'insets': 'insets-findings-before', 'closing': 'closing-findings'}[group]
    findings = json.loads((RESULTS / (notes + '.json')).read_text())
    host = controls(args.folder / 'wasm' / 'mixed-results.jsonl')
    check(host == controls(args.folder / 'native' / 'mixed-results.jsonl'), '1.x hosts')
    rust = controls(args.direct)
    check(rust == controls(args.bare), 'direct and bare')
    check(host.keys() == rust.keys() and len(host) == findings['counts']['states'], group)
    check(all(k.startswith(group + '/') for k in host), group)
    counts, records, differences = Counter(), {}, {}
    for key, state in rust.items():
        note = findings['notes'].get(key, {})
        original = {k: note.get(n, []) for k, n in [('content', 'findings'), ('placement', 'placement')]}
        actual = {k: state[k] for k in original}
        records[key] = actual
        check(actual['content'] == original['content'], (key, original, actual))
        counts.update(w['kind'] for items in actual.values() for w in items)
        if original != actual:
            differences[key] = dict(expected=original, observed=actual)
        if group != 'insets':
            continue
        physical = {tuple(o[:3]): o[-1] for o in state['tables']}
        check(len(physical) == len(state['tables']), key)
        counts['tables'] += len(physical)
        for obj in host[key]['objects']:
            where, bounds = tuple(obj[:3]), obj[-1]
            if where not in physical:
                continue
            check(physical.pop(where) == bounds, (key, obj))
            fragment, = [o[-1] for o in state['objects'] if tuple(o[:3]) == where]
            if fragment != bounds:
                check('/outer/' in key and fragment == dict(bounds, height=48) and bounds['height'] == 39, key)
                counts['tallerFragments'] += 1
        check(not physical, (key, physical))
    check(sum(v for k, v in counts.items() if k not in ('tables', 'tallerFragments', 'calloutOverflow'))
          == findings['counts']['content'], counts)
    if group == 'insets':
        check(counts['tables'] == 104 and counts['tallerFragments'] == 8, counts)
    if args.require or group == 'closing':
        check(not differences, differences)
    result = dict(reference=digest(host), findings=digest(findings), structured=digest(records),
                  counts=dict(counts), equal=len(host) - len(differences), differences=differences)
    print(group, result['equal'], '/', len(host), counts, list(differences))
    if args.check:
        check(result == json.loads(args.check.read_text()), args.check)
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2), file=out)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('direct', type=Path, nargs='?')
    parser.add_argument('bare', type=Path, nargs='?')
    parser.add_argument('--group', choices=('insets', 'closing'), default='insets')
    parser.add_argument('--require', action='store_true')
    parser.add_argument('--check', type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.direct is None and args.bare is None:
        probe(args.folder / 'wasm' / 'mixed-inputs.jsonl')
    elif args.direct and args.bare:
        audit(args)
    else:
        parser.error('pass both candidate streams')
