"""Replay a clean and an edited story across real Word sections."""
from argparse import ArgumentParser
import json
from pathlib import Path
from zipfile import ZipFile

from box_returns import RUN, patched, same_map
from exchange import check, digest
from figure_returns import FILES, resource
from word_sections import CASES


def edits(path, source):
    with ZipFile(path) as book:
        body = book.read('word/document.xml').decode()
    for before, after in [('Dawn', 'Sunrise'), ('Dusk', 'Nightfall'), ('After.', 'Last.'), ('Intro.', 'Lead.'),
                          ('Inside.', 'Within.'), ('Noon', 'Midday'), ('Outside.', 'Done.')]:
        if before not in source:
            continue
        check(source.count(before) == 1, path, before)
        count = sum(m[2].count(before) for m in RUN.finditer(body))
        if path.name == 'facsimile.docx' and path.parent.name == 'hidden' and before == 'Dawn':
            check(count == 0, path, 'hidden title printed')
            continue
        check(count >= 1, path, before, 'missing text')
        yield before, after


def main():
    parser = ArgumentParser(description=__doc__)
    for key in ('hosts', 'direct', 'dest'):
        parser.add_argument(key, type=Path)
    parser.add_argument('--saved', type=Path, help='review the editable files after an office save')
    args = parser.parse_args()
    args.dest.mkdir()
    wanted = {}
    with (args.dest / 'requests').open('x') as out:
        for host, root in [('host', args.hosts/'wasm'), ('direct', args.direct)]:
            for case, row in CASES.items():
                source = row['markdown']
                for file in FILES:
                    if args.saved and file == 'facsimile.docx':
                        continue
                    path = root/case/file
                    if args.saved:
                        saved = args.saved / f'{host}-{case}-{file}'
                        same_map(path, saved)
                        path = saved
                    changes = list(edits(path, source))
                    for action in (['clean', 'change'] if changes else ['clean']):
                        key = '-'.join([host, case, path.stem, action])
                        archive = path.read_bytes()
                        expected = source
                        if action == 'change':
                            archive = patched(archive, changes, mapped=case == 'furniture' and file == 'facsimile.docx')
                            for old, new in changes:
                                expected = expected.replace(old, new)
                        (args.dest/(key + '.docx')).write_bytes(archive)
                        picture = resource('catalog')
                        picture['placement'] = dict(position='here')
                        chapter = dict(id='body.md', title='', markdown=source, resources=[picture])
                        print(json.dumps(dict(id=key, chapters=[chapter]), ensure_ascii=False), file=out)
                        wanted[key] = dict(archive=digest(archive), after=expected,
                                           status='clean' if action == 'clean' else 'applied')
    (args.dest / 'wanted.json').write_text(json.dumps(wanted, indent=2, ensure_ascii=False) + '\n')
    print(len(wanted), 'revision inputs')


if __name__ == '__main__':
    main()
