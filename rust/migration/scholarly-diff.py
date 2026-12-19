"""Verify the complete record, including binary package and sidecar bytes."""
from collections import Counter
import itertools
import json
import sys

counts = Counter()
different = Counter()
cases = failed = 0
with open(sys.argv[1]) as source, open(sys.argv[2]) as output, open(sys.argv[3], "w") as log:
    for case, (before, after) in enumerate(itertools.zip_longest(source, output), start=1):
        cases += 1
        left = json.loads(before) if before else {}
        right = json.loads(after) if after else {}
        counts[left.get("format", "extra")] += 1
        counts["warnings"] += len(left.get("warnings", []))
        counts["assets"] += len(left.get("assets", []))
        counts["packages"] += len(left.get("packages", {}))
        counts["crossref"] += int(bool(left.get("crossref")))
        if left == right:
            continue
        failed += 1
        fields = sorted(k for k in set(left) | set(right) if k not in left or k not in right or left[k] != right[k])
        different.update(fields)
        print(json.dumps({"case": case, "fields": fields, "expected": left, "actual": right},
                         ensure_ascii=False), file=log)
print(cases, "records", dict(counts), failed, "different", dict(different))
sys.exit(int(bool(failed) or not cases))
