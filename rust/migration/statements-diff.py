"""Inspect both resolution and rewritten TeX. Retain every failed input."""
import collections
import itertools
import json
import sys

counts = collections.Counter()
different = collections.Counter()
failed = total = 0
with open(sys.argv[1]) as a, open(sys.argv[2]) as b, open(sys.argv[3], 'w') as log:
    for source, native in itertools.zip_longest(a, b):
        total += 1
        left = json.loads(source) if source else {}
        right = json.loads(native) if native else {}
        for k in ('targets', 'equations', 'callouts'):
            counts[k] += len(left.get(k, []))
        if left == right:
            continue
        failed += 1
        print(json.dumps(dict(row=total, host=left, native=right), ensure_ascii=False), file=log)
        for k in sorted(left.keys() | right.keys()):
            x, y = left.get(k), right.get(k)
            if x == y:
                continue
            different[k] += 1
            if different[k] > 4:
                continue
            if isinstance(x, list) and isinstance(y, list):
                item = next((p for p in itertools.zip_longest(x, y) if p[0] != p[1]), None)
                print(total, k, len(x), len(y), [str(v)[:129] for v in item])
            elif isinstance(x, dict) and isinstance(y, dict):
                key = next(k for k in sorted(x.keys() | y.keys()) if x.get(k) != y.get(k))
                print(total, k, key, str(x.get(key))[:122], str(y.get(key))[:122])
print(total, 'documents', dict(counts), failed, 'different', dict(different))
sys.exit(int(bool(failed) or not total))
