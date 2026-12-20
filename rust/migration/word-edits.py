"""Independent Word revision controls. Change visible XML only, while
preserving the embedded Markdown, bookmark names and relationship IDs."""
import copy
import json
import re
import sys
import zipfile
from pathlib import Path

# Story, text in an existing run, replacement, chapter, part.
EDITS = [
    ('body', 'quiet', 'still', 0, 'document'),
    ('marks', 'small', 'silver', 0, 'document'),
    ('marks', 'Visit', 'Explore', 0, 'document'),
    ('marks', 'Dusk', 'Twilight', 0, 'document'),
    ('unicode', 'Café', 'Té', 0, 'document'),
    ('escaping', 'tea', 'coffee', 0, 'document'),
    ('styles', 'sloped', 'oblique', 0, 'document'),
    ('lists', 'Child', 'Nested', 0, 'document'),
    ('notes', 'more', 'much more', 0, 'document'),
    ('notes', 'first', 'earliest', 0, 'footnotes'),
    ('code', 'quoted', 'short', 0, 'document'),
    ('code', 'x + 1', 'x + 2', 0, 'document'),
    ('formula', 'value', 'answer', 0, 'document'),
    ('frontmatter', 'blue', 'green', 0, 'document'),
    ('line', 'natural', 'simple', 0, 'document'),
    ('page', 'Another', 'One more', 0, 'document'),
    ('refs', 'again', 'twice', 0, 'document'),
    ('chips', 'Total', 'Amount', 0, 'document'),
    ('rtl', 'שלום', 'בוקר', 0, 'document'),
    ('japanese', '小さな', '赤い', 0, 'document'),
    ('chapters', 'final', 'last', 1, 'document'),
]


def mutate(source, destination, part, before, after):
    with zipfile.ZipFile(source) as src, zipfile.ZipFile(destination, 'x') as out:
        for info in src.infolist():
            data = src.read(info)
            if info.filename == 'word/' + part + '.xml':
                # Never replace substrings in w:firstLine, style identifiers,
                # bookmarks, property values or the XML namespace declarations.
                pattern = rb'(<w:t(?: [^>]*)?>[^<]*?)' + re.escape(before.encode())
                data, count = re.subn(pattern, lambda m: m[1] + after.encode(), data, count=1)
                assert count == 1, (source.name, before)
            out.writestr(info, data)


def write(source, output, cases):
    output.mkdir()
    with (output / 'cases.ndjson').open('x') as records:
        for i, (name, old, new, chapter, part) in enumerate(EDITS):
            for variant in ('semantic', 'formatted'):
                key = name + '-' + variant
                c = copy.deepcopy(cases[key])
                c['id'] = f'edit-{i:02}-{key}'
                expected = c['expected'] = copy.deepcopy(c['chapters'])
                text = expected[chapter]['markdown']
                assert old in text
                expected[chapter]['markdown'] = text.replace(old, new, 1)
                mutate(source / (key + '.docx'), output / (c['id'] + '.docx'), part, old, new)
                print(json.dumps(c, ensure_ascii=False), file=records)


if __name__ == '__main__':
    a, b, out = map(Path, sys.argv[1:])
    cases = {r['id']: r for r in map(json.loads, (a / 'cases.ndjson').open())}
    out.mkdir()
    write(a, out / 'host', cases)
    write(b, out / 'candidate', cases)
