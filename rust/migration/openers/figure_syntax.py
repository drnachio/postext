"""Replay edits at the delimiters of known figure values."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from zipfile import ZipFile

from exchange import check, digest
from figure_fields import fingerprint
from figure_returns import CASES, CATALOG, FILES, resource, rewrite
from figure_checks import timing

# Proposed word, expected raw representation or None for a refusal.
# Each row also changes a separate paragraph. A conflict at one figure
# must neither suppress that change nor redirect it to the catalog.
TRIALS = {
    'attributes': ('Hillside', [
        ('quotes', 'Day "over" sea', 'Day “over” sea'),
        ('brace', 'Hill} x', None),
        ('punctuation', 'Hill]', 'Hill]'),
        ('insert', 'Hillside at sea', 'Hillside at sea'),
        ('delete', '', ''),
        ('coast', 'Coast', 'Coast'),
    ]),
    'fence': ('river', [
        ('closer', 'ocean]', None),
        ('balanced', '[fjord]', '[fjord]'),
        ('opener', 'river [', None),
        ('premature', 'in] [a', None),
        ('brace', 'coast}', 'coast}'),
        ('sea', 'sea', 'sea'),
    ]),
    'late': ('island', [
        ('closer', 'rock]', None),
        ('opener', '[reef', None),
        ('insert', 'little island', 'little island'),
        ('reef', 'reef', 'reef'),
    ]),
}


def trials(case):
    md = CASES[case]['markdown']
    old, changes = TRIALS[case]
    for name, new, raw in changes:
        yield name, md, old, new, (md if raw is None else md.replace(old, raw)), (
            'figure-syntax' if raw is None else 'applied')
    other = [md.replace('resource="lamp"', 'resource="other"')]
    if case == 'attributes':
        other += [md.replace('caption=', 'title='), md.replace('"Hillside."', "'Hillside.'")]
    else:
        other.append(md.replace('::caption[', '::alt[') if case == 'fence' else md.replace('::note[', '::alt['))
    for i, current in enumerate(other):
        yield 'conflict' + str(i), current, old, 'Lake', current, 'changed-since-export'
    current = 'Local 🦉.\n\n' + md
    yield 'shifted', current, old, 'Lake', current.replace(old, 'Lake'), 'applied'


def prepare(hosts, direct, dest):
    dest.mkdir()
    wanted = {}
    with (dest / 'requests').open('x') as out:
        for writer, root in [('host', hosts / 'wasm'), ('direct', direct)]:
            for case in TRIALS:
                for file in FILES:
                    path = root / case / file
                    with ZipFile(path) as book:
                        body = book.read('word/document.xml').decode()
                    for name, md, old, new, goal, status in trials(case):
                        key = '-'.join([writer, case, file[:-5], name])
                        check(body.count(old) == 1 and body.count('After.') == 1, key)
                        change = body.replace(old, new).replace('After.', 'Later.')
                        data = rewrite(path.read_bytes(), change)
                        (dest / (key + '.docx')).write_bytes(data)
                        chapter = dict(id='body.md', title='', markdown=md, resources=[resource(case)])
                        print(json.dumps(dict(id=key, chapters=[chapter]), ensure_ascii=False), file=out)
                        wanted[key] = dict(archive=digest(data), after=goal.replace('After.', 'Later.'), status=status)
    (dest / 'wanted.json').write_text(json.dumps(wanted, indent=2) + '\n')
    print(len(wanted), 'revision inputs')


def inspect(folder, prefix, output, before, previous, require):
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
        failures, counts = {}, Counter()
        for key, info in wanted.items():
            row = data[key]
            status = info['status']
            edits = row.get('edits', [])
            ok = bool(edits) and row.get('changed') and row['markdown'] == info['after'] and row['fields'] == CATALOG
            issues = [e for e in edits if e['status'] != 'applied']
            if status == 'applied':
                ok &= not issues
            else:
                disposition = 'conflict' if status == 'changed-since-export' else 'rejected'
                ok &= bool(issues) and all(e.get('reason') == status and e['status'] == disposition for e in issues)
            if ok:
                counts[status] += 1
            else:
                failures[key] = [e.get('reason', e['status']) for e in edits]
        record[h] = dict(counts=dict(counts), failures=failures, hash=fingerprint(data))
        print(h, dict(counts), 'failures', len(failures))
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


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('inputs', type=Path)
    parser.add_argument('--prepare', type=Path, nargs=2, metavar=('HOSTS', 'DIRECT'))
    parser.add_argument('--prefix', type=Path)
    for arg in ('output', 'before', 'check'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    if args.prepare:
        prepare(*args.prepare, args.inputs)
    if args.prefix:
        inspect(args.inputs, args.prefix, args.output, args.before, args.check, args.require)
    if not args.prepare and not args.prefix:
        parser.error('specify --prepare or --prefix')
