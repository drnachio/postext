"""Independent PDF observations using Poppler. Preserve every difference.
Run with two publication directories produced from the same cases.ndjson.
The comparison never writes to the input directories.
"""
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET


def run(cmd, *args):
    return subprocess.run([cmd, *args], check=True, capture_output=True,
                          text=True, timeout=180).stdout


def structure(path, object_ids):
    # Object numbers are local to the file. Keep nesting, ordering, sharing
    # and multiplicity, assigning an ordinal by first occurrence in this tree.
    ids = {}

    def reference(match):
        key = match.group(1)
        return 'Object @' + str(ids.setdefault(key, len(ids)))

    for s in run('pdfinfo', '-struct', path).splitlines():
        if s.strip():
            yield s.rstrip() if object_ids else re.sub(r'\bObject (\d+ \d+)$', reference, s.rstrip())


def inspect(path, object_ids=False):
    out = {}
    for line in run('pdfinfo', path).splitlines():
        field, _, value = line.partition(':')
        if field in ('Tagged', 'Form', 'Pages', 'Page size', 'PDF version', 'Encrypted'):
            out[field] = value.strip()
    out['web'] = [r.split(maxsplit=2)[2] for r in run('pdfinfo', '-url', path).splitlines()[1:] if r.strip()]
    out['files'] = sorted(r.partition(': ')[2] for r in run('pdfdetach', '-list', path).splitlines()[1:])
    out['structure'] = list(structure(path, object_ids))
    out['text'] = ' '.join(run('pdftotext', '-raw', path, '-').split())
    out['words'] = []
    b = ET.fromstring(run('pdftotext', '-bbox', path, '-'))
    for i, page in enumerate(b.findall('.//{*}page')):
        for w in page.findall('{*}word'):
            out['words'].append([i, w.text] + [round(float(w.get(k)), 3) for k in ('xMin', 'yMin', 'xMax', 'yMax')])
    out['metadata'] = {}
    m = run('pdfinfo', '-meta', path).strip()
    if m:
        for node in ET.fromstring(m).findall('.//{*}Description'):
            for field in node:
                if field.tag.split('}')[-1] in ('schemas', 'DocumentID', 'InstanceID', 'Producer', 'CreatorTool'):
                    continue
                out['metadata'][field.tag] = [s.strip() for s in field.itertext() if s.strip()]
    return out


if __name__ == '__main__':
    a, b = map(Path, sys.argv[1:3])
    raw = '--object-ids' in sys.argv[3:]
    cases = list(map(json.loads, (a / 'cases.ndjson').open()))
    if not cases:
        raise SystemExit('Empty control')
    differences = Counter()
    for c in cases:
        name = c['id'] + '.pdf'
        left, right = inspect(a / name, raw), inspect(b / name, raw)
        for k, expected in left.items():
            if expected != right[k]:
                print(json.dumps(dict(id=c['id'], field=k, expected=expected, native=right[k]), ensure_ascii=False))
                differences[k] += 1
    print(json.dumps(dict(cases=len(cases), differences=differences)), file=sys.stderr)
    sys.exit(bool(differences))
