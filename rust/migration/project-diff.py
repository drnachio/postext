"""Report project reader differences without rewriting a reference."""
from collections import Counter
import json
from itertools import zip_longest
from pathlib import Path
import sys

def rows(path):
    with Path(path).open(encoding="utf-8") as file:
        for line in file:
            item = json.loads(line)
            item.pop("elapsed", None)
            yield item

def differences(a, b, field=""):
    if a == b and isinstance(a, bool) == isinstance(b, bool):
        return
    if isinstance(a, dict) and isinstance(b, dict):
        for key in sorted(a.keys() | b.keys()):
            yield from differences(a.get(key, absent), b.get(key, absent), field + "/" + key)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            yield field + "/length", len(a), len(b)
        for i, (x, y) in enumerate(zip(a, b)):
            yield from differences(x, y, field + "/" + str(i))
    else:
        yield field, a, b

absent = object()
def show(x):
    return "absent" if x is absent else repr(x)[:130]

host, native = sys.argv[1:]
failed = total = chapters = 0
files = set()
counts = Counter()
for h, n in zip_longest(rows(host), rows(native)):
    assert h and n and (h["file"], h["request"]) == (n["file"], n["request"]), "unequal case lists"
    files.add(h["file"])
    total += 1
    chapters += len(h["chapters"])
    diffs = [("/error", absent, n["error"])] if "error" in n else list(differences(h, n))
    if diffs:
        failed += 1
        for key, a, b in diffs:
            if counts[key] < 2:
                print(f"{h['file']} {h['request']} {key} {show(a)} -> {show(b)}")
            counts[key] += 1
print(json.dumps(dict(projects=len(files), editions=total, chapters=chapters, failures=failed,
    fields=counts), ensure_ascii=False))
if not total or failed:
    raise SystemExit(1)
