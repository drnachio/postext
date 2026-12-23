"""Compare logical Word indents, physical frames and the resulting print."""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import fitz

from bidi_reviews import CASES
from box_returns import same_map
from exchange import check, digest
from figure_fields import fingerprint, timing
from proof_fit import BODY, BOX, FILES, geometry


def properties(p):
    attrs = p.find('{*}pPr/{*}ind')
    ind = {key.split('}')[-1]: int(v) for key, v in attrs.attrib.items()}
    jc = p.find('{*}pPr/{*}jc')
    check('firstLine' in ind or 'hanging' in ind, ind)
    return [p.find('{*}pPr/{*}bidi') is not None, next(iter(jc.attrib.values())),
            ind['left'], ind['right'], ind.get('firstLine', -ind.get('hanging', 0))]


def inspect(path):
    item = geometry(path)
    with ZipFile(path) as book:
        xml = ET.fromstring(book.read(BODY))
        fonts = sorted(i.file_size for i in book.infolist() if i.filename.endswith('.odttf'))
    frames = [a for a in xml.findall('.//{*}anchor') if a.find('.//{*}txbxContent') is not None]
    for shape, frame in zip(frames, item['frames'], strict=True):
        frame['role'] = shape.find('{*}docPr').get('name').split()[1]
        frame['paragraphs'] = [properties(p) for p in shape.findall('.//{*}txbxContent/{*}p')]
        check(frame['paragraphs'], path)
    return dict(fonts=fonts, frames=item['frames'], map=item['map'])


def compare(a, b):
    check(a['fonts'] == b['fonts'], a['fonts'], b['fonts'])
    differences = set()
    for x, y in zip(a['frames'], b['frames'], strict=True):
        check(x.keys() == y.keys(), x, y)
        differences.update(k for k in x if x[k] != y[k])
    return sorted(differences)


def locale(path, expected):
    with ZipFile(path) as book:
        xml = ET.fromstring(book.read(BODY))
    languages = {v for lang in xml.findall('.//{*}lang') for v in lang.attrib.values()}
    check(languages == {expected}, path, languages, expected)


def placement(box):
    # Only horizontal extents, logical indents and the marker's
    # position and direction can change in this set.
    if b'name="ptx marker ' in box:
        box = re.sub(rb'(<wp:positionH[^>]*><wp:posOffset>)-?\d+', rb'\1#', box)
        box = box.replace(b'<w:bidi/>', b'')
        box = box.replace(b'<w:rtl/>', b'').replace(b' w:bidi="en"', b'')
        # A numeral and its dot can now share the same run.
        box = re.sub(rb'(<w:r><w:rPr>(?:(?!</w:rPr>).)*</w:rPr><w:t xml:space="preserve">)'
                     rb'([12])</w:t></w:r>\1\.', rb'\1\2.', box)
    box = re.sub(rb'(<(?:wp:extent|a:ext) cx=")\d+', rb'\1#', box)
    return re.sub(rb'<w:ind w:left="-?\d+" w:right="-?\d+" w:(?:firstLine|hanging)="-?\d+"/>',
                  b'<w:ind/>', box)


def placement_change(before, after):
    if before.read_bytes() == after.read_bytes():
        return 0
    with ZipFile(before) as a, ZipFile(after) as b:
        check(a.namelist() == b.namelist(), after)
        check([n for n in a.namelist() if a.read(n) != b.read(n)] == [BODY], after, 'non-story change')
        x, y = a.read(BODY), b.read(BODY)
    check(BOX.sub(b'', x) == BOX.sub(b'', y), after, 'non-frame change')
    count = 0
    for old, new in zip(BOX.findall(x), BOX.findall(y), strict=True):
        if old != new:
            check(placement(old) == placement(new), after, 'unrelated change in frame')
            count += 1
    check(count, after, 'no explanation')
    return count


