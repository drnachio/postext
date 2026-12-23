"""Audit generated mark offsets, selection, caret and Word permissions in both hosts."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from mixed import check, digest, read, timed


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    for name in ('output', 'check', 'before'):
        parser.add_argument('--' + name, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    hosts = ['wasm', 'native']
    inputs, other = (read(args.folder / h / 'caret-inputs.jsonl') for h in hosts)
    check(inputs == other and len(inputs) == 32, 'input set')
    runs = {h: read(args.folder / h / 'caret-results.jsonl') for h in hosts}
    check(all(list(s) == list(inputs) for s in runs.values()), 'input order')
    counts, differences = Counter(), {}
    controls = {}
    for key, row in inputs.items():
        for h in hosts:
            check(runs[h][key]['host'] == h, key)
        a, b = [v[key]['control'] for v in runs.values()]
        check(a == b, (key, 'different backends'))
        controls[key] = a
        end, wrap = row['end'], row['wrap']
        source = row['markdown'].encode('utf-16-le')
        def splits_pair(i):
            return 0 < i < len(source) // 2 and 0xdc <= source[2*i+1] <= 0xdf
        check(not splits_pair(end), key)
        counts['documents'] += 1
        counts['isolated'] += int(wrap)
        counts['hits'] += len(a['offsets'])
        counts['unsafeHits'] += sum(splits_pair(i) for i in a['offsets'])
        counts['unsafeBreaks'] += int(any(map(splits_pair, a['boundary'])))
        check(a['map'][-1][-1] == -1, (key, 'mark is editable in Word'))
        y, x = a['written']
        caret = a['caret']
        rects = a['rects']
        # Width from the final placed segment is independent of the
        # caret and source ranges. Permit only arithmetic noise in x.
        checks = dict(tail=a['tail'] == [end, end],
                      boundary=a['boundary'] == [end]*3 if wrap else a['boundary'][0] == a['boundary'][2] == end,
                      hits=all(i == end for i in a['offsets']),
                      caret=caret[1] == y and abs(caret[0] - x) <= 1e-12,
                      selection=bool(rects) and all(t['y'] == y and t['width'] > 0 for t in rects)
                      and abs(max(t['x'] + t['width'] for t in rects) - x) <= 1e-12)
        failed = [k for k, v in checks.items() if not v]
        counts['complete'] += int(not failed)
        for k, v in checks.items():
            counts[k + 'Correct'] += int(v)
        if failed:
            differences[key] = failed
    result = dict(inputs=digest(inputs), controls=digest(controls), totals=dict(counts), different=differences)
    for part in ('print', 'written', 'map'):
        result[part] = digest({k: v[part] for k, v in controls.items()})
    print(result['totals'])
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('inputs', 'print', 'written', 'map'):
            check(result[field] == old[field], field)
    if args.require:
        check(not differences and not counts['unsafeHits'] and not counts['unsafeBreaks'], differences)
    if args.check:
        old = json.loads(args.check.read_text())
        for field, value in result.items():
            check(value == old[field], field)
    if args.output:
        result['medians'] = {h: timed(rows) for h, rows in runs.items()}
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main()
