"""Replay old or new proof packages, with and without actual Word edits."""
from argparse import ArgumentParser
from io import BytesIO
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from box_returns import RUN, patched
from exchange import check, digest
from figure_returns import FILES, resource, rewrite

CASES = json.loads(Path(__file__).with_name('word-proofs.json').read_text())


def change_run(archive, token, update):
    """Preserve the other parts, in particular the original map and source."""
    with ZipFile(BytesIO(archive)) as z:
        xml = z.read('word/document.xml').decode()
        embedded = z.read('customXml/item1.xml')
    match = next(m for m in reversed(list(RUN.finditer(xml))) if token in m[2])
    start = xml.rfind('<w:r>', 0, match.start())
    check(start >= 0 and '</w:r>' not in xml[start:match.start()], token)
    before = xml[start:match.end()]
    after = update(before)
    check(after != before, token)
    body = xml[:start] + after + xml[match.end():]
    ET.fromstring(body)
    result = rewrite(archive, body)
    with ZipFile(BytesIO(result)) as z:
        check(z.read('customXml/item1.xml') == embedded and z.read('word/document.xml').decode() == body, token)
    return result


def trials(book, case, source, fixed, legacy):
    yield 'clean', book, source, 'clean'
    for label, old, new in [('after', 'After', 'Later'), ('body', 'Inside', 'Within'),
                            ('em', 'coast', 'shore'), ('astral', '🦉', '🍋')]:
        if old not in source:
            continue
        change = (old, new)
        if fixed and case == 'wrapped' and old == 'Inside':
            change = ('In-', 'Out-')
            new = 'Outside'
        result = patched(book, [change])
        if fixed and case == 'table' and old == 'Inside':
            # 1.x exports a generated resource. Its cell has no source
            # address in the project catalog supplied with this review.
            yield label, result, source, 'absent'
        elif fixed and case == 'title' and old == 'coast':
            yield label, result, source, 'generated'
        else:
            yield label, result, source.replace(old, new), 'body'
    if not fixed:
        return
    if case in ('prose', 'narrow', 'literal', 'touch', 'repeated', 'wrapped', 'astral', 'joined', 'link',
                'italicBox', 'colorBox', 'overlineBox', 'boldBox', 'bold', 'italic'):
        def replace(run):
            left, sep, right = run.rpartition('x</w:t>')
            check(sep and not right, run)
            return left + 'k</w:t>'
        yield 'mark', change_run(book, 'x', replace), source, 'generated'
    if case in ('literal', 'touch', 'repeated'):
        yield 'real', patched(book, [('Inside x', 'Inside k') if case == 'literal' else
                                     ('Insidex', 'Insidek') if case == 'touch' else
                                     ('x x x', 'k x x')]), source.replace('x', 'k', 1), 'body'
    if case == 'prose':
        for flag, mark in [('i', '*'), ('b', '**')]:
            def add(run):
                for part in ('b', 'i'):
                    check(f'<w:{part}/>' not in run, run)
                return run.replace('</w:rPr>', f'<w:{flag}/></w:rPr>')
            yield 'add' + flag, change_run(book, 'After.', add), source.replace('After.', mark + 'After.' + mark), 'body'
    if case == 'bold':
        def plain(run):
            return run.replace('<w:b/>', '').replace('<w:bCs/>', '')
        yield 'plain', change_run(book, 'Inside.', plain), source.replace('**', ''), 'body'
    if case == 'italicBody':
        def without(run):
            return run.replace('<w:i/>', '').replace('<w:iCs/>', '')
        def clear(run):
            return without(run).replace('</w:rPr>', '<w:i w:val="0"/></w:rPr>')
        # Remove italic from the complete combined word, preserving bold.
        plain = source.replace('***Both***', '**Both**')
        yield 'clear', change_run(book, 'Both', clear), plain, 'body'
        # Old packages lack a record of the emitted slant. Deleting the
        # element can be indistinguishable from an untouched upright run.
        yield 'absent', change_run(book, 'Both', without), source if legacy else plain, 'clean' if legacy else 'body'


def main():
    parser = ArgumentParser(description=__doc__)
    for key in ('hosts', 'direct', 'dest'):
        parser.add_argument(key, type=Path)
    parser.add_argument('--legacy', action='store_true')
    args = parser.parse_args()
    args.dest.mkdir()
    wanted = {}
    with (args.dest / 'requests').open('x') as out:
        for writer, root in [('host', args.hosts / 'wasm'), ('direct', args.direct)]:
            for case, row in CASES.items():
                source = row['markdown']
                for file in FILES:
                    book = (root / case / file).read_bytes()
                    for key, archive, after, status in trials(book, case, source, file == FILES[2], args.legacy):
                        name = '-'.join([writer, case, file[:-5], key])
                        (args.dest / (name + '.docx')).write_bytes(archive)
                        picture = resource('catalog')
                        picture['placement'] = dict(position='here')
                        chapter = dict(id='body.md', title='', markdown=source, resources=[picture])
                        print(json.dumps(dict(id=name, chapters=[chapter]), ensure_ascii=False), file=out)
                        wanted[name] = dict(archive=digest(archive), after=after, status=status)
    (args.dest / 'wanted.json').write_text(json.dumps(wanted, indent=2, ensure_ascii=False) + '\n')
    print(len(wanted), 'revision inputs')


if __name__ == '__main__':
    main()
