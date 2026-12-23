"""Inspect the actual artifacts of a designed title on both sides of the migration."""
from argparse import ArgumentParser
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import fitz


def check(ok, label):
    if not ok:
        raise AssertionError(label)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def rect(r):
    return [round(c, 4) for c in r]


def pdf(path):
    with fitz.open(path) as book:
        check(len(book) == 2, path)
        page = book[0]
        tags, figures = [], []
        # Walk the reachable structure in reading order. K can also
        # point to an annotation or a page through an MCR dictionary.
        root = book.xref_get_key(book.pdf_catalog(), 'StructTreeRoot')
        check(root[0] == 'xref', path)
        stack, visited = [int(root[1].split()[0])], set()
        while stack:
            i = stack.pop()
            kind = book.xref_get_key(i, 'Type')[1]
            if kind not in ('/StructElem', '/StructTreeRoot'):
                continue
            check(i not in visited, ('repeated structure child', i))
            visited.add(i)
            kids = book.xref_get_key(i, 'K')[1]
            stack.extend(int(n) for n in reversed(re.findall(r'(\d+) \d+ R', kids)))
            if kind == '/StructTreeRoot':
                continue
            tag = book.xref_get_key(i, 'S')[1]
            tags.append(tag)
            if tag == '/Figure':
                figures.append(book.xref_get_key(i, 'Alt')[1])
        links = [[q.get('uri', q.get('page')), rect(q['from'])] for q in page.get_links()]
        return dict(text=page.get_text().split(), words=[rect(w[:4]) for w in page.get_text('words')],
                    links=links, figures=figures, tags=tags,
                    nextLinks=[l.get("page") for l in book[1].get_links()],
                    pictures=[rect(pic['bbox']) for pic in page.get_image_info()],
                    toc=[x[:3] for x in book.get_toc()])


