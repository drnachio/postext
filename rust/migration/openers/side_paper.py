"""Check each side-column PDF with and without MediaBox clipping."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET

import fitz


def check(value, evidence):
    if not value:
        raise ValueError(evidence)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def letters(text):
    return re.sub(r'\s+', '', text)


def inspect(root, row):
    name = row['name']
    a, b = [(root / target / (name + '.pdf')).read_bytes() for target in ('wasm', 'native')]
    check(a == b and digest(a) == row['sha256'], (name, 'writers'))
    expected = letters(row['text'])
    with fitz.open(filetype='pdf', stream=a) as book:
        check(len(book) == row['pages'], name)
        visible = letters(''.join(p.get_text() for p in book))
        full = letters(''.join(p.get_text(clip=fitz.INFINITE_RECT(),
            flags=fitz.TEXTFLAGS_TEXT & ~fitz.TEXT_MEDIABOX_CLIP) for p in book))
        check(full == expected, (name, 'text stream'))
        outside = sum(w[0] > page.rect.x1 for page in book
                      for w in page.get_text('words', clip=fitz.INFINITE_RECT(),
                          flags=fitz.TEXTFLAGS_WORDS & ~fitz.TEXT_MEDIABOX_CLIP))
        right = max(run['bbox'][2] for page in book for run in page.get_texttrace())
        return dict(pdf=digest(a), source=digest(row['text'].encode()), pages=len(book),
                    lines=row['lines'], outsideColumn=len(row['excess']),
                    outsidePage=outside, rightEdge=round(right, 3),
                    visible=len(visible), total=len(full), complete=visible == full)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--before', type=Path)
    parser.add_argument('--verify', action='store_true')
    file = parser.add_mutually_exclusive_group()
    file.add_argument('--check', type=Path)
    file.add_argument('--output', type=Path)
    args = parser.parse_args()
    root = args.folder
    a, b = [json.loads((root / host / 'paper.json').read_bytes()) for host in ('wasm', 'native')]
    check(a == b and len(a) == 8, 'host inputs')
    cases = {row['name']: inspect(root, row) for row in a}
    check(len(cases) == 8, 'distinct inputs')
    profiles = {}
    for flavour in ('ua1', '2u'):
        reports = ET.parse(root / 'wasm-validation' / (flavour + '.xml')).findall('.//validationReport')
        check(len(reports) == 8 and all(r.get('isCompliant') == 'true' for r in reports), flavour)
        profiles[reports[0].get('profileName')] = len(reports)
    if args.before:
        prior = json.loads(args.before.read_bytes())['cases']
        check(cases.keys() == prior.keys(), 'case names')
        for key, row in cases.items():
            check(row['source'] == prior[key]['source'], (key, 'source'))
            if prior[key]['complete']:
                check(row == prior[key], (key, 'unchanged paper'))
    if args.verify:
        for name, row in cases.items():
            check(row['complete'] and not row['outsideColumn'] and not row['outsidePage']
                  and row['rightEdge'] <= 540, (name, row))
    result = dict(profiles=profiles, cases=cases)
    print(sum(r['complete'] for r in cases.values()), 'complete', profiles)
    print(cases['small-1'])
    if args.check:
        check(result == json.loads(args.check.read_bytes()), 'side paper receipt')
    if args.output:
        with args.output.open('x') as out:
            json.dump(result, out, indent=2)
            out.write('\n')


if __name__ == '__main__':
    main()
