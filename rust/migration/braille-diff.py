"""Compare every cell, metadata field, warning, BRF and PEF byte."""
import collections
import itertools
import json
import sys

failures = collections.Counter()
shown = set()
words = books = 0
with open(sys.argv[1]) as reference, open(sys.argv[2]) as trial:
    for old, new in itertools.zip_longest(reference, trial):
        if not old or not new:
            raise SystemExit("different record counts")
        case = json.loads(old)
        actual = json.loads(new)
        if case["test"] == "word":
            words += 1
            if actual != case["cells"]:
                failures["word"] += 1
                if failures["word"] < 6:
                    print(case["code"], case["pieces"], "expected", case["cells"], "found", actual)
            continue
        books += 1
        expected = case["result"]
        if actual == expected:
            continue
        name = case["key"]
        failures[name] += 1
        if name in shown:
            continue
        shown.add(name)
        fields = [k for k in expected if expected[k] != actual.get(k)]
        print(name, fields, case["options"].get("braille"))
        field = fields[0]
        a, b = str(expected[field]), str(actual.get(field))
        first = next((i for i, (x, y) in enumerate(itertools.zip_longest(a, b)) if x != y), 0)
        print("  at", first, "expected", repr(a[max(0, first - 12):first + 50]), "found", repr(b[max(0, first - 12):first + 50]))
print(words, "translations,", books, "books,", sum(failures.values()), "different", dict(failures))
if failures:
    raise SystemExit(1)