def document_matrix(root, label, check_locale=False, older=None):
    results, times = dict(inputs=fingerprint(CASES)), {}
    for host, subdir in [('wasm', 'wasm'), ('native', 'native'), ('direct', label), ('bare', label+'w')]:
        d = root / subdir
        paths = {f'{k}/{f}': d/k/f for k in CASES for f in FILES}
        hashes = {k: digest(v.read_bytes()) for k,v in paths.items()}
        if json.loads((d/'report.json').read_text())['samples']:
            times[host] = timing(d, CASES, FILES)
        if host in ('native','bare'):
            check(hashes == primary, host, 'packages differ')
            continue
        primary = hashes
        groups = {k: inspect(p) for k,p in paths.items()}
        if older:
            delta = {k: n for k,v in paths.items() if (n := placement_change(older/subdir/k, v))}
            results.setdefault('placements', {})[host] = delta
            print('changed documents and boxes', host, len(delta), sum(delta.values()))
        if check_locale:
            for k, path in paths.items():
                locale(path, CASES[k.split('/')[0]]['config'].get('locale', 'en'))
            results['sourceLocale'] = True
        for name in CASES:
            faces = groups[name + '/' + FILES[1]]['fonts']
            plex = CASES[name]['config']['bodyText']['fontFamily'].startswith('IBM Plex Sans')
            check(len(faces) == (2 if plex else 1), name, faces)
            check(not groups[name + '/' + FILES[0]]['fonts'], name)
        results[host] = dict(archives=fingerprint(hashes), frames=fingerprint(groups),
                             count=len(paths), boxes=sum(len(v['frames']) for v in groups.values()))
        if host == 'wasm':
            reference = groups
        else:
            results['different'] = {k: diff for k, v in groups.items() if (diff := compare(reference[k], v))}
            fields = sorted({col for diff in results['different'].values() for col in diff})
            print('package fields', {k: sum(k in d for d in results['different'].values()) for k in fields})
    return results, times


def printout(path):
    with fitz.open(path) as pdf:
        chars = []
        for page in pdf:
            for block in page.get_text('rawdict')['blocks']:
                for line in block.get('lines', []):
                    for span in line['spans']:
                        for c in span['chars']:
                            if not c['c'].isspace():
                                x, y = c['origin']
                                chars.append([c['c'], page.number, round(x, 4), round(y, 4), span['font']])
        check(chars, path)
        return dict(text=fingerprint([p[0] for p in chars]), count=len(chars),
                    pen=fingerprint([p[1:4] for p in chars]), faces=fingerprint([p[-1] for p in chars]),
                    pages=len(pdf), first=chars[0], last=chars[-1])


def prints(root, office):
    data = dict(office=(root/'version').read_text().split()[1], pymupdf=fitz.VersionBind)
    for variant in FILES:
        rows, inputs = {}, {}
        for host in ('wasm','direct'):
            rows[host] = {}
            for name in CASES:
                key = f'{host}-{name}-{Path(variant).stem}'
                src = root/'in'/(key+'.docx')
                check(src.read_bytes() == (office/host/name/variant).read_bytes(), key, 'printed another export')
                same_map(src, root/'docx'/(key+'.docx'))
                inputs[key] = digest(src.read_bytes())
                rows[host][name] = printout(root/'pdf'/(key+'.pdf'))
        diff = {k: [name for name in CASES if rows['wasm'][name][k] != rows['direct'][name][k]]
                for k in ('text','pen','faces','pages')}
        print(variant, {k: len(v) for k,v in diff.items()})
        data[variant] = dict(inputs=fingerprint(inputs), printed=fingerprint(rows), different=diff,
                             last={h: {k: v[k]['last'] for k in ('single','large','arabic','hebrew','mixed')}
                                   for h,v in rows.items()},
                             count={k: [rows[h][k]['count'] for h in ('wasm','direct')] for k in CASES})
    return data


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--direct', default='direct')
    parser.add_argument('--locale', action='store_true', help='verify language on all Word runs')
    for key in ('office','check','output','older'):
        parser.add_argument('--'+key, type=Path)
    args = parser.parse_args()
    evidence, medians = document_matrix(args.folder, args.direct, args.locale, args.older)
    if args.office:
        evidence['office'] = prints(args.office, args.folder)
    if args.check:
        expected = json.loads(args.check.read_text())['evidence']
        if not args.office:
            expected.pop('office', None)
        check(evidence == expected, 'geometry or print changed')
    if args.output:
        check(len(medians) == 4, 'incomplete timing')
        with args.output.open('x') as out:
            print(json.dumps(dict(evidence=evidence, medians=medians), ensure_ascii=False, indent=2), file=out)


if __name__ == '__main__':
    main()
