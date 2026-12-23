"""Inspect Word package members without calling either Postext reader."""
from argparse import ArgumentParser
import base64
from collections import Counter
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib

from exchange import ART, attrs, check, digest, name, nodes, text, values
from figure_fields import fingerprint, timing, units
from figure_returns import FILES

HERE = Path(__file__).parent
CASES = json.loads((HERE / 'word-boxes.json').read_text())
# The visible contents of every single-cell control, in opening order.
# Empty controls must still exist. A listing is deliberately literal.
CELLS = {
    'box': ['Inside.'],
    'title': ['At the bendInside bold prose.'],
    'quotes': ['It is 🦉 timeInside.'],
    'duplicate': ['asideInside.'],
    'headings': ['ShoreInside.'],
    'list': ['Inside.Second.Younger.'],
    'order': ['Inside.Second.'],
    'link': ['A harbourInside port.'],
    'nested': ['OutsideAbove.InletInside.', 'InletInside.'],
    'pair': ['InformationInside.', 'Later tideAnother.'],
    'style': ['InformationInside.'],
    'group': ['See Fig. 1.Last.'],
    'figure': ['Inside.Figure 1. The river bends.By the island.'],
    'empty': [''],
    'literal': [],
    'label': ['Plan AThe coastInside.'],
    'long': ['InformationInside. ' + ('At the far end of the bay. ' * 63).strip()],
    'name': ['CaveInside.'],
    'span': ['ShoreInside.'],
    'rtl': ['NightInside.'],
    'around': ['Inside.Harbour.'],
    'unknown': ['WildInside.'],
}


def declarations(case):
    if case == 'literal':
        return []
    md = CASES[case]['markdown']
    return [dict((m[1], m[3]) for m in re.finditer(r"""(\w+)=(["'])(.*?)\2""", fence[0]))
            for fence in re.finditer(r'^:::callout.*$', md, re.M)]


def visible(case, file):
    cells = CELLS[case]
    inner = ''.join(cells[:1] if case == 'nested' else cells)
    fixed = file == 'facsimile.docx'
    if case == 'headings':
        mark = '' if file == 'manuscript.docx' else 'Navigation'
        return f'Dawn{mark}Marée.{inner}Dusk{mark}After.'
    if case == 'around':
        return ('1.Marée.2.First.1.Inside.2.Harbour.1.After.2.Next.' if fixed
                else 'Marée.First.Inside.Harbour.After.Next.')
    if case == 'literal':
        inner = ':::callout{title="Literal"}Inside.:::'
    if case == 'group':
        inner += 'Figure 1. The river bends.By the island.Between.'
    if fixed:
        inner = {'label': 'The coastPlan AInside.', 'list': '–Inside.–Second.–Younger.',
                 'order': '1.Inside.2.Second.'}.get(case, inner)
    return 'Marée.' + inner + 'After.'


def expected_fields(case, fixed):
    if case == 'literal':
        return []
    result = []
    md = CASES[case]['markdown']
    for fence in re.finditer(r'^:::callout.*$', md, re.M):
        if not fixed and 'type="info"' in fence[0] and 'title=' not in fence[0]:
            result.append(['style:callout:title', 'Information', {'kind': 'generated'}, [0, 0], [-1, 11]])
        for m in re.finditer(r"""(label|title)=(["'])(.*?)\2""", fence[0]):
            if fixed and m[1] == 'label':
                continue
            start = units(md[:fence.start() + m.start(3)])
            n = units(m[3])
            role = 'callout' if fixed else 'attr:callout:' + m[1]
            result.append([role, m[3], {'kind': 'markdown', 'chapter': 0}, [start, start + n], [start, n]])
    return result


def direct_child(root, tag):
    return next(e for e in root if name(e) == tag)


