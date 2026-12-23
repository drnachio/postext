"""Verify externally rendered Word titles against the actual source packages."""
from argparse import ArgumentParser
import json
from pathlib import Path
from runpy import run_path
from zipfile import ZipFile

import fitz

from exchange import HERE, LABELS, check, digest, word

package = run_path(str(HERE.parent / 'word-package.py'))['inspect']


def vector(x):
    return [round(n, 3) for n in x]


def page(p):
    rows = []
    for block in p.get_text('dict', flags=fitz.TEXTFLAGS_TEXT)['blocks']:
        for line in block['lines']:
            for s in line['spans']:
                rows.append([s['text'], s['font'], vector(s['origin'])])
    return dict(lines=rows, images=[vector(i['bbox']) for i in p.get_image_info()],
                strokes=[[vector(d['rect']), d['width']] for d in p.get_drawings()],
                links=len(p.get_links()))


def scan(source, pdf):
    check(not package(source)['problems'], 'invalid package', source)
    with ZipFile(source) as z:
        check(z.testzip() is None, source)
        fields = word(z)
        fonts = {n: digest(z.read(n)) for n in z.namelist() if n.endswith('.odttf')}
    check(len(fonts) == int(source.stem == 'embedded'), 'unexpected face count', source)
    with fitz.open(pdf) as doc:
        check(len(doc) == 2, 'pagination changed', source)
        pages = [page(p) for p in doc]
    lines = [r[0] for r in pages[0]['lines']]
    check('Study the diagram.' in lines and
          ''.join(r[0] for r in pages[1]['lines']).endswith('A signalLook back at First light.'),
          'body changed', pdf)
    placed = [d for d in fields['drawing'] if d.get('text') in LABELS]
    return dict(sha256=digest(source.read_bytes()), fonts=fonts, boxes=placed,
                fields=fields['fields'], labels=[s in lines for s in LABELS], pages=pages)


def measure(paths):
    result = {}
    for key, docs, proofs in paths:
        check(key not in result, 'duplicate writer', key)
        cases = {}
        for span in ('page', 'column'):
            for file in ('book', 'manuscript', 'facsimile', 'embedded'):
                pair = f'{span}/{file}'
                src = Path(docs) / (pair + '.docx')
                if key == 'joined' and file == 'embedded' and not src.exists():
                    continue
                cases[pair] = scan(src, Path(proofs) / (pair + '.pdf'))
        result[key] = cases
    return result


def compare(results, old, require_flow):
    for writer in ('reference', 'separated'):
        for pair, now in results[writer].items():
            then = old[writer][pair]
            field = pair.split('/')[-1]
            if field in ('book', 'manuscript'):
                if not require_flow:
                    check(now == then, writer, pair, 'unrelated flow change')
                else:
                    check(now['labels'] == [True, True, field == 'book'], writer, pair, 'flow labels')
                continue
            check(now['fields'] == then['fields'], writer, pair, 'review fields changed')
            check(now['labels'] == [True] * 3, writer, pair, 'clipped title')
            check(now['fonts'] == then['fonts'], writer, pair, 'changed font payload')
            check(now['pages'][1] == then['pages'][1], writer, pair, 'unrelated second page change')
            first = now['pages'][0]
            check([s[0] for s in first['lines']] == [*LABELS, 'Study the diagram.'], writer, pair, first)
            check(len(first['images']) == len(first['strokes']) == 1, pair, 'missing plate or rule')
            for k in ('images', 'strokes', 'links'):
                check(first[k] == then['pages'][0][k], writer, pair, k)
            check(first['lines'][-1] == then['pages'][0]['lines'][-1], writer, pair, 'body moved')
            for index, (_, font, (x, y)) in enumerate(first['lines'][:3]):
                check(abs(x - 20.1) <= .05 and abs(y - 32 - 18*index) <= .1,
                      writer, pair, 'shifted label', x, y)
                check(('EBGaramond' in font) == (field == 'embedded'), writer, pair, font)
            check(len(now['boxes']) == len(then['boxes']) == 3, pair, 'shape count')
            for a, b in zip(now['boxes'], then['boxes']):
                x, _, width, _ = a['emu']
                check(x == b['emu'][0] and width >= b['emu'][2] and x + width <= 116 * 12700,
                      writer, pair, a['emu'], b['emu'])


def main():
    parser = ArgumentParser()
    parser.add_argument('--writer', nargs=3, action='append', required=True, metavar=('KEY', 'DOCX', 'PDF'))
    parser.add_argument('--version', required=True, help='Full office suite version and build')
    parser.add_argument('--flow', action='store_true')
    for key in ('output', 'before', 'check'):
        parser.add_argument('--' + key, type=Path)
    args = parser.parse_args()
    readings = measure(args.writer)
    report = dict(office=args.version.strip(), pymupdf=fitz.VersionBind, writers=readings)
    if args.before:
        old = json.loads(args.before.read_text())
        check(old['office'] == report['office'] and old['pymupdf'] == report['pymupdf'], 'changed reader')
        compare(readings, old['writers'], args.flow)
    if args.check:
        check(report == json.loads(args.check.read_text()), 'rendered result changed')
    if args.output:
        with args.output.open('x') as out:
            json.dump(report, out, ensure_ascii=False, indent=2)
            out.write('\n')
    for key, items in readings.items():
        print(key, len(items), 'projections, missing or split title lines',
              {pair: [s for s, ok in zip(LABELS, v['labels']) if not ok]
               for pair, v in items.items() if not all(v['labels'])})


if __name__ == '__main__':
    main()
