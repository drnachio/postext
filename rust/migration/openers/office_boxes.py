"""Check editable stories in an independent Word consumer on an isolated copy."""
from argparse import ArgumentParser
import json
from pathlib import Path
from runpy import run_path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from exchange import check, digest, nodes, values
from word_boxes import CASES, FILES, HERE, visible

package = run_path(str(HERE.parent / 'word-package.py'))['inspect']


def story(source, parts):
    check(not package(source)['problems'], 'invalid package', source)
    with ZipFile(source) as book:
        check(book.testzip() is None, source)
        doc = ET.fromstring(book.read('word/document.xml'))
        ids = [v for props in nodes(doc, 'sdtPr') for v in values(props, 'id')]
        check(len(ids) == len(set(ids)) and None not in ids, source, 'duplicate control')
        for cell in nodes(doc, 'tc'):
            check(not nodes(cell, 'sectPr'), source, 'section in cell')
        for n in book.namelist():
            if n.startswith('word/') and n.endswith('.xml'):
                print(json.dumps([source.name, n, book.read(n).decode()]), file=parts)


def expected(case, file):
    # Numbering comes from the Word consumer, outside the runs.
    if case in ('around', 'order', 'list'):
        text = visible(case, 'facsimile.docx')
        if file == 'manuscript.docx':
            text = text.replace('–', '•', 2)
    else:
        text = visible(case, file)
    return ''.join(text.split())


def verify(pdf, case, file):
    import fitz
    pages = []
    with fitz.open(pdf) as doc:
        for index, page in enumerate(doc):
            words = ''.join(page.get_text().split())
            if file == 'manuscript.docx':
                footer = str(index + 1)
                check(words.startswith(footer), pdf, 'missing footer', index)
                words = words[len(footer):]
            pages.append(words)
    check(''.join(pages) == expected(case, file), pdf, 'different visible text')
    return [dict(units=len(text.encode('utf-16-le')) // 2, sha256=digest(text.encode())) for text in pages]


def section_pages(pdf):
    """Keep short page transcripts including fields, repeated heads and blank sheets."""
    import fitz
    with fitz.open(pdf) as doc:
        return [''.join(p.get_text().split()) for p in doc]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--prepare', type=Path, nargs=2, metavar=('HOST', 'DIRECT'))
    parser.add_argument('--version')
    parser.add_argument('--sections', action='store_true')
    for key in ('output', 'check'):
        parser.add_argument('--' + key, type=Path)
    args = parser.parse_args()
    cases = CASES
    if args.sections:
        from word_sections import CASES as cases
    pairs = [(case, file) for case in cases for file in FILES if file != 'facsimile.docx']
    writers = ('host', 'direct')
    if args.prepare:
        for sub in ('in', 'pdf', 'docx'):
            (args.folder / sub).mkdir(parents=True)
        with (args.folder / 'parts').open('x') as out:
            for writer, root in zip(writers, args.prepare, strict=True):
                for case, file in pairs:
                    path = args.folder / 'in' / f'{writer}-{case}-{file}'
                    path.write_bytes((root / case / file).read_bytes())
                    story(path, out)
        print(len(pairs) * 2, 'packages ready for external conversion')
        return
    import fitz
    report = dict(office=args.version, pymupdf=fitz.VersionBind, pairs=len(pairs), inputs={}, pages={})
    different = {}
    for case, file in pairs:
        key = case + '-' + Path(file).stem
        pages = {}
        for writer in writers:
            slug = f'{writer}-{key}'
            source = args.folder / 'in' / (slug + '.docx')
            report['inputs'][slug] = digest(source.read_bytes())
            pdf = args.folder / 'pdf' / (slug + '.pdf')
            pages[writer] = section_pages(pdf) if args.sections else verify(pdf, case, file)
        report['pages'][key] = pages
        if pages['host'] != pages['direct']:
            different[key] = pages if args.sections else {w: [p['units'] for p in ps] for w, ps in pages.items()}
    if args.check:
        check(json.loads(args.check.read_text()) == report, 'external rendering changed')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(report, indent=2), file=out)
    if args.sections:
        print(len(pairs) - len(different), 'equal page transcripts, differences', different)
    else:
        print(len(pairs), 'matching pairs of texts, different page divisions', different)


if __name__ == '__main__':
    main()
