"""Inspect PDF character origins and re-saved copies from an independent office reader."""
from argparse import ArgumentParser
import json
from pathlib import Path
import fitz

from box_returns import same_map
from exchange import check, digest
from figure_fields import fingerprint
from figure_returns import resource
from proof_returns import CASES


def printed(path):
    letters = []
    with fitz.open(path) as doc:
        for i, p in enumerate(doc):
            for block in p.get_text('rawdict')['blocks']:
                for line in block.get('lines', []):
                    for span in line['spans']:
                        for c in span['chars']:
                            if not c['c'].isspace():
                                x, y = c['origin']
                                letters.append([c['c'], i, round(x, 4), round(y, 4), span['font'], span['flags']])
        check(letters, path)
        text = ''.join(v[0] for v in letters)
        coast = text.find('coast')
        return dict(pages=len(doc), words=digest(text.encode()), faces=fingerprint([v[4:] for v in letters]),
                    origins=fingerprint([v[1:4] for v in letters]), x=[v[1:4] for v in letters if v[0] == 'x'],
                    coast=letters[coast][4:] if coast >= 0 else None)


def reviews(folder, trials, cases=CASES):
    folder.mkdir()
    wanted = {}
    with (folder / 'requests').open('x') as out:
        for key, case, path in trials:
            art = resource('catalog')
            art['placement'] = dict(position='here')
            md = cases[case]['markdown']
            chapter = dict(id='body.md', title='', markdown=md, resources=[art])
            archive = path.read_bytes()
            (folder / (key + '.docx')).write_bytes(archive)
            print(json.dumps(dict(id=key, chapters=[chapter]), ensure_ascii=False), file=out)
            wanted[key] = dict(archive=digest(archive), after=md, status='clean')
    (folder / 'wanted.json').write_text(json.dumps(wanted, indent=2, ensure_ascii=False) + '\n')


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('names', nargs='+')
    parser.add_argument('--office', required=True)
    for k in ('check', 'output', 'reviews'):
        parser.add_argument('--' + k, type=Path)
    args = parser.parse_args()
    root = args.folder
    results = dict(office=args.office, pymupdf=fitz.VersionBind, writers={}, differences={})
    trials = []
    for writer in args.names:
        rows, hashes = {}, {}
        for case in CASES:
            k = f'{writer}-{case}-facsimile'
            original = root / 'in' / (k + '.docx')
            saved = root / 'docx' / (k + '.docx')
            same_map(original, saved)
            hashes[case] = digest(original.read_bytes())
            rows[case] = printed(root / 'pdf' / (k + '.pdf'))
            trials.append((k, case, saved))
        results['writers'][writer] = dict(inputs=fingerprint(hashes), printed=fingerprint(rows),
                                          origins={k: v['x'] for k, v in rows.items() if v['x']},
                                          coast={k: v['coast'] for k, v in rows.items() if v['coast']})
        if writer == args.names[0]:
            reference = rows
            continue
        diff = {k: [c for c in CASES if rows[c][k] != reference[c][k]] for k in next(iter(rows.values()))}
        results['differences'][writer] = diff
        print(writer, {k: len(v) for k, v in diff.items()}, diff['words'])
    if args.check:
        check(results == json.loads(args.check.read_text()), 'render changed')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(results, indent=2, ensure_ascii=False), file=out)
    if args.reviews:
        reviews(args.reviews, trials)


if __name__ == '__main__':
    main()
