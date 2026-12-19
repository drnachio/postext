"""Compare decisions before pagination. Expose all differences, including
the ones caused by later justification or balancing in the full host.
"""
import json
import sys
import itertools
from collections import Counter

names = ['text', 'sourceStart', 'sourceEnd', 'offset', 'advance', 'leading', 'hyphenated', 'spaceRatio']
failed = 0
for h, r in zip(open(sys.argv[1]), open(sys.argv[2]), strict=True):
    host, direct = json.loads(h), json.loads(r)
    assert host['id'] == direct['id']
    reference = host['reference']
    cols = {tuple(b[:2]): b[4] for b in reference['content']}
    expected = []
    for line, spacing in zip(reference['lines'], reference['spacing'], strict=True):
        page, col, text, start, end, x, y, width, height, baseline, hyphen = line
        if col:
            x -= cols[page, col] - cols.get((page, 0), cols[page, col])
        expected.append([text, start, end, x, width, height, hyphen, spacing[0]])
    counts = Counter()
    for i, (a, b) in enumerate(itertools.zip_longest(expected, direct['lines'])):
        if a == b:
            continue
        if a is None or b is None:
            counts['missing'] += 1
        else:
            counts.update(k for k, x, y in zip(names, a, b, strict=True) if x != y)
        print(json.dumps(dict(id=host['id'], line=i, expected=a, native=b), ensure_ascii=False))
    if counts:
        failed += 1
        print(host['id'], len(expected), len(direct['lines']), dict(counts), file=sys.stderr)
print(f"{failed} differing documents", file=sys.stderr)
sys.exit(bool(failed))
