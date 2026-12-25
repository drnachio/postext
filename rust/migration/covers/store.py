"""Keep a few covers of 1.x as the reference of `tests/print_covers.rs`.

`python3 store.py FOLDER` after `reference.ts FOLDER`. The pictures that a
drawing holds are left out: `compare.py` compares those by their pixels.
"""
import base64, json, os, re, sys

folder = sys.argv[1]
jobs = {job['key']: job for job in json.load(open(f'{folder}/jobs.json'))}
picked, books = [], {}
seen = {}
for case in json.load(open(f'{folder}/reference.json')):
    key = case['key']
    design = key.split('/')[0]
    if not design.startswith('design-') or 'page' not in case:
        continue
    kind = key.split('/')[-1]
    limit = 2 if kind == 'cover' else 1 if design == 'design-plain' else 0
    if seen.get((design, kind), 0) >= limit:
        continue
    seen[design, kind] = seen.get((design, kind), 0) + 1
    job = jobs[key]
    case.pop('spine', None)
    case['files'] = {name: re.sub(r'base64,[^"]+', 'base64,', svg) for name, svg in case['files'].items()}
    picked.append({'book': design, 'version': job['version'], 'pages': job['pages'], 'sheet': job['sheet'], 'cover': case})
    if design not in books:
        read = lambda name: open(os.path.join(job['dir'], name), 'rb').read()
        books[design] = {
            'manifest': json.loads(read('preset.json')),
            'chapter': read('a.md').decode(), 'cover': read('cover.md').decode(),
            'files': {name: base64.b64encode(read(name)).decode() for name in ('wide.png', 'tall.png')
                      if os.path.exists(os.path.join(job['dir'], name))},
        }
path = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'covers.json')
with open(path, 'w') as out:
    json.dump({'books': books, 'cases': picked}, out, ensure_ascii=False, separators=(',', ':'))
    out.write('\n')
print(len(picked), 'covers of', len(books), 'books,', os.path.getsize(path), 'bytes')
