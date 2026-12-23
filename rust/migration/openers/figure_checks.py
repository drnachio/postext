"""Verify the two possible owners of a returned caption or note."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from statistics import median

from exchange import check, digest
from figure_fields import expected, fingerprint
from figure_returns import CASES, CATALOG


def goal(info, legacy):
    """Derive the correct revision from the fixture, independent of the embedded map."""
    name, file = info['case'], info['file']
    chapter = info['markdown']
    fields = CATALOG.copy()
    if 'old' not in info:
        return chapter, fields, 'clean'
    fixed = file == 'facsimile.docx'
    if legacy and fixed and ':::figure{' in chapter:
        return chapter, fields, 'ambiguous-figure-map'
    if info.get('conflict'):
        return chapter, fields, 'changed-since-export'
    role, old = info['field'], info['old']
    index = int(role == 'note')
    # The old Rust manuscript writer printed only the catalog, even
    # at a fence. Its returned edits still address the catalog.
    if legacy and not fixed and info['writer'] == 'direct':
        places = [None] * info['copies']
    else:
        places = []
        for field, text, target, span, _ in expected(name, file)['fields']:
            if field == role and old in text:
                places.append(span[0] if target['kind'] == 'markdown' else None)
    check(len(places) == info['copies'], info, places)
    occurrence = info['occurrence']
    if occurrence == 'split' and len(set(places)) == 1:
        return chapter, fields, 'figure-copies'
    edits = {}
    for i, start in enumerate(places):
        if occurrence not in (i, 'both', 'split'):
            continue
        new = 'port' if occurrence == 'split' and i else info['new']
        if start is None:
            fields[index] = CATALOG[index].replace(old, new, 1)
        else:
            # Offsets in these fixtures fit in one UTF-16 unit per scalar.
            edits[chapter.index(old, start)] = new
    for at, new in sorted(edits.items(), reverse=True):
        chapter = chapter[:at] + new + chapter[at + len(old):]
    return chapter, fields, 'applied'


def problems(info, result, legacy):
    chapter, fields, outcome = goal(info, legacy)
    if 'error' in result:
        return ['error']
    wrong = []
    if result['markdown'] != chapter:
        wrong.append('markdown')
    if result['fields'] != fields:
        wrong.append('catalog')
    if result['changed'] != (outcome == 'applied'):
        wrong.append('changed')
    edits = result['edits']
    if outcome == 'clean':
        ok = not edits
    elif outcome == 'applied':
        ok = bool(edits) and all(e['status'] == 'applied' for e in edits)
        ok &= {e.get('field') for e in edits} == (
            ({None} if chapter != info['markdown'] else set()) |
            ({info['field']} if fields != CATALOG else set()))
        ok &= all(e.get('resourceId') == 'lamp' if 'field' in e
                  else e.get('chapter') == 'body.md' for e in edits)
    else:
        status = 'rejected' if outcome == 'ambiguous-figure-map' else 'conflict'
        ok = bool(edits) and all(e['status'] == status and e.get('reason') == outcome for e in edits)
        if outcome == 'figure-copies':
            ok &= len(edits) == 2 and len({e['after'] for e in edits}) == 2
    if not ok:
        wrong.append('edits')
    return wrong


def inspect(cases, results, legacy):
    check(results.keys() == cases.keys(), 'missing results')
    counts, differences = Counter(), {}
    for key, info in cases.items():
        data = results[key]
        issues = problems(info, data, legacy)
        counts['inputs'] += 1
        counts['matched'] += not issues
        if 'error' in data:
            counts[data['error']] += 1
        else:
            counts.update(data['diagnostics'])
        if issues:
            counts.update(issues)
            differences[key] = issues
    return dict(counts=dict(counts), differences=differences, hash=fingerprint(results))


def timing(rows):
    results = {}
    # The fixture itself can be called "book". Read the rightmost
    # format component, after the fixture and before the optional edit.
    batches = {file: [] for file in ('book', 'manuscript', 'facsimile', 'embedded')}
    for row in rows:
        kind = next((piece for piece in reversed(row['id'].split('-')) if piece in batches), None)
        check(kind is not None, 'missing document variant', row['id'])
        batches[kind].append(row)
    for word, batch in batches.items():
        if not batch:
            continue
        times = [round(median(r['ms'][i] for r in batch), 6) for i in range(3)]
        extra = {key: median(r[key] for r in batch)
                 for key in ('allocations', 'requestedBytes') if key in batch[0]}
        results[word] = dict(inputs=len(batch), ms=times, **extra)
    check(sum(v['inputs'] for v in results.values()) == len(rows), 'unclassified or ambiguous review timing')
    return results


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('inputs', type=Path)
    parser.add_argument('prefix', type=Path)
    for arg in ('output', 'before', 'check'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--legacy', action='store_true')
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    cases = json.loads((args.inputs / 'changes.json').read_text())
    for key, info in cases.items():
        check(info['case'] in CASES, key)
        check(info['archive'] == digest((args.inputs / (key + '.docx')).read_bytes()), key, 'archive changed')
    hosts, metrics = {}, {}
    for h in ('wasm', 'native', 'direct', 'bare'):
        rows = [json.loads(line) for line in Path(f'{args.prefix}-{h}.jsonl').read_text().splitlines()]
        hosts[h] = {r['id']: r['result'] for r in rows}
        check(len(rows) == len(hosts[h]), 'duplicate inputs', h)
        if args.output:
            metrics[h] = timing(rows)
    check(hosts['wasm'] == hosts['native'], 'host differences')
    check(hosts['direct'] == hosts['bare'], 'Rust target differences')
    counts = Counter(goal(info, args.legacy)[2] for info in cases.values())
    record = dict(legacy=args.legacy, inputs=fingerprint(cases), expected=dict(counts))
    print('expected', record['expected'])
    for h in ('wasm', 'direct'):
        record[h] = inspect(cases, hosts[h], args.legacy)
        print(h, record[h]['counts'])
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('legacy', 'inputs', 'expected'):
            check(record[field] == old[field], field)
    if args.check:
        old = json.loads(args.check.read_text())
        for field in record:
            check(record[field] == old[field], field)
    if args.require:
        for h in ('wasm', 'direct'):
            wrong = record[h]['differences']
            if wrong:
                key = next(iter(wrong))
                raise ValueError((h, key, wrong[key], hosts[h][key], goal(cases[key], args.legacy)))
    if args.output:
        record['medians'] = metrics
        with args.output.open('x') as out:
            print(json.dumps(record, indent=2), file=out)


if __name__ == '__main__':
    main()
