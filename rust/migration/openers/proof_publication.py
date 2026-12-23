"""Trace proof signs through actual Word stories, PDF, HTML, EPUB and IDML."""
from argparse import ArgumentParser
import base64
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib

import callout_publication as paper
from exchange import check, digest, name
from figure_fields import fingerprint, timing
from proof_returns import CASES, FILES
from word_tabs import projection


def prop(node, key, attr='val', default=None):
    if node is not None:
        for c in node:
            if name(c) == key:
                return next((v for a, v in c.attrib.items() if a.split('}')[-1] == attr), '')
    return default


def active(node, key):
    return prop(node, key) not in (None, '0', 'false', 'off')


def word(path):
    row = projection(path, CASES)
    with ZipFile(path) as book:
        doc = ET.fromstring(book.read('word/document.xml'))
        data = ET.fromstring(book.read('customXml/item1.xml'))
        source = json.loads(zlib.decompress(base64.b64decode(data.text), -15))
    fonts, colors, flags, gaps, breaks, visible = [], [], [], [], [], []
    for p in doc.iter():
        if name(p) == 'pPr':
            for tab in p.findall('{*}tabs/{*}tab'):
                gaps.append({k.split('}')[-1]: v for k, v in tab.attrib.items()})
        elif name(p) == 'r':
            pr = p.find('{*}rPr')
            kind = prop(pr, 'rStyle', default='')
            font = prop(pr, 'rFonts', 'ascii')
            ink = prop(pr, 'color')
            for n in p:
                if name(n) in ('br', 'tab'):
                    breaks.append([len(visible), name(n)])
                if name(n) != 't':
                    continue
                for c in n.text or '':
                    if c.isspace():
                        continue
                    visible.append(c)
                    fonts.append([font, kind, active(pr, 'b'), active(pr, 'i')])
                    colors.append(ink)
            if pr is not None:
                check(not active(pr, 'i') or active(pr, 'iCs'), path, 'italic mismatch')
                check(not active(pr, 'b') or active(pr, 'bCs'), path, 'bold mismatch')
    for f in source['fragments']:
        for entry in f.get('formats', []):
            flags.append([f.get('role'), f['range'], entry])
    atoms = [a for f in source['fragments'] for a in f.get('atoms', [])]
    return dict(**row, nonSpace=''.join(visible), faces=fonts, ink=colors, stops=gaps, breaks=breaks,
                flags=flags, atoms=atoms)


def docs(root):
    rows = {file: {k: word(root / k / file) for k in CASES} for file in FILES}
    files = {f'{k}/{file}': digest((root / k / file).read_bytes()) for k in CASES for file in FILES}
    fixed = rows[FILES[-1]]
    stops = {k: r['stops'] for k, r in fixed.items() if r['stops']}
    return rows, dict(files=fingerprint(files), projections=fingerprint(rows), stops=stops,
                      hardBreaks=sum(n == 'br' for r in fixed.values() for _, n in r['breaks']),
                      tabs=sum(n == 'tab' for r in fixed.values() for _, n in r['breaks']),
                      overlaps=sum(r['overlaps'] for r in fixed.values()),
                      storiesWithX=[k for k, r in fixed.items() if any('x' in s[1] for s in r['stories'])])


def differences(a, b):
    result = {}
    for file in FILES:
        left, right = a[file], b[file]
        delta = {key: [k for k in CASES if left[k][key] != right[k][key]] for key in next(iter(left.values()))}
        result[file] = {k: v for k, v in delta.items() if v}
        print(file, {k: len(v) for k, v in result[file].items()}, delta['words'])
    return result


def main():
    parser = ArgumentParser(description=__doc__)
    for key in ('hosts', 'direct', 'bare'):
        parser.add_argument(key, type=Path)
    for key in ('before', 'output', 'check'):
        parser.add_argument('--' + key, type=Path)
    parser.add_argument('--pages', action='store_true')
    parser.add_argument('--validated', action='store_true')
    parser.add_argument('--previous', action='store_true', help='before proof signs')
    args = parser.parse_args()
    roots = dict(wasm=args.hosts / 'wasm', native=args.hosts / 'native', direct=args.direct, bare=args.bare)
    read = (lambda r: paper.read(r, CASES)) if args.pages else docs
    files = paper.FILES if args.pages else FILES
    result = dict(inputs=fingerprint(CASES), outputs=len(CASES)*len(files))
    projections = {}
    for host, root in roots.items():
        projections[host], summary = read(root)
        if host in ('wasm', 'direct'):
            result[host] = summary
        else:
            other = 'wasm' if host == 'native' else 'direct'
            check(summary == result[other] and projections[host] == projections[other], root, other)
            for k in CASES:
                for file in files:
                    check((root / k / file).read_bytes() == (roots[other] / k / file).read_bytes(), k, file, host)
    compare = paper.compare if args.pages else differences
    result['differences'] = compare(projections['wasm'], projections['direct'])
    if args.validated:
        check(args.pages, 'validators only for page exports')
        missing = {'astral', 'joined', 'wrapped'}
        result['validation'] = {h: paper.validators(roots[h], h == 'wasm', CASES, missing |
                                ({'solid'} if h == 'direct' and args.previous else set())) for h in ('wasm', 'direct')}
    if args.before:
        old = json.loads(args.before.read_text())
        for key in ('inputs', 'wasm'):
            check(result[key] == old[key], key, 'reference changed')
    if args.check:
        old = json.loads(args.check.read_text())
        for k, v in result.items():
            check(v == old[k], k)
    if args.output:
        result['medians'] = {h: timing(r, CASES, files) for h, r in roots.items()}
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2, ensure_ascii=False), file=out)


if __name__ == '__main__':
    main()
