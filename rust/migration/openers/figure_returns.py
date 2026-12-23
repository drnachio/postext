"""Replay a visible edit without touching the map, sources or media."""
from argparse import ArgumentParser
from io import BytesIO
import json
from pathlib import Path
import re
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from exchange import check, digest

HERE = Path(__file__).parent
CASES = json.loads((HERE / 'figure-words.json').read_text())
BASE = json.loads((HERE / 'publication.json').read_text())
FILES = ('book.docx', 'manuscript.docx', 'facsimile.docx')
CATALOG = ['Catalog entry.', 'Catalog note.', 'Brass lantern']
# Each change is confined to a run containing a known visible word.
CHANGES = {
    'river': ('caption', 'ocean'),
    'island': ('note', 'coast'),
    'entry': ('caption', 'record'),
    'note': ('note', 'source'),
    'Hillside': ('caption', 'Horizon'),
    'noon': ('note', 'dusk'),
    'shore': ('caption', 'harbour'),
    'later': ('note', 'prior'),
}


def resource(case):
    return {**BASE['resources'][0], 'placement': {'position': CASES[case]['position']},
            'bitmap': {**BASE['resources'][0]['bitmap'], 'height': 64},
            'caption': CATALOG[0], 'note': CATALOG[1]}


def rewrite(archive, body):
    out = BytesIO()
    with ZipFile(BytesIO(archive)) as source, ZipFile(out, 'w') as dest:
        for name in source.namelist():
            content = body.encode() if name == 'word/document.xml' else source.read(name)
            dest.writestr(ZipInfo(name), content, compress_type=ZIP_DEFLATED)
    return out.getvalue()


def changes(data):
    with ZipFile(BytesIO(data)) as archive:
        body = archive.read('word/document.xml').decode()
    yield 'clean', data, {}
    found = {}
    pieces = list(re.finditer(r'<w:t\b[^>]*>([^<]*)</w:t>', body))
    for old, (field, new) in CHANGES.items():
        matches = [(m.start(1) + v.start(), m.start(1) + v.end()) for m in pieces
                   for v in re.finditer(r'\b' + old + r'\b', m[1])]
        for n, (a, b) in enumerate(matches):
            info = dict(old=old, new=new, field=field, occurrence=n, copies=len(matches))
            updated = rewrite(data, body[:a] + new + body[b:])
            yield f'{old}{n}', updated, info
            if old not in found:
                found[old] = (updated, info)
        if len(matches) > 1:
            check(len(matches) == 2, old)
            (a, b), (c, d) = matches
            updated = body[:a] + new + body[b:c] + new + body[d:]
            yield f'{old}both', rewrite(data, updated), dict(info, occurrence='both')
            updated = body[:a] + new + body[b:c] + 'port' + body[d:]
            yield f'{old}split', rewrite(data, updated), dict(info, occurrence='split')
    if 'river' in found:
        yield 'conflict', found['river'][0], dict(found['river'][1], conflict=True)


def prepare(writers, dest):
    dest.mkdir()
    wanted = {}
    with (dest / 'requests').open('x') as out:
        for host, root in writers:
            for case, values in CASES.items():
                for file in FILES:
                    data = (root / case / file).read_bytes()
                    for change, content, info in changes(data):
                        name = '-'.join([host, case, file[:-5], change])
                        check(name not in wanted, name)
                        (dest / (name + '.docx')).write_bytes(content)
                        markdown = values['markdown']
                        if info.get('conflict'):
                            markdown = markdown.replace('river', 'gorge', 1)
                        chapter = dict(id='body.md', title='', markdown=markdown, resources=[resource(case)])
                        print(json.dumps(dict(id=name, chapters=[chapter]), ensure_ascii=False), file=out)
                        wanted[name] = dict(case=case, file=file, writer=host, markdown=markdown,
                                            archive=digest(content), **info)
    (dest / 'changes.json').write_text(json.dumps(wanted, indent=2) + '\n')
    print(len(wanted), 'revision inputs')


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('hosts', type=Path)
    parser.add_argument('direct', type=Path)
    parser.add_argument('dest', type=Path)
    args = parser.parse_args()
    prepare([('original', args.hosts / 'wasm'), ('direct', args.direct)], args.dest)
