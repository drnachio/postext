"""Verify the revision of each box against its original and live sources."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path

from exchange import check, digest
from figure_fields import fingerprint
from figure_returns import CATALOG
from figure_checks import timing


def correct(expected, row):
    edits = row.get('edits', [])
    label = expected['status']
    if (row.get('markdown') != expected['after'] or row.get('fields') != CATALOG or
            row.get('changed') != (label != 'clean')):
        return False
    if label == 'clean':
        return not edits
    applied = [e for e in edits if e['status'] == 'applied']
    blocked = [e for e in edits if e['status'] != 'applied']
    if not applied or any(e.get('resourceId') or e.get('chapter') != 'body.md' for e in applied):
        return False
    if label == 'applied':
        return not blocked
    # The native reader skips generated text. The JS reader can add
    # a specific rejection. Both must still apply the other change.
    if label == 'generated':
        return all(e['status'] == 'rejected' and e.get('reason') == 'generated' for e in blocked)
    status = 'conflict' if label == 'changed-since-export' else 'rejected'
    return bool(blocked) and all(e['status'] == status and e.get('reason') == label for e in blocked)


def inspect(folder, prefix, output, before, previous, require, *, verify=correct, summarize=None):
    wanted = json.loads((folder / 'wanted.json').read_text())
    for key, info in wanted.items():
        check(info['archive'] == digest((folder / (key + '.docx')).read_bytes()), key, 'archive changed')
    record = dict(inputs=fingerprint(wanted), requests=digest((folder / 'requests').read_bytes()),
                  expected=dict(Counter(v['status'] for v in wanted.values())))
    runs, metrics = {}, {}
    for h in ('wasm', 'native', 'direct', 'bare'):
        rows = [json.loads(line) for line in Path(f'{prefix}-{h}.jsonl').read_text().splitlines()]
        runs[h] = {r['id']: r['result'] for r in rows}
        check(len(rows) == len(wanted) and runs[h].keys() == wanted.keys(), 'wrong inputs', h)
        if output:
            metrics[h] = timing(rows)
    check(runs['wasm'] == runs['native'], 'host differences')
    check(runs['direct'] == runs['bare'], 'Rust target differences')
    print('expected', record['expected'])
    for h in ('wasm', 'direct'):
        data = runs[h]
        failures, counts, reasons = {}, Counter(), Counter()
        for key, info in wanted.items():
            row = data[key]
            edits = row.get('edits', [])
            reasons.update(e['reason'] for e in edits if e.get('reason'))
            if verify(info, row):
                counts[info['status']] += 1
            else:
                failures[key] = row.get('error', [e.get('reason', e['status']) for e in edits])
        # A historical reader can split a UTF-16 pair. Preserve that
        # exact output for diagnosis without encoding invalid UTF-8.
        try:
            checksum = fingerprint(data)
        except UnicodeEncodeError:
            checksum = digest(json.dumps(data, sort_keys=True, ensure_ascii=True).encode())
        record[h] = dict(counts=dict(counts), failures=failures, hash=checksum, reasons=dict(reasons))
        if summarize:
            record[h]['source'] = summarize(wanted, data)
        print(h, dict(counts), 'failures', len(failures), dict(reasons))
        if require and failures:
            key = next(iter(failures))
            raise ValueError((key, wanted[key], data[key]))
    if before:
        old = json.loads(before.read_text())
        for field in ('inputs', 'requests', 'expected'):
            check(old[field] == record[field], field)
    if previous:
        old = json.loads(previous.read_text())
        for field in record:
            check(old[field] == record[field], field)
    if output:
        record['medians'] = metrics
        with output.open('x') as out:
            print(json.dumps(record, indent=2), file=out)


def main(description=__doc__, **options):
    parser = ArgumentParser(description=description)
    parser.add_argument('inputs', type=Path)
    parser.add_argument('prefix', type=Path)
    for arg in ('output', 'before', 'check'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    inspect(args.inputs, args.prefix, args.output, args.before, args.check, args.require, **options)


if __name__ == '__main__':
    main()
