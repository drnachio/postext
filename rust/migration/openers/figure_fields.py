"""Inspect the actual Word text, image data and source targets."""
from argparse import ArgumentParser
import base64
from collections import Counter
import json
from pathlib import Path
from statistics import median
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib

from exchange import ART, check, digest, nodes, text, values
from figure_returns import CASES, CATALOG, FILES


def story(path, case):
    with ZipFile(path) as book:
        doc = ET.fromstring(book.read('word/document.xml'))
        rels = ET.fromstring(book.read('word/_rels/document.xml.rels'))
        rel = {r.get('Id'): r.get('Target') for r in rels}
        data = ET.fromstring(book.read('customXml/item1.xml'))
        source = json.loads(zlib.decompress(base64.b64decode(data.text), -15))
        check(source['snapshot']['chapters'][0]['markdown'] == CASES[case]['markdown'], path)
        images = []
        for d in nodes(doc, 'drawing'):
            for rid in values(d, 'blip', 'embed'):
                ref = rel[rid]
                image = book.read(ref[1:] if ref.startswith('/') else 'word/' + ref)
                check(image == ART.read_bytes(), 'altered media', path)
                images.append([digest(image), values(d, 'docPr', 'descr')])
        check(images, path)
        words = ' '.join(text(doc, 't').split())
        marks = values(doc, 'bookmarkStart', 'name')
        fields = []
        for f in source['fragments']:
            check(marks.count('_ptx_' + f['id']) == 1, path, f['id'])
            if f['role'] in ('caption', 'note'):
                fields.append([f['role'], f['text'], f['target'], f['range'], f['m']])
        bold = [text(r, 't') for r in nodes(doc, 'r') if text(r, 't') == 'river'
                and any(v not in ('0', 'false') for v in values(r, 'b'))]
        return dict(words=words, images=images, fields=fields, bold=bold)


HERE = Path(__file__).parent
ART_HASH = digest(ART.read_bytes())
RIVER = ('The **river** bends.', 'By the island.', 'Golden light')
FENCES = {
    'attributes': [('Hillside.', 'At noon.', 'Great hall')],
    'empty': [('', '', 'Blue sky')],
    'same': [(*CATALOG[:2], RIVER[2])],
    'second': [RIVER, ('Second shore.', 'A later note.', 'Other alt')],
    'identical': [RIVER, RIVER],
}
# Owners in reading order. None denotes a catalog field. A facsimile
# has the effective image on the page even at a repeated placement.
OWNERS = {
    'catalog': [None], 'implicit': [None], 'list': [None],
    'early': [None, 0], 'same': [None, 0], 'repeat': [0, None],
    'second': [0, 1], 'identical': [0, 1],
}


def units(value):
    return len(value.encode('utf-16-le')) // 2


def field(case, role, owner, raw, fixed):
    if owner is None:
        target = dict(kind='resource', resourceId='lamp', field=role)
        start = 0
    else:
        target = dict(kind='markdown', chapter=0)
        md = CASES[case]['markdown']
        pos = -1
        for _ in range(owner + 1):
            pos = md.index(':::figure{', pos + 1)
        start = units(md[:md.index(raw, pos)])
    visible = raw.replace('**', '')
    runs = [start, units(raw)]
    if raw == RIVER[0]:
        runs = [start, 4, start+6, 5, start+13, 7]
    if fixed and role == 'caption':
        visible = 'Figure\xa01. ' + visible
        runs = [-1, 10, *runs]
    return [role, visible, target, [start, start+units(raw)], runs]


