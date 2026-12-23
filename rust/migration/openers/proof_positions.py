"""Verify the position and exact scope of a detached Word sign change."""
from argparse import ArgumentParser
import base64
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib

from exchange import check, digest
from figure_fields import fingerprint
from proof_returns import CASES, FILES

TEXT = {'code', 'heading', 'formula', 'nested', 'table', 'both', 'emptyPlain'}
TARGETS = TEXT | {'formulaTag'}
BODY = 'word/document.xml'
LEFT = b'<w:ind w:left="40" w:right="0" w:firstLine="0"/><w:jc w:val="left"/>'
RIGHT = b'<w:ind w:left="0" w:right="40" w:firstLine="0"/><w:jc w:val="right"/>'


def sign(case, package, right):
    with ZipFile(package) as z:
        doc = ET.fromstring(z.read(BODY))
        blob = ET.fromstring(z.read('customXml/item1.xml'))
        data = json.loads(zlib.decompress(base64.b64decode(blob.text), -15))
    text = 'x' if case in TEXT else '\u00a0'
    fields = [f for f in data['fragments'] if f.get('text') == text and f['target']['kind'] == 'generated']
    check(len(fields) == 1 and fields[0]['m'] == [-1, 1], case, fields)
    bookmark = '_ptx_' + fields[0]['id']
    found = []
    for shape in doc.findall('.//{*}anchor'):
        for p in shape.findall('.//{*}p'):
            if not any(bookmark in e.attrib.values() for e in p.findall('{*}bookmarkStart')):
                continue
            check(''.join(p.itertext()) == text, case, 'unexpected mark')
            check(p.find('.//{*}tab') is None, case, 'extra tab')
            h = shape.find('{*}positionH')
            check(h.get('relativeFrom') == 'page', case, 'unexpected frame')
            x = int(h.findtext('{*}posOffset')) / 12700
            width = int(shape.find('{*}extent').get('cx')) / 12700
            props = p.find('{*}pPr')
            jc = next(iter(props.find('{*}jc').attrib.values()))
            attr = {k.split('}')[-1]: int(v) for k, v in props.find('{*}ind').attrib.items()}
            edge = x + width - attr['right'] / 20 if right else x + attr['left'] / 20
            check(jc == ('right' if right else 'left'), case, jc)
            check(edge == (391.75 if right else 44.75), case, edge)
            found.append([text, jc, edge])
    check(len(found) == 1, case, found)
    return found[0]


def changes(before, after):
    touched = []
    for case in CASES:
        for file in FILES:
            old = before / case / file
            new = after / case / file
            if old.read_bytes() == new.read_bytes():
                continue
            check(file == FILES[-1] and case in TARGETS, case, file, 'unexpected change')
            with ZipFile(old) as a, ZipFile(new) as b:
                check(a.namelist() == b.namelist(), case)
                check([k for k in a.namelist() if a.read(k) != b.read(k)] == [BODY], case, 'additional change')
                # Only one paragraph is allowed to switch alignment and inset.
                data = b.read(BODY)
                check(any(data[:i] + LEFT + data[i + len(RIGHT):] == a.read(BODY)
                          for i in positions(data, RIGHT)), case, 'extra changes')
            touched.append(case)
    check(set(touched) == TARGETS, touched)
    return sorted(touched)


def positions(data, pattern):
    start = 0
    while (at := data.find(pattern, start)) >= 0:
        yield at
        start = at + len(pattern)


def inspect(root, direct, older):
    result = dict(inputs=fingerprint(CASES))
    for label, path in [('wasm', root / 'wasm'), ('direct', direct)]:
        summary = {k: sign(k, path / k / FILES[-1], older is not None) for k in sorted(TARGETS)}
        files = {f'{k}/{f}': digest((path / k / f).read_bytes()) for k in CASES for f in FILES}
        result[label] = dict(files=fingerprint(files), signs=summary)
        if older:
            previous = older[0] / 'wasm' if label == 'wasm' else older[1]
            result[label]['changed'] = changes(previous, path)
        print(label, len(files), len(summary), summary['code'])
    check(result['wasm']['signs'] == result['direct']['signs'], 'writer differences')
    return result


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('hosts', type=Path)
    parser.add_argument('direct', type=Path)
    parser.add_argument('--older', type=Path, nargs=2, metavar=('HOSTS', 'DIRECT'))
    parser.add_argument('--output', type=Path)
    parser.add_argument('--check', type=Path)
    args = parser.parse_args()
    record = inspect(args.hosts, args.direct, args.older)
    if args.check:
        check(record == json.loads(args.check.read_text()), 'changed controls')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(record, indent=2, ensure_ascii=False), file=out)
