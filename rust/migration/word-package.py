"""Independent checks for controlled .docx test outputs, not a document reader.

Pass a cases directory and optionally the candidate directory. Inspect
all XML/relationship parts and the compressed Postext map, including the
source snapshot. Never rewrite a reference package or an observed map.
"""
import base64
from collections import Counter
import json
from pathlib import Path
import posixpath
import sys
import xml.etree.ElementTree as ET
import zipfile
import zlib

W = '{http://schemas.openxmlformats.org/wordprocessingml/2006/main}'
R = '{http://schemas.openxmlformats.org/officeDocument/2006/relationships}'
P = '{http://schemas.openxmlformats.org/package/2006/relationships}'
WP = '{http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing}'
DRAW = '{http://schemas.openxmlformats.org/drawingml/2006/main}'
MAP = '{https://postext.dev/ns/docx-map/1}postextExportMap'


def drawings(body):
    """Compare anchored page coordinates in EMUs, paint order and shape contents."""
    order = []
    for shape in body.iter(WP + 'anchor'):
        extent = shape.find(WP + 'extent')
        props = shape.find(WP + 'docPr')
        axes = [shape.find(WP + 'position' + axis) for axis in 'HV']
        pos = [(a.get('relativeFrom'), int(a.findtext(WP + 'posOffset'))) for a in axes]
        rotation = [int(a.get('rot', '0')) for a in shape.iter(DRAW + 'xfrm')]
        order.append(dict(name=props.get('name'), alt=props.get('descr'), pos=pos,
                          size=[int(extent.get(k)) for k in ('cx', 'cy')], rotation=rotation,
                          z=shape.get('relativeHeight'), behind=shape.get('behindDoc'),
                          text=''.join(t.text or '' for t in shape.iter(W + 't'))))
    return order


def tables(body):
    """Check actual grid widths, merges, cell margins, rules and repeated headers."""
    def props(node):
        if node is None:
            return []
        return [(e.tag.removeprefix(W), sorted((k.removeprefix(W), v) for k, v in e.attrib.items()))
                for e in node.iter()]

    result = []
    for table in body.iter(W + 'tbl'):
        rows = []
        for row in table.findall(W + 'tr'):
            rows.append(dict(style=props(row.find(W + 'trPr')),
                             cells=[props(c.find(W + 'tcPr')) for c in row.findall(W + 'tc')]))
        result.append(dict(style=props(table.find(W + 'tblPr')),
                           grid=props(table.find(W + 'tblGrid')), rows=rows))
    return result


def inspect(path):
    problems = []
    with zipfile.ZipFile(path) as z:
        names = set(z.namelist())
        assert len(names) == len(z.namelist()) and not z.testzip(), path
        xml = {p: ET.fromstring(z.read(p)) for p in names if p.endswith(('.xml', '.rels'))}
        declarations = xml['[Content_Types].xml']
        declared = {e.attrib['PartName'].lstrip('/') for e in declarations if 'PartName' in e.attrib}
        defaults = {e.attrib['Extension'] for e in declarations if 'Extension' in e.attrib}
        for name in sorted(declared - names):
            problems.append(f'absent content part {name}')
        for name in sorted(names - declared - {'[Content_Types].xml'}):
            if name.split('.')[-1] not in defaults:
                problems.append(f'missing type {name}')
        relationships = {}
        for file in sorted(k for k in xml if k.endswith('.rels')):
            directory, tail = file.rsplit('_rels/', 1)
            owner = directory + tail[:-5]
            seen = set()
            if owner and owner not in names:
                problems.append(f'no relationship owner {owner}')
            for link in xml[file].findall(P + 'Relationship'):
                key = link.attrib['Id']
                if key in seen:
                    problems.append(f'duplicate relationship {file} {key}')
                seen.add(key)
                if link.get('TargetMode') == 'External':
                    continue
                target = posixpath.normpath(posixpath.join(directory, link.attrib['Target'])).lstrip('/')
                if target not in names:
                    problems.append(f'absent relationship target {file} {target}')
            relationships[owner] = seen
        for file in sorted(xml):
            for element in xml[file].iter():
                for key, value in element.attrib.items():
                    if key.startswith(R) and value not in relationships.get(file, ()):
                        problems.append(f'missing relationship {file} {value}')
        maps = [e for e in xml.values() if e.tag == MAP]
        if len(maps) != 1:
            problems.append(f'{len(maps)} export maps')
        mapping = json.loads(zlib.decompress(base64.b64decode(maps[0].text), -15)) if maps else {}
        body = xml['word/document.xml']
        counts = Counter(e.tag.split('}')[-1] for e in body.iter())
        bookmarks = [e.get(W + 'name') for e in body.iter(W + 'bookmarkStart')]
        if len(set(bookmarks)) != len(bookmarks):
            problems.append('duplicate bookmark names')
        styles = sorted(e.get(W + 'styleId') for e in xml['word/styles.xml'].iter(W + 'style'))
        properties = {p.get('name'): ''.join(p.itertext()) for p in xml['docProps/custom.xml']}
        return dict(parts=sorted(names), bookmarks=bookmarks, styles=styles, properties=properties,
                    text=[e.text for e in body.iter(W + 't')], counts=dict(sorted(counts.items())),
                    map=mapping, drawings=drawings(body), tables=tables(body), problems=problems)


def summary(key, value):
    if key == 'drawings':
        return len(value)
    if key == 'map':
        return dict(fields=list(value), fragments=len(value.get('fragments', [])))
    return value


def run(host, candidate, flow_only=False):
    differences = Counter()
    cases = list(map(json.loads, (host / 'cases.ndjson').open()))
    if flow_only:
        cases = [c for c in cases if c['variant'] != 'facsimile']
    assert cases
    for case in cases:
        key = case['id']
        source = host / (key + '.docx')
        a = inspect(source)
        if candidate is None:
            m = a['map']
            print(json.dumps(dict(id=key, parts=len(a['parts']), styles=len(a['styles']),
                                  anchors=len(a['bookmarks']), fragments=len(m.get('fragments', [])),
                                  problems=a['problems'])))
            differences['invalid'] += bool(a['problems'])
            continue
        b = inspect(candidate / source.name)
        for field in a:
            if a[field] == b[field]:
                continue
            differences[field] += 1
            r = dict(id=key, field=field, expected=summary(field, a[field]), native=summary(field, b[field]))
            if field == 'drawings':
                for i, (x, y) in enumerate(zip(a[field], b[field])):
                    if x != y:
                        r['first'] = dict(index=i, expected=x, native=y)
                        break
            if field == 'map':
                r['different'] = sorted(k for k in set(a[field]) | set(b[field]) if a[field].get(k) != b[field].get(k))
                left, right = (v[field].get('fragments', []) for v in (a, b))
                for i, (x, y) in enumerate(zip(left, right)):
                    if x != y:
                        r['first'] = dict(index=i, expected=x, native=y)
                        break
            print(json.dumps(r, ensure_ascii=False))
        if b['problems']:
            differences['invalid'] += 1
    print(json.dumps(dict(cases=len(cases), differences=differences)), file=sys.stderr)
    return int(any(differences.values()))


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('host', type=Path)
    parser.add_argument('candidate', type=Path, nargs='?')
    parser.add_argument('--flow', action='store_true')
    args = parser.parse_args()
    sys.exit(run(args.host, args.candidate, args.flow))
