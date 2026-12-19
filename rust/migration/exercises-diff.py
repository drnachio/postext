"""Compare every public, author and grading field without changing expected output."""
import argparse
import collections
import itertools
import json
import math
import sys


def different(a, b, path=""):
    if a == b and type(a) is type(b) and not isinstance(a, (list, dict)):
        return
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(a.keys() | b.keys()):
            p = f"{path}.{k}" if path else k
            if k not in a or k not in b:
                yield p, a.get(k, "<missing>"), b.get(k, "<missing>")
            else:
                yield from different(a[k], b[k], p)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            yield path + ".length", len(a), len(b)
        for k, (x, y) in enumerate(zip(a, b)):
            yield from different(x, y, f"{path}[{k}]")
    elif type(a) in (int, float) and type(b) in (int, float) and math.isclose(a, b, rel_tol=0, abs_tol=1e-6):
        return
    else:
        yield path, a, b


def compare(host, probe, verbose):
    chapters, records, kinds, failed, fields = 0, 0, collections.Counter(), collections.Counter(), collections.Counter()
    for i, (left, right) in enumerate(itertools.zip_longest(host, probe)):
        if left is None or right is None:
            raise ValueError(f"Different file lengths at input {i}")
        row, actual = json.loads(left), json.loads(right)
        label = row.get("name", f"{row.get('file')} {row.get('request')} {row.get('chapter')}")
        expected = {k: row[k] for k in ("exercises", "points", "public")}
        expected["digital"] = row.get("digital", row.get("exerciseDigital"))
        chapters += 1
        records += len(expected["exercises"])
        kinds.update(e["kind"] for e in expected["exercises"])
        for j, (a, b) in enumerate(itertools.zip_longest(expected["exercises"], actual["exercises"])):
            error = next(different(a, b), None)
            if error:
                failed[(a or b)["kind"]] += 1
                if verbose:
                    print(f"{i} {label} #{j} {error[0]} {str(error[1])[:100]!r} -> {str(error[2])[:100]!r}")
        issues = list(different(expected, actual))
        if issues:
            import re
            fields.update({re.sub(r"\[\d+\]", "", p) for p, _, _ in issues})
            if verbose:
                print(f"{i} {label}: {len(issues)} differences, {str(issues[0])[:175]}")
    print(json.dumps({"chapters": chapters, "records": records, "kinds": kinds, "differentRecords": failed,
                      "differentChaptersByField": dict(sorted(fields.items()))}))
    return bool(fields)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host")
    parser.add_argument("probe")
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args()
    with open(args.host, encoding="utf-8") as host, open(args.probe, encoding="utf-8") as probe:
        sys.exit(compare(host, probe, args.verbose))