def controls(doc):
    for group in nodes(doc, 'sdt'):
        props = direct_child(group, 'sdtPr')
        tag = values(props, 'tag')
        if not tag or not tag[0].startswith('ptx:box:'):
            continue
        alias = values(props, 'alias')
        table = direct_child(direct_child(group, 'sdtContent'), 'tbl')
        row = direct_child(table, 'tr')
        cell = direct_child(row, 'tc')
        style = direct_child(table, 'tblPr')
        margins = nodes(style, 'tblCellMar')
        borders = {name(b): [attrs(b).get(k) for k in ('val', 'sz', 'color')]
                   for b in direct_child(style, 'tblBorders') if attrs(b)['val'] != 'nil'}
        keep = any(nodes(n, 'cantSplit') for n in row if name(n) == 'trPr')
        check(len([e for e in table if name(e) == 'tr']) == 1, 'extra rows')
        check(len([e for e in row if name(e) == 'tc']) == 1, 'extra cells')
        check(values(style, 'tblW', 'w') == ['5000'] and values(style, 'tblW', 'type') == ['pct'], 'width')
        check(values(style, 'tblLayout', 'type') == ['autofit'], 'layout')
        check(name(cell[-1]) != 'tbl' and nodes(cell, 'p'), tag, 'missing paragraph')
        yield dict(tag=tag[0], alias=json.loads(alias[0]) if alias else {}, words=' '.join(text(cell, 't').split()),
                   styles=values(cell, 'pStyle'), keep=keep, borders=borders, fill=values(style, 'shd', 'fill'),
                   grid=values(direct_child(table, 'tblGrid'), 'gridCol', 'w'),
                   margins={name(e): int(attrs(e)['w']) for e in margins[0]} if margins else {})


def inspect(path):
    case, file = path.parent.name, path.name
    with ZipFile(path) as book:
        doc = ET.fromstring(book.read('word/document.xml'))
        rels = ET.fromstring(book.read('word/_rels/document.xml.rels'))
        rel = {r.get('Id'): r.get('Target') for r in rels}
        styles = ET.fromstring(book.read('word/styles.xml'))
        source = json.loads(zlib.decompress(base64.b64decode(ET.fromstring(book.read('customXml/item1.xml')).text), -15))
        check(source['snapshot']['chapters'][0]['markdown'] == CASES[case]['markdown'], path)
        marks = values(doc, 'bookmarkStart', 'name')
        fields = []
        for f in source['fragments']:
            check(marks.count('_ptx_' + f['id']) == 1, path, f['id'])
            if f.get('role', '').startswith(('attr:callout:', 'style:callout:')) or f.get('role') == 'callout':
                fields.append([f['role'], f['text'], f['target'], f['range'], f['m']])
        for rid in values(doc, 'blip', 'embed'):
            ref = rel[rid]
            if ref:
                check(book.read(ref[1:] if ref.startswith('/') else 'word/' + ref) == ART.read_bytes(), path, ref)
        boxes = list(controls(doc))
        style_ids = set(values(styles, 'style', 'styleId'))
        for b in boxes:
            check(set(b['styles']) <= style_ids, path, set(b['styles']) - style_ids)
        nums = values(doc, 'numId')
        ids = list(dict.fromkeys(nums))
        links = [rel[k] for k in values(doc, 'hyperlink', 'id') if k is not None]
        return dict(words=' '.join(text(doc, 't').split()), fields=fields, boxes=boxes,
                    levels=values(doc, 'ilvl'), lists=[ids.index(k) for k in nums],
                    anchors=values(doc, 'hyperlink', 'anchor'), links=links,
                    images=[a for a in values(doc, 'docPr', 'descr') if a],
                    sections=values(doc, 'cols', 'num'))


