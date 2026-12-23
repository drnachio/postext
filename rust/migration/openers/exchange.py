"""Cross-check editable heading structures in finished interchange files."""
from argparse import ArgumentParser
import base64
from hashlib import sha256
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib


HERE = Path(__file__).parent
ART = HERE.parents[2] / 'packages/postext-idml/corpus/pictures/lamp.png'
FILES = ('book.docx', 'manuscript.docx', 'facsimile.docx', 'book.idml')
LABELS = ('First light', 'Cape Verde', 'Navigation')


def check(ok, *msg):
    if not ok:
        raise ValueError(msg)


def name(e):
    return e.tag.split('}')[-1]


def nodes(e, tag):
    return [n for n in e.iter() if name(n) == tag]


def attrs(e):
    return {k.split('}')[-1]: v for k, v in e.attrib.items()}


def values(e, tag, prop='val'):
    return [attrs(n).get(prop) for n in nodes(e, tag)]


def text(e, tag):
    return ''.join(t.text or '' for t in nodes(e, tag))


def digest(data):
    return sha256(data).hexdigest()


def word(z):
    doc = ET.fromstring(z.read('word/document.xml'))
    styles = ET.fromstring(z.read('word/styles.xml'))
    rels = ET.fromstring(z.read('word/_rels/document.xml.rels'))
    targets = {v.get('Id'): v.get('Target') for v in rels}
    data = ET.fromstring(z.read('customXml/item1.xml'))
    source = json.loads(zlib.decompress(base64.b64decode(data.text), -15))
    fields = []
    for f in source['fragments']:
        if f['text'] == 'Study the diagram.':
            break
        fields.append(dict(text=f['text'], kind=f['target']['kind'], role=f['role'], source=f['range'], m=f['m']))
    drawings = []
    for d in nodes(doc, 'drawing'):
        if 'Study the diagram.' in text(d, 't'):
            break
        size = nodes(d, 'extent')[0]
        record = dict(emu=[int(n.text) for n in nodes(d, 'posOffset')] +
                      [int(size.get(k)) for k in ('cx', 'cy')])
        if nodes(d, 'blip'):
            path = targets[values(d, 'blip', 'embed')[0]]
            image = z.read(path[1:] if path.startswith('/') else 'word/' + path)
            check(image == ART.read_bytes(), 'Word changed the plate')
            record.update(picture=digest(image), alt=values(d, 'docPr', 'descr'),
                          crop=[attrs(n) for n in nodes(d, 'srcRect')])
        elif 'line' in values(d, 'prstGeom', 'prst'):
            record.update(rule=values(d, 'ln', 'w'), ink=values(d, 'srgbClr'))
        else:
            record.update(text=text(d, 't'), style=values(d, 'pStyle'),
                          font=sorted(set(values(d, 'rFonts', 'ascii'))),
                          size=sorted(set(values(d, 'sz'))), line=values(d, 'spacing', 'line'))
        drawings.append(record)
    paragraphs = []
    for p in nodes(doc, 'p'):
        if nodes(p, 'anchor'):
            continue
        if text(p, 't') == 'Study the diagram.':
            break
        if text(p, 't') or nodes(p, 'blip'):
            paragraphs.append([text(p, 't'), values(p, 'pStyle')])
    ids = {st for _, group in paragraphs for st in group}
    defined = {attrs(s)['styleId']: dict(size=values(s, 'sz'), color=values(s, 'color'),
                                        font=values(s, 'rFonts', 'ascii'), outline=values(s, 'outlineLvl'))
               for s in nodes(styles, 'style') if attrs(s).get('styleId') in ids}
    check(ids.issubset(defined), 'undefined paragraph styles', ids.difference(defined))
    bookmarks = values(doc, 'bookmarkStart', 'name')
    for f in source['fragments']:
        check(bookmarks.count('_ptx_' + f['id']) == 1, 'Word review bookmark', f['id'])
    links = []
    for link in nodes(doc, 'hyperlink'):
        at = attrs(link)
        if 'anchor' in at:
            check(at['anchor'] in bookmarks, 'missing internal bookmark', at)
            href = '#' + at['anchor']
        else:
            href = targets[at['id']]
        links.append([text(link, 't'), href])
    return dict(variant=source['variant'], design=source.get('design'), fields=fields,
                paragraphs=paragraphs, definitions=defined, drawing=drawings, links=links)

