"""Compare the checkout's compatibility builder with the native engine.

The immutable 1.x samples in `covers.json` are checked by `print_covers.rs`.

`bun reference.ts FOLDER`, then the example `cover_sheets` with the same
folder, then `python3 compare.py FOLDER [KEYS TO SHOW]`.
"""
import base64, collections, io, json, re, sys
from PIL import Image

folder = sys.argv[1]
show = int(sys.argv[2]) if len(sys.argv) > 2 else 3
read = lambda name: {case['key']: case for case in json.load(open(f'{folder}/{name}.json'))}
old, new = read('reference'), read('native')
found = collections.defaultdict(list)


def differ(a, b, path):
    if isinstance(a, (int, float)) and isinstance(b, (int, float)) and not isinstance(a, bool):
        if abs(a - b) > 1e-6:
            yield path, a, b
    elif isinstance(a, dict) and isinstance(b, dict):
        for key in [*a, *(k for k in b if k not in a)]:
            yield from differ(a.get(key), b.get(key), f'{path}.{key}')
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            yield f'{path}.length', a, b
        for x, y in zip(a, b):
            yield from differ(x, y, f'{path}[]')
    elif a != b:
        yield path, a, b


def pixels(data):
    return Image.open(io.BytesIO(base64.b64decode(data))).convert('RGBA')


def drawing(a, b):
    """The text of two drawings, and how far their own pictures are apart."""
    pattern = r'base64,([^"#]+)'
    for x, y in zip(re.findall(pattern, a), re.findall(pattern, b)):
        if x == y:
            continue
        x, y = pixels(x), pixels(y)
        if x.size != y.size:
            yield 'size', x.size, y.size
        else:
            far = max(abs(p - q) for p, q in zip(x.tobytes(), y.tobytes()))
            if far > 1:
                yield 'pixels', far, 0
    a, b = (re.sub(pattern, 'base64,', s) for s in (a, b))
    # The clips of a mirror have other names, in the same order.
    for prefix in ('mclip', 'mc'):
        a, b = (re.sub(rf'\b{prefix}(\d+)', r'clip', s) for s in (a, b))
    if a != b:
        at = next((i for i, (p, q) in enumerate(zip(a, b)) if p != q), min(len(a), len(b)))
        yield 'text', a[max(0, at - 60):at + 60], b[max(0, at - 60):at + 60]


blank = lambda text: re.sub(r'[ \n]+', lambda m: '\n' if '\n' in m[0] else ' ', text)
for key, a in old.items():
    b = new[key]
    if 'error' in b:
        missing = [issue['kind'] for issue in a['issues'] if 'Missing' in issue['kind']]
        if not missing:
            found['error'].append((key, a['issues'], b['error']))
        continue
    if 'page' not in a:
        found['made'].append((key, a['issues'], 'a cover'))
        continue
    a.pop('spine', None)
    for side in (a, b):
        side['markdown'] = blank(side['markdown'])
        for issue in side['issues']:
            issue.pop('sourceStart', None), issue.pop('sourceEnd', None)
    files, own = a.pop('files'), b.pop('files')
    if sorted(files) != sorted(own):
        found['files'].append((key, sorted(files), sorted(own)))
    for name in set(files) & set(own):
        for kind, x, y in drawing(files[name], own[name]):
            found[f'file {kind}'].append((f'{key} {name}', x, y))
    for path, x, y in differ(a, b, ''):
        found[path].append((key, x, y))
cases = {key.split(' ')[0] for rows in found.values() for key, *_ in rows}
print(f'{len(old) - len(cases)} of {len(old)} equal')
for path, rows in sorted(found.items(), key=lambda row: -len(row[1])):
    print(len(rows), path)
    for key, x, y in rows[:show]:
        print('   ', key, '\n      builder', str(x)[:300], '\n      Rust', str(y)[:300])
