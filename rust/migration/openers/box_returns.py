"""Change only w:t nodes of the original packages, preserving maps and aliases."""
from argparse import ArgumentParser
from io import BytesIO
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from exchange import check, digest
from figure_returns import FILES, resource, rewrite
from word_boxes import CASES, inspect

RUN = re.compile(r'(<w:t\b[^>]*>)([^<]*)(</w:t>)')


def patched(archive, changes, *, mapped=False):
    with ZipFile(BytesIO(archive)) as book:
        body = book.read('word/document.xml').decode()
        original = {p: book.read(p) for p in book.namelist() if p != 'word/document.xml'}
    for old, new in changes:
        # A positioned running title can repeat the heading. Limit
        # that trial to the one run inside its review bookmark.
        matches = [m for m in RUN.finditer(body) if old in m[2]]
        if mapped:
            def owns(m):
                start = body.rfind('<w:bookmarkStart ', 0, m.start())
                return (start >= 0 and 'w:name="_ptx_' in body[start:body.index('>', start)]
                        and '<w:bookmarkEnd ' not in body[start:m.start()])
            matches = [m for m in matches if owns(m)]
        check(len(matches) == 1 and matches[0][2].count(old) == 1, old)
        m = matches[0]
        body = body[:m.start(2)] + m[2].replace(old, new) + body[m.end(2):]
    ET.fromstring(body)
    data = rewrite(archive, body)
    with ZipFile(BytesIO(data)) as book:
        returned = book.read('word/document.xml').decode()
        check(returned == body, 'changed Word part')
        check(all(book.read(p) == b for p, b in original.items()), 'changed another member')
    return data


def trials(case, file, fields):
    md = CASES[case]['markdown']
    yield 'clean', md, [], md, 'clean'
    # Every chapter, including the empty box, has an independent correction.
    passage = [('After', 'Later')]
    if case == 'group':
        passage += [('Last.', 'Final.'), ('river', 'ocean')]
    elif case != 'empty':
        passage.append(('Inside', 'Within'))
        if case == 'figure':
            passage.append(('river', 'ocean'))
        if case == 'list':
            passage.append(('Younger', 'Other'))
        if case == 'headings':
            passage += [('Dawn', 'Light'), ('Dusk', 'Night')]
    expected = md
    for old, new in passage:
        expected = expected.replace(old, new)
    yield 'passage', md, passage, expected, 'applied'
    # Report missing field opportunities in word_boxes.py. A historical
    # fallback printing the entire fence has no independent Word field.
    for i, (role, word, _, at, _) in enumerate(fields):
        if role.startswith('style:'):
            yield f'generated{i}', md, [(word, 'Seaside'), passage[0]], md.replace(*passage[0]), 'generated'
            continue
        def value(raw):
            text = md.encode('utf-16-le')
            return (text[:at[0] * 2] + raw.encode('utf-16-le') + text[at[1] * 2:]).decode('utf-16-le')
        check(value(word) == md, case, word, at)
        # One example uses the same text in the type and title. Only
        # the mapped title is printed, and only that value can change.
        for key, typed, raw, status in [
            ('change', 'North', 'North', 'applied'),
            ('clear', '', '', 'applied'),
            ('brace', 'North}West', word, 'callout-syntax'),
        ]:
            yield key + str(i), md, [(word, typed), passage[0]], value(raw).replace(*passage[0]), status
        if case not in ('title', 'quotes', 'label'):
            continue
        quote = "'" if case == 'quotes' else '"'
        typed = f'His {quote}boat{quote}'
        safe = 'His ‘boat’' if quote == "'" else 'His “boat”'
        yield f'quote{i}', md, [(word, typed), passage[0]], value(safe).replace(*passage[0]), 'applied'
        prefix = 'Local 🦉.\n\n'
        edits = [(word, 'North'), passage[0]]
        yield f'shift{i}', prefix + md, edits, prefix + value('North').replace(*passage[0]), 'applied'
        key = 'label' if role.endswith(':label') else 'title'
        prop = key + '=' + quote + word + quote
        other = "'" if quote == '"' else '"'
        for name, live in [
            ('key', md.replace(prop, 'note=' + quote + word + quote)),
            ('delimiter', md.replace(prop, key + '=' + other + word + other)),
            ('type', re.sub('type="[^"]+"', 'type="another"', md)),
            ('container', md.replace(':::callout', ':::paragraphs')),
        ]:
            check(live != md, name, prop)
            yield name + str(i), live, edits, live.replace(*passage[0]), 'changed-since-export'


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('hosts', type=Path)
    parser.add_argument('direct', type=Path)
    parser.add_argument('dest', type=Path)
    parser.add_argument('--saved', type=Path, help='review the editable files after an office save')
    args = parser.parse_args()
    args.dest.mkdir()
    wanted = {}
    with (args.dest / 'requests').open('x') as out:
        for writer, root in [('host', args.hosts / 'wasm'), ('direct', args.direct)]:
            for case, row in CASES.items():
                for file in FILES:
                    if args.saved and file == 'facsimile.docx':
                        continue
                    path = root / case / file
                    fields = inspect(path)['fields']
                    target = args.saved / f'{writer}-{case}-{file}' if args.saved else path
                    archive = target.read_bytes()
                    if args.saved:
                        with ZipFile(path) as original, ZipFile(target) as saved:
                            def payload(z):
                                return ''.join(ET.fromstring(z.read('customXml/item1.xml')).text.split())
                            check(payload(original) == payload(saved), target, 'changed review map')
                    for key, live, changes, expected, status in trials(case, file, fields):
                        name = '-'.join([writer, case, file[:-5], key])
                        content = patched(archive, changes) if changes else archive
                        (args.dest / (name + '.docx')).write_bytes(content)
                        picture = resource('catalog')
                        picture['placement'] = dict(position=row['position'])
                        chapter = dict(id='body.md', title='', markdown=live, resources=[picture])
                        print(json.dumps(dict(id=name, chapters=[chapter]), ensure_ascii=False), file=out)
                        wanted[name] = dict(archive=digest(content), after=expected, status=status)
    (args.dest / 'wanted.json').write_text(json.dumps(wanted, indent=2, ensure_ascii=False) + '\n')
    print(len(wanted), 'revision inputs')


if __name__ == '__main__':
    main()
