"""Read the actual callout files. Compare copy, structure, origins and story order separately."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import fitz

from exchange import check, digest, name, nodes
from figure_fields import fingerprint, timing
from publication import Reader, rect
from word_tabs import CASES


FILES = ('ua1.pdf', 'fixed.html', 'fixed.epub', 'flow.epub', 'book.idml')
MISSING = {'emoji', 'mark', 'markBold', 'markEmoji', 'markList', 'runEmoji', 'runProof'}


def structure(doc):
    """Follow K order, including direct MCR dictionaries interleaved with children."""
    pages = {p.xref: p.number for p in doc}
    root = doc.xref_get_key(doc.pdf_catalog(), 'StructTreeRoot')
    check(root[0] == 'xref', root)
    seen, order, tags = set(), [], []
    actual = [(page.number, int(label)) for page in doc for label in
              re.findall(rb'/MCID\s+(\d+)', page.read_contents())]

    def visit(i, depth):
        tag = doc.xref_get_key(i, 'Type')[1]
        check(i not in seen and tag in ('/StructTreeRoot', '/StructElem'), i, tag)
        seen.add(i)
        if tag == '/StructElem':
            tags.append((depth, doc.xref_get_key(i, 'S')[1]))
        children = doc.xref_get_key(i, 'K')[1].strip('[]')
        if children == 'null':
            check(tag == '/StructElem' and doc.xref_get_key(i, 'S')[1] == '/Div', i, tag)
            return
        for child in re.finditer(r'<<[^>]*>>|\d+ \d+ R', children):
            value = child.group()
            if value.startswith('<<'):
                page = int(re.search(r'/Pg\s+(\d+)', value)[1])
                if '/Type/OBJR' in value:
                    annotation = int(re.search(r'/Obj\s+(\d+) \d+ R', value)[1])
                    check(page in pages and doc.xref_get_key(i, 'S')[1] == '/Link', value)
                    check(doc.xref_get_key(annotation, 'Subtype')[1] == '/Link', value)
                    check(doc.xref_get_key(annotation, 'StructParent')[0] == 'int', value)
                    check(re.search(rf'\b{annotation} \d+ R', doc.xref_get_key(page, 'Annots')[1]), value)
                    continue
                check('/Type/MCR' in value, value)
                ident = int(re.search(r'/MCID\s+(\d+)', value)[1])
                order.append((pages[page], ident))
            else:
                visit(int(value.split()[0]), depth+1)
        check(not re.sub(r'<<[^>]*>>|\d+ \d+ R', '', children).strip(), children)

    visit(int(root[1].split()[0]), 0)
    check(Counter(actual) == Counter(order) and len(set(order)) == len(order), actual, order)
    return dict(tags=tags, order=order, inPaintOrder=actual == order)


def pdf(path):
    with fitz.open(path) as book:
        props = structure(book)
        props['origins'] = [(p.number, rect(ch['origin'])) for p in book
                            for b in p.get_text('rawdict')['blocks'] for line in b.get('lines', [])
                            for span in line['spans'] for ch in span['chars'] if not ch['c'].isspace()]
        props['pages'] = [rect(p.rect) for p in book]
        props['paint'] = [digest(p.get_pixmap().samples) for p in book]
        return [p.get_text() for p in book], props


def idml(path):
    stories = []
    with ZipFile(path) as book:
        design = ET.fromstring(book.read('designmap.xml'))
        paths = [s.get('src') for s in nodes(design, 'Story') if s.get('src')]
        check([Path(p).stem.removeprefix('Story_') for p in paths] == design.get('StoryList').split(), path)
        for part in paths:
            story = ET.fromstring(book.read(part))
            stories.append(''.join(n.text or '' for n in nodes(story, 'Content')))
    return stories, dict(stories=len(stories))


class Copy(Reader):
    def __init__(self):
        super().__init__()
        self.summary, self.lists = [], 0
        self.in_summary = False

    def handle_starttag(self, tag, attrs):
        super().handle_starttag(tag, attrs)
        if not self.ignored:
            if tag == 'summary':
                self.in_summary = True
            if tag == 'li':
                self.lists += 1

    def handle_endtag(self, tag):
        if tag == 'summary':
            self.in_summary = False
        if tag in ('p', 'div', 'li', 'aside') and not self.ignored:
            self.text.append('\n')
        super().handle_endtag(tag)

    def handle_data(self, data):
        if self.in_summary and not self.ignored and data.strip():
            self.summary.append(data.strip())
        elif not self.ignored and not self.in_summary:
            # Whitespace-only spans carry real spaces in fixed readers.
            self.text.append(data)


def reader(path):
    copy = Copy()
    props = {}
    if path.suffix == '.epub':
        with ZipFile(path) as book:
            opf = ET.fromstring(book.read('OEBPS/content.opf'))
            items = {n.get('id'): n.get('href') for n in nodes(opf, 'item')}
            spine = [items[n.get('idref')] for n in nodes(opf, 'itemref')]
            for part in spine:
                if part.startswith(('text/', 'pages/')):
                    src = book.read('OEBPS/' + part)
                    ET.fromstring(src)
                    copy.feed(src.decode())
            props['fonts'] = sorted(digest(book.read(f)) for f in book.namelist()
                                    if f.endswith(('.ttf', '.otf', '.woff', '.woff2')))
    else:
        copy.feed(path.read_text())
        props['navigationSummary'] = copy.summary
    copy.close()
    check(copy.text and not copy.ignored, path)
    props['listItems'] = copy.lists
    return copy.text, props


def inspect(path):
    read = {'.idml': idml, '.pdf': pdf}.get(path.suffix, reader)
    parts, props = read(path)
    body = ('\n' if path.suffix in ('.pdf', '.idml') else '').join(parts)
    return dict(nonSpace=re.sub(r'\s+', '', body), words=body.split(), parts=parts, **props)


def read(folder, cases=CASES):
    samples, binary = {}, {}
    for file in FILES:
        samples[file], binary[file] = {}, {}
        for case in sorted(cases):
            path = folder / case / file
            samples[file][case] = inspect(path)
            binary[file][case] = digest(path.read_bytes())
    summary = dict(artifacts=fingerprint(binary), projections=fingerprint(samples),
                   outOfOrder=[case for case, r in samples['ua1.pdf'].items() if not r['inPaintOrder']],
                   nul=[case for case, r in samples['ua1.pdf'].items() if '\0' in r['nonSpace']],
                   stories=sum(r['stories'] for r in samples['book.idml'].values()))
    return samples, summary


def compare(host, candidate):
    table = {}
    for file in FILES:
        left, right = host[file], candidate[file]
        diffs = {key: [k for k in left if left[k][key] != right[k][key]] for key in next(iter(left.values()))}
        print(file, {k: len(v) for k, v in diffs.items() if v}, diffs['nonSpace'])
        table[file] = {k: v for k, v in diffs.items() if v}
    return table


def validators(folder, original, samples=CASES, missing=MISSING):
    root = folder.with_name(folder.name + '-validation')
    result = {}
    for flavour, expected in [('ua1', ['7.21.5', '7.21.7', '7.21.8']),
                              ('2u', ['6.2.11.5', '6.2.11.7.2', '6.2.11.8'])]:
        tree = ET.parse(root / (flavour + '.xml'))
        failures, cases = {}, set()
        for job in tree.findall('jobs/job'):
            file = Path(job.findtext('item/name'))
            case = file.parent.name
            check(file.name == 'ua1.pdf' and case not in cases, file)
            cases.add(case)
            check(file.samefile(folder / case / file.name), file)
            report = job.find('validationReport')
            check(report is not None and report.get('jobEndStatus') == 'normal', file)
            clauses = sorted(r.get('clause') for r in report.iter('rule') if r.get('status') == 'failed')
            if report.get('isCompliant') == 'false':
                check(clauses == (expected if original else expected[-1:]), flavour, case, clauses)
                failures[case] = clauses
            else:
                check(report.get('isCompliant') == 'true' and not clauses, file)
        check(cases == set(samples) and set(failures) == missing, flavour, cases, failures)
        result[flavour] = dict(passed=len(cases)-len(failures), failed=failures)
    for case in samples:
        for kind in ('fixed', 'flow'):
            log = (root / f'{case}-{kind}.epub.log').read_text()
            check('No errors or warnings detected.' in log and '0 fatals / 0 errors / 0 warnings' in log, log)
    result['epubcheck'] = 2*len(samples)
    return result


def idml_words(folder, case):
    # The first pre-placement receipt uses raw Content nodes. Also
    # preserve paragraph breaks inside an original, multi-field story.
    text = []
    with ZipFile(folder / case / 'book.idml') as book:
        design = ET.fromstring(book.read('designmap.xml'))
        for story in nodes(design, 'Story'):
            if not story.get('src'):
                continue
            root = ET.fromstring(book.read(story.get('src')))
            for el in root.iter():
                if name(el) == 'Content':
                    text.append(el.text or '')
                elif name(el) == 'Br':
                    text.append('\n')
            text.append('\n')
    return ''.join(text).split()


def verify_reading(roots, host, direct, delta, detached=False):
    pdf = delta['ua1.pdf']
    check(all(r['inPaintOrder'] for r in direct['ua1.pdf'].values()), 'marked content order')
    check(set(pdf.get('tags', [])) <= {'runQuote'}, pdf)
    check(set(pdf.get('order', [])) <= {'joined', 'narrow', 'runWide'}, pdf)
    stop = set() if detached else {'runList'}
    check(set(pdf['nonSpace']) == MISSING | stop, pdf)
    check(set(pdf['origins']) <= MISSING | stop, pdf)
    check(not pdf.get('pages'), pdf)
    for case in MISSING:
        check('\0' in host['ua1.pdf'][case]['nonSpace'] and '\0' not in direct['ua1.pdf'][case]['nonSpace'], case)
    bullets = {'markList', 'runList'}
    for file in ('flow.epub', 'fixed.epub', 'fixed.html'):
        check(set(delta[file].get('nonSpace', [])) <= bullets, file, delta[file])
        for case in bullets:
            a = host[file][case]
            b = direct[file][case]
            if file == 'flow.epub':
                check(a['listItems'] == b['listItems'] == (2 if case == 'runList' else 1), file, case)
            lhs, rhs = [r['nonSpace'].replace('•', '') for r in (a, b)]
            if case in stop:
                lhs = lhs.replace('(Thecoast).Inside.', '(Thecoast)Inside.')
            check(lhs == rhs, (file, case, a, b))
        if file != 'flow.epub':
            check({'considerably', 'Inside.', 'follows.'} <= set(direct[file]['runWide']['words']), file)
    # A paragraph break can be encoded as Br in a story, a Unicode
    # line separator, or a boundary between two physical text frames.
    different = [case for case in sorted(CASES)
                 if idml_words(roots['wasm'], case) != idml_words(roots['direct'], case)]
    check(set(different) == stop, 'IDML words', different)
    check(set(delta['book.idml'].get('nonSpace', [])) == stop, 'IDML order', delta['book.idml'])
    return dict(idmlWords=len(CASES)-len(different), different=different)


def check_changes(folder, output, direct):
    earlier, _ = read(folder)
    for case in CASES:
        for key in ('paint', 'origins', 'parts', 'pages'):
            check(earlier['ua1.pdf'][case][key] == direct['ua1.pdf'][case][key], case, key)
    tabs = {'both', 'first', 'repeat', 'split', 'top', 'bottom', 'joined', 'color', 'cards'}
    changed = {'ua1.pdf': {k for k, row in earlier['ua1.pdf'].items() if not row['inPaintOrder']},
               'flow.epub': tabs | {'tab', 'upper', 'sharp'}, 'book.idml': tabs,
               'fixed.html': {'runWide'}, 'fixed.epub': {'runWide'}}
    for file in FILES:
        found = {c for c in CASES if (folder / c / file).read_bytes() != (output / c / file).read_bytes()}
        check(found == changed[file], file, found)
    print('Changed files', {k: len(v) for k, v in changed.items()})


def main():
    parser = ArgumentParser(description=__doc__)
    for key in ('hosts', 'direct', 'bare'):
        parser.add_argument(key, type=Path)
    for key in ('check', 'output', 'before'):
        parser.add_argument('--' + key, type=Path)
    parser.add_argument('--validated', action='store_true')
    parser.add_argument('--require-reading', action='store_true')
    parser.add_argument('--require-detached', action='store_true')
    parser.add_argument('--previous', type=Path, help='previous Rust writer for the detached paragraph check')
    parser.add_argument('--placed', type=Path)
    args = parser.parse_args()
    roots = dict(wasm=args.hosts / 'wasm', native=args.hosts / 'native', direct=args.direct, bare=args.bare)
    result = dict(inputs=fingerprint(CASES))
    host, result['wasm'] = read(roots['wasm'])
    direct, result['direct'] = read(roots['direct'])
    for h, earlier in [('native', 'wasm'), ('bare', 'direct')]:
        check(read(roots[h])[1] == result[earlier], h, 'pair mismatch')
    for h in ('wasm', 'direct'):
        print(h, 'out of paint order', result[h]['outOfOrder'], 'NUL', result[h]['nul'],
              'stories', result[h]['stories'])
    result['differences'] = compare(host, direct)
    if args.placed:
        check_changes(args.placed, args.direct, direct)
    if args.previous:
        for file in FILES:
            changed = [k for k in CASES if (args.previous / k / file).read_bytes() != (args.direct / k / file).read_bytes()]
            check(changed == ['runList'], file, changed)
    if args.require_reading or args.require_detached:
        result['reading'] = verify_reading(roots, host, direct, result['differences'], args.require_detached)
    if args.validated:
        result['validation'] = {h: validators(roots[h], h == 'wasm') for h in ('wasm', 'direct')}
    if args.before:
        old = json.loads(args.before.read_text())
        for key in ('inputs', 'wasm'):
            check(result[key] == old[key], key, 'reference changed')
    if args.check:
        old = json.loads(args.check.read_text())
        for key in result:
            check(result[key] == old[key], key)
    if args.output:
        result['medians'] = {h: timing(d, CASES, FILES) for h, d in roots.items()}
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2), file=out)


if __name__ == '__main__':
    main()