def geometry(e):
    a, b, c, d, x, y = map(float, e.get('ItemTransform').split())
    points = []
    for node in nodes(e, 'PathPointType'):
        u, v = map(float, node.get('Anchor').split())
        points.append((a*u + c*v + x, b*u + d*v + y))
    return [round(f(vector), 5) for f in (min, max) for vector in zip(*points)]


def idml(z):
    roots = [ET.fromstring(z.read(path)) for path in z.namelist() if path.endswith('.xml')]
    items = [e for root in roots for e in root.iter()]
    stories = {e.get('Self'): e for e in items if e.tag == 'Story'}
    sources = {e.get('Self'): text(e, 'Content') for e in items if e.tag == 'HyperlinkTextSource'}
    targets = {e.get('Self'): e.get('DestinationURL') or e.get('DestinationPage') for e in items
               if e.tag in ('HyperlinkPageDestination', 'HyperlinkURLDestination')}
    labels, body, links = [], [], []
    for e in items:
        if e.tag == 'TextFrame':
            story = stories[e.get('ParentStory')]
            content = text(story, 'Content')
            record = dict(bounds=geometry(e), text=content,
                          style=values(story, 'ParagraphStyleRange', 'AppliedParagraphStyle'))
            if content in LABELS:
                labels.append(record)
            else:
                body.append(record)
        elif e.tag == 'Rectangle' and nodes(e, 'Image'):
            image = nodes(e, 'Image')[0]
            contents = nodes(image, 'Contents')
            if contents:
                data = base64.b64decode(contents[0].text)
            else:
                uri = nodes(image, 'Link')[0].get('LinkResourceURI')
                data = z.read(uri.removeprefix('file:'))
            check(data == ART.read_bytes(), 'IDML changed the plate')
            labels.append(dict(bounds=geometry(e), picture=digest(data),
                               alt=values(e, 'ObjectExportOption', 'CustomAltText'),
                               transform=list(map(float, image.get('ItemTransform').split()))))
        elif e.tag == 'GraphicLine':
            labels.append(dict(bounds=geometry(e), rule=float(e.get('StrokeWeight')), ink=e.get('StrokeColor')))
        elif e.tag == 'Hyperlink':
            links.append([sources[e.get('Source')], targets[text(e, 'Destination')]])
    return dict(stories=len(stories), design=labels, body=body, links=links)


def inspect(root, files=FILES):
    result = {}
    for span in ('page', 'column'):
        for file in files:
            path = root / span / file
            with ZipFile(path) as z:
                check(z.testzip() is None, path)
                info = (idml if file.endswith('.idml') else word)(z)
            result[f'{span}/{file}'] = dict(bytes=path.stat().st_size, sha256=digest(path.read_bytes()), data=info)
    return result

def changes(js, rust):
    issues = {}
    for key in js:
        a, b = [v[key]['data'] for v in (js, rust)]
        delta = [k for k in a if a[k] != b[k]]
        if delta:
            issues[key] = delta
    return issues


def heading_stories(before, current):
    """Match all positioned objects and keep each deliberate link difference visible."""
    check(current['input'] == before['input'] and current['reference'] == before['reference'], 'new controls')
    a, b = before['native'], current['native']
    check(a.keys() == b.keys() and len(b) == 10, 'case count')
    for key, file in b.items():
        if not key.endswith('.idml'):
            check(file == a[key], 'unrelated package change', key)
            continue
        old, direct, original = [v[key]['data'] for v in (a, b, current['reference'])]
        check(old['stories'] == 1 and not old['design'], 'unexpected baseline', key)
        check(original['stories'] == direct['stories'] == 4, 'body and three labels', key)
        # Compare ordered objects including styles, positions, paths,
        # plate bytes, crop transform and alternative text.
        check(len(direct['design']) == 5 and direct['design'] == original['design'], 'artwork', key)
        check(direct['body'] == original['body'] and len(direct['body']) == 2, 'thread', key)
        check(original['links'] == [['First', '#light'], ['light.', '#light']], 'legacy links', key)
        check(direct['links'] == [['First light', 'pg1'], ['Cape Verde', 'https://example.org/lantern'],
                                  ['First light.', 'pg0']], 'native destinations', key)


