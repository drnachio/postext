"""Follow footnote targets and compare visible words with the unbounded PDF text."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
from statistics import median
import re
from zipfile import ZipFile

import fitz
from callout_publication import FILES, check, inspect, validators
from publication import digest

CASES = json.loads(Path(__file__).with_name('note-publications.json').read_text())


def series(text):
    text = re.sub(r'\s+', '', text)
    return {k: list(map(int, re.findall(k + r'(\d{3})\.', text))) for k in ('Cape', 'Pier')}


def missing(text, source):
    found, result = series(text), {}
    for key, wanted in series(source).items():
        actual = found[key]
        check(actual == sorted(set(actual)) and set(actual) <= set(wanted), (key, actual))
        if actual != wanted:
            result[key] = sorted(set(wanted) - set(actual))
    return result


def links(path):
    with fitz.open(path) as book:
        points = []
        outside = 0
        for p in book:
            for link in p.get_links():
                page, to = link['page'], link['to']
                check(0 <= page < len(book), (path, link))
                points.append([page, round(to.x, 3), round(to.y, 3)])
                outside += to not in book[page].rect
        unlimited = ''.join(p.get_text(clip=fitz.INFINITE_RECT()) for p in book)
        starts = []
        for label in ('Cape001.', 'Pier001.'):
            starts.append(next(p.number for p in book if label in re.sub(
                r'\s+', '', p.get_text(clip=fitz.INFINITE_RECT()))))
        return points, outside, unlimited, starts


def duplicates(path):
    if path.suffix == '.epub':
        with ZipFile(path) as book:
            pages = [book.read(n).decode() for n in book.namelist() if n.endswith('.xhtml')]
    else:
        pages = [path.read_text()]
    ids = Counter(k for page in pages for k in re.findall(r'\bid="([^"]+)"', page)
                  if k in ('pt-fn-n', 'pt-fn-m', 'fn-n', 'fn-m'))
    return {key: n for key, n in ids.items() if n > 1}


def measure(folder, peer):
    summary, detail, hashes = Counter(), {}, {}
    for case, row in CASES.items():
        state = detail[case] = {}
        for file in FILES:
            path = folder / case / file
            hashes[case + '/' + file] = digest(path)
            check(path.read_bytes() == (peer / case / file).read_bytes(), path)
            observed = inspect(path)
            lost = missing(observed['nonSpace'], row['markdown'])
            summary[file + 'Complete'] += not lost
            if lost:
                state[file] = lost
            if file == 'ua1.pdf':
                points, outside, text, first = links(path)
                check(not missing(text, row['markdown']), path)
                tags = [v for _, v in observed['tags'] if v == '/Note']
                state.update(targets=points, noteTags=len(tags), pages=len(observed['pages']))
                summary['lostWords'] += sum(map(len, lost.values()))
                summary['outsideLinks'] += outside
                summary['links'] += len(points)
                summary['wrongPage'] += [p for p, _, _ in points] != first
                summary['noteTags'] += len(tags)
                summary['pages'] += len(observed['pages'])
            elif path.suffix in ('.html', '.epub'):
                d = duplicates(path)
                if d:
                    state[file + 'RepeatedDestinations'] = d
                    summary['repeated'] += len(d)
    return dict(summary=dict(summary), detail=detail, hashes=hashes)


def timings(folder):
    run = json.loads((folder / 'report.json').read_text())
    check(run['samples'] == 101 and run['warmups'] == 5, folder)
    rows = run['results']
    check(Counter((s['span'], s['file']) for s in rows) == Counter((c, f) for c in CASES for f in FILES), folder)
    for r in rows:
        path = folder / r['span'] / r['file']
        check(path.stat().st_size == r['bytes'], path)
    result = {}
    for file in FILES:
        items = [r for r in rows if r['file'] == file]
        result[file] = {key: median(r[key] for r in items)
                        for key in ('p50', 'p95', 'p99', 'bytes', 'allocations', 'allocatedBytes')
                        if key in items[0]}
    return result


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('direct')
    parser.add_argument('--validators', action='store_true')
    parser.add_argument('--validated', type=Path, help='independently validated copy with identical bytes')
    parser.add_argument('--verify', action='store_true')
    parser.add_argument('--same-pages', action='store_true', help='require the same pagination and PDF destinations')
    parser.add_argument('--check', type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    results = {}
    for name, a, b in [('legacy', 'wasm', 'native'), ('rust', args.direct, args.direct + 'w')]:
        root = args.folder / a
        entry = results[name] = measure(root, args.folder / b)
        summary = entry['summary']
        print(name, summary)
        if args.validators or args.validated:
            validated = args.validated / a if args.validated else root
            for file, value in entry['hashes'].items():
                check(digest(validated / file) == value, file)
            entry['validation'] = validators(validated, False, CASES, set())
        if args.verify:
            check(all(summary[file + 'Complete'] == len(CASES) for file in FILES), entry['detail'])
            check(summary['outsideLinks'] == summary['wrongPage'] == summary.get('repeated', 0) == 0, name)
            check(all(v['noteTags'] == len(v['targets']) == 2 for v in entry['detail'].values()), entry['detail'])
    if args.same_pages:
        for case in CASES:
            for field in ('pages', 'targets'):
                left, right = (results[name]['detail'][case][field] for name in ('legacy', 'rust'))
                check(left == right, (case, field, left, right))
    if args.check:
        expected = json.loads(args.check.read_text())
        for name, result in results.items():
            for field, value in result.items():
                check(value == expected[name][field], (name, field))
    if args.output:
        results['medians'] = {name: timings(args.folder / host) for name, host in [
            ('wasm', 'wasm'), ('native', 'native'), ('direct', args.direct), ('bare', args.direct + 'w')]}
        with args.output.open('x') as out:
            json.dump(results, out, sort_keys=True, indent=2)
            out.write('\n')


if __name__ == '__main__':
    main()
