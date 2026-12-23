"""Audit section boundaries and running matter in Word without applying a return."""
from argparse import ArgumentParser
import base64
from collections import Counter
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib

from exchange import HERE, attrs, check, digest, name, nodes, text, values
from figure_fields import fingerprint, timing
from figure_returns import FILES

CASES = json.loads((HERE / 'word-sections.json').read_text())


def one(e, key):
    found = nodes(e, key)
    check(len(found) <= 1, key, len(found))
    return attrs(found[0]) if found else {}


def section(z, row, targets):
    def furniture(tag):
        result = {}
        for ref in nodes(row, tag + 'Reference'):
            a = attrs(ref)
            target = targets[a['id']]
            xml = ET.fromstring(z.read(target[1:] if target.startswith('/') else 'word/' + target))
            words = text(xml, 't')
            codes = [' '.join((s.text or '').split()) for s in nodes(xml, 'instrText')]
            result[a['type']] = [words, codes]
        return result

    size = one(row, 'pgSz')
    margins = one(row, 'pgMar')
    return dict(start=one(row, 'type').get('val', 'initial'),
                width=int(one(row, 'cols').get('num', 1)),
                gutter=int(one(row, 'cols').get('space', 0)),
                area=[size.get('w'), size.get('h'), *[margins.get(k) for k in ('left','top','right','bottom')]],
                numbering=one(row, 'pgNumType'), notes=one(row, 'numRestart'),
                titlePage=bool(nodes(row, 'titlePg')), header=furniture('header'), footer=furniture('footer'))


def inspect(path):
    case = path.parent.name
    with ZipFile(path) as z:
        doc = ET.fromstring(z.read('word/document.xml'))
        body, = nodes(doc, 'body')
        source = json.loads(zlib.decompress(base64.b64decode(ET.fromstring(z.read('customXml/item1.xml')).text), -15))
        check(source['snapshot']['chapters'][0]['markdown'] == CASES[case]['markdown'], path, 'source changed')
        targets = {v.get('Id'): v.get('Target') for v in ET.fromstring(z.read('word/_rels/document.xml.rels'))}
        groups, words, breaks, explicit = [], [], [], []
        for child in body:
            words.append(text(child, 't'))
            breaks.extend((len(groups), value) for value in values(child, 'br', 'type') if value in ('column', 'page'))
            for p in nodes(child, 'p'):
                for e in nodes(p, 'pageBreakBefore'):
                    if attrs(e).get('val') not in ('false', '0'):
                        explicit.append([len(groups), text(p, 't')])
            sect = nodes(child, 'sectPr')
            if not sect:
                continue
            check(name(child) in ('p', 'sectPr') and len(sect) == 1, path, 'nested break')
            info = section(z, sect[0], targets)
            info['words'] = ' '.join(''.join(words).split())
            groups.append(info)
            words = []
        check(not words and groups and name(body[-1]) == 'sectPr', path, 'missing final section')
        check(not any(nodes(table, 'sectPr') for table in nodes(body, 'tbl')), path, 'section in cell')
        result = {key: [part[key] for part in groups] for key in groups[0]}
        result['breaks'] = [list(p) for p in breaks]
        result['explicit'] = explicit
        result['story'] = ' '.join(text(body, 't').split())
        result['figures'] = len(nodes(body, 'blip'))
        result['notesUsed'] = len(nodes(body, 'footnoteReference'))
        return result


def read(root):
    return {f'{case}/{f}': inspect(root/case/f) for case in CASES for f in FILES}


def compare(a, b):
    counts, matched, changes = Counter(), Counter(), {}
    for key, row in a.items():
        fields = [k for k in row if row[k] != b[key][k]]
        if fields:
            changes[key] = fields
        else:
            matched[key.split('/')[1]] += 1
        counts.update(fields)
    return dict(matches=dict(matched), different=dict(counts), files=changes)


def main():
    parser = ArgumentParser(description=__doc__)
    for key in ('hosts', 'direct', 'bare'):
        parser.add_argument(key, type=Path)
    for key in ('output', 'check', 'before'):
        parser.add_argument('--' + key, type=Path)
    parser.add_argument('--require', action='store_true')
    parser.add_argument('--resolved', nargs=2, type=Path, metavar=('HOST', 'BASELINE'))
    args = parser.parse_args()
    roots = dict(wasm=args.hosts/'wasm', native=args.hosts/'native', direct=args.direct, bare=args.bare)
    host, direct = read(roots['wasm']), read(roots['direct'])
    for a, b in [('wasm', 'native'), ('direct', 'bare')]:
        for key in host:
            check((roots[a]/key).read_bytes() == (roots[b]/key).read_bytes(), a, b, key)
    result = dict(inputs=fingerprint([CASES, digest((HERE/'publication.json').read_bytes())]),
                  reference=fingerprint(host), direct=fingerprint(direct), comparison=compare(host, direct),
                  fixed=fingerprint({k: row for k, row in direct.items() if k.endswith('facsimile.docx')}))
    print(result['comparison']['matches'], result['comparison']['different'])
    if args.resolved:
        folder, report = args.resolved
        previous = read(folder)
        old = json.loads(report.read_text())
        check(fingerprint(previous) == old['reference'], 'resolved-input controls changed')
        for key in ('inputs', 'direct', 'fixed'):
            check(result[key] == old[key], key, 'unrelated change')
        delta = compare(previous, host)
        check(list(delta['files']) == ['named/book.docx'], delta)
        check(previous['named/book.docx']['width'] == [2, 1, 2, 1], 'resolved style')
        check(host['named/book.docx']['width'] == [2, 1, 1, 2, 1], 'original style')
        result['fromResolved'] = delta
    if args.before:
        old = json.loads(args.before.read_text())
        for key in ('inputs', 'reference', 'fixed'):
            check(result[key] == old[key], key, 'unrelated change')
    if args.require:
        for key, fields in result['comparison']['files'].items():
            if not key.endswith('facsimile.docx'):
                for field in fields:
                    check(False, key, field, host[key][field], direct[key][field])
    if args.check:
        old = json.loads(args.check.read_text())
        for key in result:
            check(old[key] == result[key], key)
    if args.output:
        result['medians'] = {h: timing(d, CASES) for h, d in roots.items()}
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2), file=out)


if __name__ == '__main__':
    main()
