"""Check the slowest positioned review separately from concurrent book replays."""
from argparse import ArgumentParser
import json
from pathlib import Path
from statistics import median

from exchange import check, digest

STEM = 'formatted-000001'
ORDER = 'ABBA' * 3
EDIT = 31


def inputs(books, folder, prepare):
    case = json.loads((books / (STEM + '.json')).read_bytes())
    check(case['name'].endswith('/alf-layla/chapters/ar') and len(case['chapters']) == 68, 'wrong book')
    case['changes'] = [case['changes'][EDIT - 1]]
    manifest = folder / (STEM + '.json')
    if prepare:
        folder.mkdir()
        manifest.write_text(json.dumps(case, ensure_ascii=False))
    check(json.loads(manifest.read_bytes()) == case, 'changed source or expectation')
    records = []
    for src, dst in [('', ''), (f'-{EDIT}', '-1')]:
        old = books / (STEM + src + '.docx')
        new = folder / (STEM + dst + '.docx')
        if prepare:
            with new.open('xb') as f:
                f.write(old.read_bytes())
        check(old.read_bytes() == new.read_bytes(), 'wrong archive', old)
        records.append(dict(name=old.name, bytes=new.stat().st_size, sha256=digest(new.read_bytes())))
    return case, records


def timings(folder, case, books, reverse):
    order = ORDER.translate(str.maketrans('AB', 'BA')) if reverse else ORDER
    groups = {tag: [[], []] for tag in 'AB'}
    for i, tag in enumerate(order):
        path = folder / f'{tag}{i}.jsonl'
        rows = [json.loads(l) for l in path.read_text().splitlines()]
        for n, (row, book) in enumerate(zip(rows, books, strict=True)):
            check(row['bytes'] == book['bytes'] and row['book'] == case['name'], path, row['id'])
            check(row['chapters'] == 68 and row['review'] == n, path, n)
            check(row['id'] == STEM + ('-1' if n else ''), path, n)
            check(not set(row).intersection(('diffs', 'edits', 'findings', 'error')), path, row['id'])
            groups[tag][n].append([row['readUs'], row['applyUs']])
    for key, group in groups.items():
        for n, uses in enumerate(group):
            totals = [sum(t) for t in uses]
            group[n] = dict(readApplyUs=uses, medianUs=median(totals), maxUs=max(totals))
            print(key, n, median(totals), max(totals))
    return dict(order=order, inputs=books, versions=groups)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('books', type=Path)
    parser.add_argument('selection', type=Path)
    choice = parser.add_mutually_exclusive_group(required=True)
    choice.add_argument('--prepare', action='store_true')
    choice.add_argument('--measure', type=Path)
    parser.add_argument('--reverse', action='store_true', help='use the second, BAAB sequence')
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    case, books = inputs(args.books, args.selection, args.prepare)
    if args.measure:
        report = timings(args.measure, case, books, args.reverse)
        if args.output:
            with args.output.open('x') as out:
                print(json.dumps(report, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main()
