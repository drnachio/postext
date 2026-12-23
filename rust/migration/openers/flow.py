"""Compare flowing heading packages without composing any pages."""
from argparse import ArgumentParser
import base64
import json
from pathlib import Path
from runpy import run_path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib

from exchange import HERE, attrs, check, digest, nodes, text, values, word

package = run_path(str(HERE.parent / 'word-package.py'))['inspect']


def inspect(path):
    check(not package(path)['problems'], 'invalid package', path.name)
    with ZipFile(path) as z:
        check(z.testzip() is None, path.name)
        parts = word(z)
        doc = ET.fromstring(z.read('word/document.xml'))
        data = ET.fromstring(z.read('customXml/item1.xml'))
        source = json.loads(zlib.decompress(base64.b64decode(data.text), -15))
    fields = []
    for f in source['fragments']:
        if f['text'] in ('Study the diagram.', 'Two new lights.', 'Look back at First light.', 'A signal'):
            continue
        fields.append(dict(text=f['text'], kind=f['target']['kind'], role=f.get('role'),
                           source=f['range'], m=f['m'], atoms=f.get('atoms', [])))
    parts['fields'] = fields
    parts['hidden'] = [text(p, 't') for p in nodes(doc, 'p') if nodes(p, 'vanish')]
    parts['outline'] = values(doc, 'outlineLvl')
    parts['rules'] = [attrs(s) for p in nodes(doc, 'pBdr') for s in nodes(p, 'top')]
    parts['story'] = [[text(p, 't'), values(p, 'pStyle')] for p in nodes(doc, 'p') if text(p, 't') or nodes(p, 'blip')]
    parts['destinations'] = [n for n in values(doc, 'bookmarkStart', 'name') if not n.startswith('_ptx_')]
    return parts


def read(root):
    return {p.stem: inspect(p) for p in sorted(root.glob('*.docx'))}


def main():
    parser = ArgumentParser()
    parser.add_argument('hosts', type=Path)
    parser.add_argument('direct', type=Path)
    for k in ('before', 'output', 'check'):
        parser.add_argument('--' + k, type=Path)
    parser.add_argument('--require', action='store_true')
    parser.add_argument('--details', action='store_true')
    args = parser.parse_args()
    hosts = [args.hosts / name for name in ('wasm', 'native')]
    for file in ('requests', 'reports.json'):
        check((hosts[0]/file).read_bytes() == (hosts[1]/file).read_bytes(), file)
    reference, actual = read(hosts[0]), read(args.direct)
    cases = [json.loads(row)['id'] for row in (hosts[0]/'requests').read_text().splitlines()]
    check(len(cases) == len(reference) == (64 if args.details else 50) and set(cases) == reference.keys() == actual.keys(), 'missing case')
    hashes = {}
    differences = {}
    for case in sorted(cases):
        file = case + '.docx'
        sha = digest((hosts[0]/file).read_bytes())
        check(digest((hosts[1]/file).read_bytes()) == sha, 'different original files', case)
        hashes[case] = [sha, digest((args.direct/file).read_bytes())]
        left, right = reference[case], actual[case]
        diff = {k: [left[k], right[k]] for k in left if left[k] != right[k]}
        if diff:
            differences[case] = diff
    out = dict(source=digest((hosts[0]/'requests').read_bytes()), hashes=hashes, differences=differences)
    if args.before:
        old = json.loads(args.before.read_text())
        check(old['source'] == out['source'], 'source changed')
        check(all(old['hashes'][k][0] == h[0] for k,h in hashes.items()), 'original files changed')
    if args.check:
        check(out == json.loads(args.check.read_text()), 'flow evidence')
    print(len(cases), 'flow cases,', len(differences), 'different,',
          {k: sum(k in d for d in differences.values()) for k in next(iter(reference.values()))})
    if args.require:
        check(not differences, 'flow', list(differences))
    if args.output:
        with args.output.open('x') as f:
            json.dump(out, f, ensure_ascii=False, separators=(',', ':'))
            f.write('\n')


if __name__ == '__main__':
    main()
