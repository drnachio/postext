"""Mutate only a visible Word text node. The original source and all
production snapshots, relationships and export maps stay unchanged."""
import io
import json
from pathlib import Path
import re
import sys
from zipfile import ZipFile, ZIP_DEFLATED, ZipInfo

CHANGES = {
    'unchanged': (),
    'title': (('First light', 'New light'),),
    'lead': (('Cape Verde', 'Cabo Verde'),),
    'mark': (('Navigation', 'Orienteering'),),
    'body': (('Study the diagram.', 'Study the map.'),),
    'neighbor': (('Navigation', 'Orienteering'), ('Study the diagram.', 'Study the map.')),
    'together': (('First light', 'New light'), ('Cape Verde', 'São Vicente'), ('Navigation', 'None')),
}


def rewrite(archive, changes):
    if not changes:
        return archive.read_bytes()
    buffer = io.BytesIO()
    with ZipFile(archive) as src, ZipFile(buffer, 'w', compression=ZIP_DEFLATED) as out:
        for name in src.namelist():
            data = src.read(name)
            if name == 'word/document.xml':
                text = data.decode()
                for old, new in changes:
                    text, count = re.subn(r'(<w:t\b[^>]*>)' + re.escape(old) + r'(?=</w:t>)',
                                          lambda m: m[1]+new, text, count=1)
                    if count != 1:
                        return None
                data = text.encode()
            out.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)
    return buffer.getvalue()


def prepare(hosts, direct, folder, preview=False):
    fixture = json.loads(Path(__file__).with_name('publication.json').read_text())
    folder.mkdir()
    with (folder / 'requests').open('x') as out:
        for host, root in (('original', hosts / 'wasm'), ('preview' if preview else 'direct', direct)):
            for span in ('page', 'column'):
                if preview:
                    plate = Path(__file__).with_name('preview') if host == 'preview' else root / span
                    paths = [plate / 'facsimile.docx']
                else:
                    paths = sorted((root / span).glob('*.docx'))
                for path in paths:
                    for key, changes in CHANGES.items():
                        archive = rewrite(path, changes)
                        if archive is None:
                            continue
                        label = '-'.join([host, span, path.stem, key])
                        (folder / (label + '.docx')).write_bytes(archive)
                        print(json.dumps(dict(id=label, chapters=[dict(
                            id='body.md', title='', markdown=fixture['markdown'])])), file=out)


if __name__ == '__main__':
    prepare(*map(Path, sys.argv[1:4]), preview='--preview' in sys.argv[4:])
