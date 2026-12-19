"""Report differences with their original formula and full results. A difference is never a match."""
import collections
import itertools
import json
import sys

counts = collections.Counter()
uses = collections.Counter()
errors = collections.Counter()
with open(sys.argv[1]) as old, open(sys.argv[2]) as new, open(sys.argv[3], "w") as log:
    for x, y in itertools.zip_longest(old, new):
        if not x or not y:
            raise SystemExit("different formula counts")
        a, b = json.loads(x), json.loads(y)
        if any(a[k] != b[k] for k in ("tex", "display", "occurrences")):
            raise SystemExit("different input order")
        n = a["occurrences"]
        original = a["math"]
        issues = []
        if "error" in b:
            errors[b["error"]] += 1
        exact = (b.get("mathml") == original["mathml"] and b.get("labels") == original["labels"]
                 and b.get("unknownMacros") == original["unknownMacros"]
                 and b.get("unsupported") == original["unsupported"] and "error" not in original)
        for check, ok in (
            ("parsed", "error" not in b),
            ("mathml", exact),
            ("nemeth", a["braille"] is not None and b["braille"] == a["braille"]),
            ("direct", b["directNemeth"] and b["braille"] == a["braille"]),
            ("both", exact and a["braille"] is not None and b["braille"] == a["braille"]),
        ):
            if ok:
                counts[check] += 1
                uses[check] += n
            else:
                issues.append(check)
        counts["cases"] += 1
        uses["cases"] += n
        if issues:
            log.write(json.dumps(dict(different=issues, reference=a, native=b), ensure_ascii=False) + "\n")
print("pairs", dict(counts), "uses", dict(uses))
print("parser errors", errors.most_common(9))
if counts["both"] != counts["cases"] or counts["direct"] != counts["cases"]:
    raise SystemExit(1)