def sizing(old, current):
    """Only enlarge the three designed text boxes and correct their pitch."""
    check(current['input'] == old['input'], 'changed fixture')
    for host in ('reference', 'native'):
        check(current[host].keys() == old[host].keys(), host, 'changed case count')
        for pair, before in old[host].items():
            after = current[host][pair]
            if not pair.endswith(('/facsimile.docx', '/embedded.docx')):
                check(after == before, host, pair, 'unrelated output')
                continue
            left, right = before['data'], after['data']
            for field in left:
                if field != 'drawing':
                    check(left[field] == right[field], host, pair, field)
            check(len(left['drawing']) == len(right['drawing']) == 5, host, pair, 'layers')
            for a, b in zip(left['drawing'], right['drawing']):
                if a.get('text') not in LABELS:
                    check(a == b, host, pair, 'artwork changed')
                    continue
                for field in a:
                    if field not in ('emu', 'line'):
                        check(a[field] == b[field], host, pair, field)
                # Origin at 20 pt inside a 96 pt slot with a 2 pt start margin.
                check(b['emu'][0] == a['emu'][0] == 18 * 12700 and
                      a['emu'][2] < b['emu'][2] == 98 * 12700, host, pair, 'width', b)
            check(right['drawing'] == current['reference'][pair]['data']['drawing'], pair, 'placements')


def main():
    parser = ArgumentParser()
    for arg in ('hosts', 'direct', 'bare'):
        parser.add_argument(arg, type=Path)
    for arg in ('output', 'before', 'check'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--plates', action='store_true')
    parser.add_argument('--sizing', type=Path)
    parser.add_argument('--stories', type=Path)
    args = parser.parse_args()
    files = FILES + ('embedded.docx',) if args.plates else FILES
    hosts = dict(wasm=args.hosts / 'wasm', native=args.hosts / 'native', direct=args.direct, bare=args.bare)
    reference = inspect(hosts['wasm'], files)
    check(inspect(hosts['native'], files) == reference, 'JS interchange artifacts changed across backends')
    actual = inspect(hosts['direct'], files)
    check(inspect(hosts['bare'], files) == actual, 'Rust interchange artifacts changed across targets')
    differences = changes(reference, actual)
    record = dict(input=digest((HERE / 'publication.json').read_bytes()), reference=reference,
                  native=actual, differences=differences)
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('input', 'reference'):
            check(record[field] == old[field], field)
    if args.sizing:
        sizing(json.loads(args.sizing.read_text()), record)
    if args.stories:
        heading_stories(json.loads(args.stories.read_text()), record)
    if args.check:
        old = json.loads(args.check.read_text())
        for field in record:
            check(record[field] == old[field], field)
    if args.output:
        metrics = {}
        for name, folder in hosts.items():
            run = json.loads((folder / 'report.json').read_text())
            check(run['samples'] == 101 and run['warmups'] == 5, name, 'incomplete timing')
            run['results'] = [r for r in run['results'] if r['file'] in files]
            check(len(run['results']) == 2 * len(files), name, 'missing file')
            for result in run['results']:
                key = result['span'] + '/' + result['file']
                check(not result.get('warnings'), name, key, result.get('warnings'))
                check(result['bytes'] == (folder / key).stat().st_size, name, key, 'byte count')
            metrics[name] = run
        record['metrics'] = metrics
        with args.output.open('x') as out:
            json.dump(record, out, ensure_ascii=False, indent=2)
            out.write('\n')
    print('Compared', len(reference), 'files on four paths.', differences)


if __name__ == '__main__':
    main()
