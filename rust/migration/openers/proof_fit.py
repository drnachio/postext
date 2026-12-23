"""Audit substituted and embedded Word faces on the same positioned paragraphs."""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from exchange import check, digest
from figure_fields import fingerprint, timing

CASES = json.loads(Path(__file__).with_name('word-fit.json').read_text())
FILES = ('facsimile.docx', 'embedded.docx')
BODY = 'word/document.xml'
BOX = re.compile(rb'<wp:anchor\b.*?</wp:anchor>', re.S)


def geometry(package):
    with ZipFile(package) as z:
        xml = ET.fromstring(z.read(BODY))
        fonts = [s for s in z.namelist() if s.endswith('.odttf')]
        story = digest(z.read('customXml/item1.xml'))
    frames = []
    for shape in xml.findall('.//{*}anchor'):
        holder = shape.find('.//{*}txbxContent')
        if holder is None:
            continue
        def coord(axis):
            e = shape.find('{*}position' + axis)
            check(e.get('relativeFrom') == 'page', package, axis)
            return int(e.find('{*}posOffset').text)
        extent = shape.find('{*}extent')
        width, height = (int(extent.get(k)) for k in ('cx', 'cy'))
        turn = shape.find('.//{*}xfrm')
        frames.append(dict(words=''.join(holder.itertext()), box=[coord('H'), coord('V'), width, height],
                           turn=int(turn.get('rot', '0')) if turn is not None else 0,
                           breaks=len(holder.findall('.//{*}br')), tabs=len(holder.findall('.//{*}tab'))))
    check(frames, package)
    return dict(map=story, frames=frames, fonts=len(fonts))


def read(root, faces):
    files, frames = {}, {}
    for case in CASES:
        for i, file in enumerate(FILES):
            key = case + '/' + file
            path = root/key
            files[key] = digest(path.read_bytes())
            frames[key] = geometry(path)
            check(frames[key]['fonts'] == (faces if i else 0), path, frames[key]['fonts'])
    return dict(files=fingerprint(files), frames=fingerprint(frames), count=len(files)), frames


def title_change(x, y, package):
    check(b'name="ptx callout ' in x, package, 'changed unrelated shape')
    old = b'<w:ind w:left="0" w:right="40" w:firstLine="0"/><w:jc w:val="right"/>'
    new = b'<w:ind w:left="40" w:right="0" w:firstLine="0"/><w:jc w:val="left"/>'
    rtl = b'<w:bidi/>' in x
    if rtl and old in x:
        check(x.replace(old,new,1) == y, package, 'changed more than the bidi origin')
        return 'logicalStart'
    axis = b'cy' if b'vert="eaVert"' in x else b'cx'
    def size(shape):
        pattern = rb'<(?:wp:extent|a:ext) [^>]*?\b' + axis + rb'="(\d+)"'
        a,b = [int(n) for n in re.findall(pattern, shape)]
        check(a == b, package, 'inconsistent shape extent')
        return a
    before, after = size(x), size(y)
    check(after > before, package, 'extent shrank')
    if rtl:
        left = re.compile(rb'<wp:positionH[^>]*><wp:posOffset>(-?\d+)</wp:posOffset>')
        a, b = [int(left.search(shape)[1]) for shape in (x,y)]
        check(abs((b+after)-(a+before)) <= 1, package, 'right edge moved')
        x = left.sub(lambda m: m[0].replace(m[1],str(b).encode()), x)
    expected = x.replace(axis + b'="' + str(before).encode() + b'"',axis + b'="' + str(after).encode() + b'"')
    check(expected == y, package, 'moved text or unrelated XML')
    return [axis.decode(), before, after]


def scope(old, new):
    if old.read_bytes() == new.read_bytes():
        return []
    with ZipFile(old) as a, ZipFile(new) as b:
        check(a.namelist() == b.namelist(), new)
        check([n for n in a.namelist() if a.read(n) != b.read(n)] == [BODY], new, 'non-story change')
        before, after = a.read(BODY), b.read(BODY)
    check(BOX.sub(b'', before) == BOX.sub(b'', after), new, 'non-anchor change')
    delta = []
    for x, y in zip(BOX.findall(before), BOX.findall(after), strict=True):
        if x == y:
            continue
        delta.append(title_change(x,y,new))
    check(delta, new, 'no explanation')
    return delta


def notices(root, report):
    if report['engine'] == 'rust':
        return sorted(k + '/' + f for k in CASES for f in FILES
                      if 'unfitted-line-prefix' in (root/k/(f + '.log')).read_text())
    return sorted(r['span'] + '/' + r['file'] for r in report['results']
                  if 'unfitted-line-prefix' in r['warnings'])


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('direct')
    parser.add_argument('--true-bold', action='store_true')
    parser.add_argument('--older', type=Path)
    for k in ('check','output'):
        parser.add_argument('--'+k, type=Path)
    args = parser.parse_args()
    hosts = dict(wasm='wasm', native='native', direct=args.direct, bare=args.direct+'w')
    evidence = dict(inputs=fingerprint(CASES), faces=2 if args.true_bold else 1)
    times = {}
    for host, label in hosts.items():
        root = args.folder/label
        hashes, frames = read(root, evidence['faces'])
        report = json.loads((root/'report.json').read_text())
        if args.older and host != 'bare':
            # The bare publication example returns bytes only.
            expected = [] if args.true_bold else [k + '/' + FILES[0] for k in ('ascii','break','plain','wrapped')]
            evidence.setdefault('warnings', {})[host] = actual = notices(root, report)
            check(actual == expected, host, actual, 'font substitution warning')
        if report['samples']:
            times[host] = timing(root, CASES, FILES)
        if host in ('wasm', 'direct'):
            evidence[host] = hashes
            hashes['headers'] = {k: [[round(n / 12700, 4) for n in r['box']] for r in v['frames']
                                      if 'Plan A' in r['words']] for k,v in frames.items() if k.startswith('header/')}
            if args.older:
                hashes['delta'] = {k: d for k in frames if (d := scope(args.older/label/k, root/k))}
            print(host, hashes['headers'], len(hashes.get('delta',{})))
        else:
            primary = 'wasm' if host == 'native' else 'direct'
            check(all(evidence[primary][k] == v for k,v in hashes.items()), host, 'package or frame mismatch')
    if args.check:
        check(evidence == json.loads(args.check.read_text())['evidence'], 'fixture changed')
    if args.output:
        check(times.keys() == hosts.keys(), 'missing timing')
        with args.output.open('x') as out:
            print(json.dumps(dict(evidence=evidence, medians=times), indent=2), file=out)


if __name__ == '__main__':
    main()