class Reader(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links, self.alt, self.text, self.ignored = [], [], [], []

    def handle_starttag(self, tag, attrs):
        node = dict(attrs)
        # A decorative SVG can carry an alternative and still be
        # hidden from readers by the surrounding art layer.
        if self.ignored or tag in ('head', 'script', 'style', 'nav') or node.get('aria-hidden') == 'true' or 'hidden' in node:
            if tag not in ('img', 'br', 'meta', 'link', 'area', 'input', 'hr', 'source', 'wbr'):
                self.ignored.append(tag)
            return
        if tag in ('a', 'area'):
            self.links.append(node.get('href') or node.get('xlink:href') or '')
        if tag in ('img', 'image') or node.get('role') == 'img':
            self.alt.append(node.get('alt') or node.get('aria-label') or '')

    def handle_endtag(self, tag):
        if self.ignored and self.ignored[-1] == tag:
            self.ignored.pop()

    def handle_data(self, data):
        if not self.ignored and data.strip():
            self.text.append(data.strip())

    def report(self):
        return dict(lead=' '.join(self.text).count('Cape Verde'),
                    picture=self.alt.count('Brass lantern'),
                    external=self.links.count('https://example.org/lantern'),
                    internal=sum('#' in k and not k.startswith(('https:', 'http:')) for k in self.links))


def reader(path):
    result = Reader()
    if path.suffix == '.epub':
        with ZipFile(path) as package:
            # Exclude navigation and cover links. Only inspect the
            # publication spine files carrying the actual opening.
            for f in package.namelist():
                if f.endswith('.xhtml'):
                    source = package.read(f).decode()
                    if any(term in source for term in ('Study', 'Brass lantern', 'Cape Verde', 'Navigation')):
                        result.feed(source)
    else:
        result.feed(path.read_text())
    result.close()
    return result.report()


def editable(path):
    with ZipFile(path) as package:
        parts = [name for name in package.namelist()
                 if (name.startswith(('Spreads/', 'Stories/')) and name.endswith('.xml'))
                 or name == 'word/document.xml']
        check(parts, path)
        nodes = [node for part in parts for node in ET.fromstring(package.read(part)).iter()]
        words = ''.join(node.text or '' for node in nodes if node.tag.split('}')[-1] in ('Content', 't'))
        return dict(title='Firstlight' in re.sub(r'\s+', '', words),
                    lead='CapeVerde' in re.sub(r'\s+', '', words),
                    images=sum(node.tag.split('}')[-1] in ('Image', 'blip') for node in nodes),
                    assets=sum(n.lower().endswith('.png') for n in package.namelist()))


def evidence(folder, native=False):
    outputs = {}
    for span in ('page', 'column'):
        root = folder / span
        paths = ('ua1.pdf', 'ua2.pdf', 'fixed.html', 'flow.epub', 'fixed.epub')
        if native:
            paths += ('basic.pdf', 'flow.html', 'page.svg', 'page.png', 'book.idml', 'book.docx', 'facsimile.docx')
        proof = {}
        for file in paths:
            p = root / file
            if file in ('ua1.pdf', 'ua2.pdf'):
                proof[file] = pdf(p)
            elif p.suffix in ('.html', '.epub', '.svg'):
                proof[file] = reader(p)
            elif p.suffix in ('.idml', '.docx'):
                proof[file] = editable(p)
            elif file == 'page.png':
                check(p.read_bytes().startswith(b'\x89PNG'), p)
            else:
                check(p.read_bytes().startswith(b'%PDF-'), p)
        outputs[span] = dict(inspect=proof, sha256={file: digest(root / file) for file in paths})
    return outputs


def differences(host, direct):
    changes = {}
    for span, content in host.items():
        new = direct[span]['inspect']
        for name, old in content['inspect'].items():
            active = new[name]
            changes[span + '/' + name] = [key for key, value in old.items() if active[key] != value]
            if name.endswith('.pdf'):
                check(old['figures'] == ['Brass lantern'], name)
                check(old['links'] == [[1, [20, 20, 116, 35]], ['https://example.org/lantern', [20, 38, 116, 53]]], name)
            if name == 'flow.epub':
                check(old['lead'] == old['picture'] == 1, name)
    return {k: v for k, v in changes.items() if v}


def owners(path):
    """Match the two reachable Link kids of H1 to real page annotations."""
    with fitz.open(path) as book:
        reachable, stack = set(), [int(book.xref_get_key(book.pdf_catalog(), 'StructTreeRoot')[1].split()[0])]
        annotations = {link['xref'] for link in book[0].get_links()}
        found = []
        while stack:
            i = stack.pop()
            if i in reachable or book.xref_get_key(i, 'Type')[1] not in ('/StructTreeRoot', '/StructElem'):
                continue
            reachable.add(i)
            kids = book.xref_get_key(i, 'K')[1]
            stack.extend(int(n) for n in reversed(re.findall(r'(\d+) \d+ R', kids)))
            if book.xref_get_key(i, 'S')[1] != '/Link':
                continue
            parent = int(book.xref_get_key(i, 'P')[1].split()[0])
            if book.xref_get_key(parent, 'S')[1] != '/H1':
                continue
            ids = [int(n) for n in re.findall(r'/Obj\s+(\d+) \d+ R', kids)]
            check(len(ids) == 1 and ids[0] in annotations and '/MCID' in kids, ('link content', path, i))
            annotations.remove(ids[0])
            found.append(book.xref_get_key(ids[0], 'Contents')[1])
        check(not annotations and found == ['First light', 'Cape Verde'], ('title annotation parents', path, found))


def verify(folder):
    for span in ('page', 'column'):
        root = folder / span
        for profile in ('ua1', 'ua2'):
            owners(root / (profile + '.pdf'))
        flow = reader(root / 'flow.html')
        check(flow['lead'] == flow['picture'] == 1, (span, 'HTML reflow'))
        svg = reader(root / 'page.svg')
        check(svg['picture'] == svg['external'] == 1 and not svg['internal'], (span, 'standalone SVG'))
        with ZipFile(root / 'fixed.epub') as package:
            pages = [ET.fromstring(package.read(f'OEBPS/pages/page-{n:04}.xhtml')) for n in (1, 2)]
            for n, label in enumerate(('First light', 'A signal')):
                actions = [e for e in pages[n].iter() if e.tag.endswith('}a')]
                check(len(actions) == 2 - n, (span, n, 'fixed actions'))
                if n == 0:
                    check([e.get('aria-label') for e in actions] == [label, 'Cape Verde'], ('accessible names', span))
                file, anchor = actions[0].get('href').split('#')
                check(file == f'page-{2-n:04}.xhtml', ('other spine item', file))
                titles = [e for e in pages[1-n].iter() if e.get('id') == anchor]
                check(len(titles) == 1 and titles[0].tag.endswith(('}h1', '}h2')), ('EPUB target', anchor))
        with ZipFile(root / 'flow.epub') as package:
            body = ET.fromstring(package.read('OEBPS/text/chapter-001.xhtml'))
            images = [e for e in body.iter() if e.tag.endswith('}img') and e.get('alt') == 'Brass lantern']
            check(len(images) == 1, (span, 'reflow image'))
            image = images[0].get('src')
            check(image.startswith('../images/'), (span, image))
            lamp = Path(__file__).resolve().parents[3] / 'packages/postext-idml/corpus/pictures/lamp.png'
            check(package.read('OEBPS/' + image[3:]) == lamp.read_bytes(), (span, 'source plate'))


def main():
    parser = ArgumentParser()
    for arg in ['hosts', 'direct']:
        parser.add_argument(arg, type=Path)
    for arg in ['before', 'check', 'output', 'bare', 'reading']:
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    wasm, node = [evidence(args.hosts / engine) for engine in ('wasm', 'native')]
    check(wasm == node, 'different original artifacts')
    direct = evidence(args.direct, True)
    if args.bare:
        other = evidence(args.bare, True)
        for span in ('page', 'column'):
            for file, value in direct[span]['sha256'].items():
                check(other[span]['sha256'][file] == value, ('bare', span, file))
        check(other == direct, 'native and bare inspections differ')
    diff = differences(wasm, direct)
    if args.require:
        check(not diff, diff)
        check(args.bare is not None, 'provide the bare module output')
        verify(args.direct)
        for engine in ('wasm', 'native'):
            for span in ('page', 'column'):
                for name in ('ua1.pdf', 'ua2.pdf'):
                    owners(args.hosts / engine / span / name)
    record = dict(input=digest(Path(__file__).with_suffix('.json')), reference=wasm, native=direct, differences=diff)
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('input', 'reference'):
            check(record[field] == old[field], field)
    if args.reading:
        old = json.loads(args.reading.read_text())
        for field in ('input', 'reference', 'differences'):
            check(record[field] == old[field], field)
        for span in ('page', 'column'):
            for field, proof in old['native'][span].items():
                for file, value in proof.items():
                    if not file.endswith(('.idml', '.docx')):
                        check(direct[span][field][file] == value, (span, file, field))
    if args.check:
        old = json.loads(args.check.read_text())
        for field in record:
            check(record[field] == old[field], field)
    if args.output:
        metrics = {}
        runs = [('wasm', args.hosts / 'wasm'), ('native', args.hosts / 'native'), ('direct', args.direct)]
        if args.bare:
            runs.append(('bare', args.bare))
        for name, path in runs:
            run = json.loads((path / 'report.json').read_text())
            check(run['samples'] == 101 and run['warmups'] == 5, (name, 'incomplete timing'))
            metrics[name] = run
        record['metrics'] = metrics
        with args.output.open('x') as out:
            json.dump(record, out, ensure_ascii=False, indent=2)
            out.write('\n')
    print('Compared both original hosts and both native layouts.', diff)


if __name__ == '__main__':
    main()
