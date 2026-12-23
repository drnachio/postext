"""Confirm chapter starts and a forced title inside the first chapter."""
from argparse import ArgumentParser
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
from word_sections import check, nodes, section


def first_pages(path):
    with ZipFile(path) as z:
        doc = ET.fromstring(z.read('word/document.xml'))
        rels = ET.fromstring(z.read('word/_rels/document.xml.rels'))
        targets = {v.get('Id'): v.get('Target') for v in rels}
        sections = [section(z, row, targets) for row in nodes(doc, 'sectPr')]
    for s in sections:
        check(s['titlePage'] == ('first' in s['header']), path, s)
    return [s['header'].get('first', ['', []])[0] for s in sections]


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    args = parser.parse_args()
    for mode in ('legacy', 'modern'):
        for variant in ('default', 'continuous'):
            key = mode + '-' + variant
            expected = ['Start' if mode == 'legacy' else '', 'Opening', 'Opening', 'Division', '']
            if variant == 'default':
                expected.insert(1, 'Opening')
            for backend in ('native', 'wasm'):
                found = first_pages(args.folder / backend / (key + '.docx'))
                check(found == expected, key, backend, expected, found)
            print(key, expected)
