"""Compare every CSL field and diagnostic, retaining full unequal records."""
import itertools
import json
import sys

total = records = differences = issues = 0
with open(sys.argv[1]) as a, open(sys.argv[2]) as b, open(sys.argv[3], 'w') as out:
    for source, native in itertools.zip_longest(a, b):
        total += 1
        left = json.loads(source) if source else None
        right = json.loads(native) if native else None
        if left is not None:
            records += len(left['items'])
            issues += len(left['issues'])
        if left == right:
            continue
        differences += 1
        print(json.dumps(dict(row=total, host=left, native=right), ensure_ascii=False), file=out)
        if differences <= 8 and left and right:
            for n, (x, y) in enumerate(itertools.zip_longest(
                    left['items'] + left['issues'], right['items'] + right['issues'])):
                if x != y:
                    changes = {k: ((x or {}).get(k), (y or {}).get(k))
                               for k in sorted((x or {}).keys() | (y or {}).keys())
                               if (x or {}).get(k) != (y or {}).get(k)}
                    print(total, n, str(changes)[:200])
                    break
print(f'{total} inputs, {records} CSL records, {issues} diagnostics, {differences} differences')
sys.exit(int(bool(differences) or not total))