def success(value, case, file):
    fixed = file == 'facsimile.docx'
    book = file == 'book.docx'
    words, expected = value['words'], visible(case, file)
    # A page line ending in a space can omit it from the text box.
    if fixed and case == 'long':
        words, expected = words.replace(' ', ''), expected.replace(' ', '')
    tests = dict(words=words == expected, fields=value['fields'] == expected_fields(case, fixed))
    if fixed:
        return tests
    decls = declarations(case)
    boxes = value['boxes']
    tests['controls'] = ([v['alias'] for v in boxes] == decls and
                         [v['tag'] for v in boxes] == ['ptx:box:' + b.get('type', '') for b in decls] and
                         [v['words'] for v in boxes] == CELLS[case])
    widths = ['7600' if case == 'span' else '3587' for _ in boxes] if book else ['9071' for _ in boxes]
    if case == 'nested' and len(boxes) > 1:
        widths[1] = '3247' if book else '8911'
    tests['geometry'] = (len(boxes) == len(decls) and [v['grid'] for v in boxes] == [[n] for n in widths] and
                         all(v['keep'] == (book and case != 'long') for v in boxes))
    levels = {'list': '001', 'order': '00', 'around': '000000'}.get(case, '')
    groups = [0, 0, 1, 1, 2, 2] if case == 'around' else [0] * len(levels)
    tests['lists'] = value['levels'] == list(levels) and value['lists'] == groups
    tests['resources'] = (value['links'] == (['https://example.org/bay'] if case == 'link' else []) and
                          value['images'] == (['Golden light'] if case in ('group', 'figure') else
                                              ['Brass lantern'] * 2 if book and case == 'headings' else []))
    return tests


def read(folder):
    files, rows, counts, errors = {}, {}, Counter(), {}
    for case in CASES:
        for file in FILES:
            path = folder / case / file
            key = case + '/' + file
            files[key] = digest(path.read_bytes())
            row = rows[key] = inspect(path)
            ok = success(row, case, file)
            errors[key] = [k for k, v in ok.items() if not v]
            counts['fixed' if file == FILES[2] else 'flow'] += int(all(ok.values()))
            counts.update({k: int(v) for k, v in ok.items()})
    return rows, dict(files=fingerprint(files), projection=fingerprint(rows),
                      matched=dict(counts), failures={k: v for k, v in errors.items() if v})


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('hosts', type=Path)
    parser.add_argument('direct', type=Path)
    parser.add_argument('bare', type=Path)
    for arg in ('check', 'output', 'before'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--require', action='store_true', help='require all logical documents')
    parser.add_argument('--require-sections', action='store_true', help='also enforce the heading bands in #2649')
    parser.add_argument('--require-fixed', action='store_true', help='require all positioned documents')
    args = parser.parse_args()
    roots = dict(wasm=args.hosts / 'wasm', native=args.hosts / 'native', direct=args.direct, bare=args.bare)
    record = dict(cases=fingerprint(CASES))
    for h, folder in roots.items():
        data, info = read(folder)
        if h == 'wasm':
            host = data
        elif h == 'direct':
            direct = data
        else:
            check(record['wasm' if h == 'native' else 'direct'] == info, h, 'pair mismatch')
            continue
        print(h, info['matched'])
        record[h] = info
        for key, missed in info['failures'].items():
            if (args.require_fixed if key.endswith('/facsimile.docx') else args.require):
                raise ValueError((key, missed, data[key]))
    diff = {k: [f for f, v in row.items() if v != direct[k][f]] for k, row in host.items()}
    record['differences'] = {k: v for k, v in diff.items() if v}
    if args.require:
        for key, changed in record['differences'].items():
            if key.endswith('/facsimile.docx'):
                continue
            # The native figure citation also carries a local destination.
            # Keep the earlier #2644 replay available before #2649.
            allowed = {'anchors'} if key.startswith('group/') else (
                {'sections'} if key == 'headings/book.docx' and not args.require_sections else set())
            check(set(changed) <= allowed, key, changed)
    print('differences', dict(Counter(f for fields in diff.values() for f in fields)))
    if args.before:
        old = json.loads(args.before.read_text())
        check(record['cases'] == old['cases'], 'case list')
    if args.check:
        old = json.loads(args.check.read_text())
        for field in record:
            check(record[field] == old[field], field)
    if args.output:
        record['medians'] = {h: timing(folder, CASES) for h, folder in roots.items()}
        with args.output.open('x') as out:
            print(json.dumps(record, indent=2, ensure_ascii=False), file=out)


if __name__ == '__main__':
    main()