def expected(case, file):
    fixed = file == 'facsimile.docx'
    owners = OWNERS.get(case, [0])
    if fixed and len(owners) == 2:
        owners = [0, 0]
    images, fields, bodies, bold = [], [], [], []
    for owner in owners:
        supplied = CATALOG if owner is None else FENCES.get(case, [RIVER])[owner]
        images.append([ART_HASH, [supplied[2]]])
        body = 'Figure 1.' if fixed and not supplied[0] else 'Figure 1. '
        for role, raw in zip(('caption', 'note'), supplied):
            if raw:
                fields.append(field(case, role, owner, raw, fixed))
                body += raw.replace('**', '')
                if raw == RIVER[0]:
                    bold.append('river')
        bodies.append(body)
    words = 'Marée.'
    ref = 'See Fig. 1.'
    if case == 'list' and fixed:
        words += '•' + ref + '•Last.'
    elif case in ('group', 'list'):
        words += ref + 'Last.'
    elif case in ('alias', 'late', 'implicit', 'both'):
        words += ref
    words += bodies[0]
    if 'Between.' in CASES[case]['markdown']:
        words += 'Between.'
    if len(bodies) > 1:
        words += bodies[1]
    if case in ('both', 'before'):
        words += ref
    return dict(words=words + 'After.', images=images, fields=fields, bold=bold)


def fingerprint(value):
    return digest(json.dumps(value, sort_keys=True, ensure_ascii=False).encode())


def inspect(root):
    return {f'{case}/{file}': story(root / case / file, case)
            for case in CASES for file in FILES}


def compare(actual, target):
    check(actual.keys() == target.keys(), 'file set')
    differences = {}
    counts = Counter(files=len(actual))
    for key, row in actual.items():
        wrong = [k for k in row if row[k] != target[key][k]]
        counts.update(k for k in row if k not in wrong)
        counts['matched'] += not wrong
        if wrong:
            differences[key] = wrong
    return dict(counts=dict(counts), differences=differences)


def timing(folder, cases=CASES, files=FILES):
    run = json.loads((folder / 'report.json').read_text())
    check(run['samples'] == 101 and run['warmups'] == 5, folder, 'incomplete timing')
    result = {}
    for file in files:
        rows = [r for r in run['results'] if r['file'] == file]
        check(len(rows) == len(cases) and {r['span'] for r in rows} == set(cases), folder, file)
        for row in rows:
            check(row['bytes'] == (folder / row['span'] / file).stat().st_size, folder, row)
        result[file] = {k: round(median(row[k] for row in rows), 6)
                        for k in ('p50', 'p95', 'p99', 'bytes', 'allocations', 'allocatedBytes')
                        if k in rows[0]}
    return result


def main():
    parser = ArgumentParser(description=__doc__)
    for arg in ('hosts', 'direct', 'bare'):
        parser.add_argument(arg, type=Path)
    for arg in ('output', 'before', 'check'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    hosts = dict(wasm=args.hosts / 'wasm', native=args.hosts / 'native', direct=args.direct, bare=args.bare)
    matrix = {key: inspect(root) for key, root in hosts.items()}
    for a, b in [('wasm', 'native'), ('direct', 'bare')]:
        check(matrix[a] == matrix[b], a, b)
        for file in matrix[a]:
            check((hosts[a] / file).read_bytes() == (hosts[b] / file).read_bytes(), a, b, file)
    target = {f'{case}/{file}': expected(case, file) for case in CASES for file in FILES}
    record = dict(inputs=fingerprint([CASES, CATALOG, ART_HASH, target,
                                      digest((HERE / 'publication.json').read_bytes())]),
                  hosts=fingerprint(matrix['wasm']), direct=fingerprint(matrix['direct']),
                  cross=compare(matrix['direct'], matrix['wasm']),
                  hostChecks=compare(matrix['wasm'], target), directChecks=compare(matrix['direct'], target))
    for name in ('cross', 'hostChecks', 'directChecks'):
        print(name, record[name]['counts'])
    if args.before:
        old = json.loads(args.before.read_text())
        check(record['inputs'] == old['inputs'], 'inputs or oracle changed')
    if args.check:
        old = json.loads(args.check.read_text())
        for field in record:
            check(record[field] == old[field], field)
    if args.require:
        for host in ('wasm', 'direct'):
            for key, row in matrix[host].items():
                for field in row:
                    check(row[field] == target[key][field], host, key, field, row[field], target[key][field])
    if args.output:
        record['medians'] = {name: timing(path) for name, path in hosts.items()}
        with args.output.open('x') as out:
            print(json.dumps(record, indent=2), file=out)


if __name__ == '__main__':
    main()
