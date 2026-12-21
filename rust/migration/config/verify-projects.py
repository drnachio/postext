"""Check the ordered key findings on the requested editions in every host."""
from collections import Counter
import json
from itertools import zip_longest
from pathlib import Path
import sys


def rows(file):
    with Path(file).open(encoding="utf-8") as source:
        for line in source:
            yield json.loads(line)


def compare(cases, *paths):
    if len(paths) < 2:
        raise ValueError("supply at least two projections")
    files = set()
    counts = Counter()
    for case, *items in zip_longest(rows(cases), *map(rows, paths)):
        if not case or not all(items):
            raise ValueError("unequal case counts")
        for path, item in zip(paths, items):
            if ("error" in item or (case["file"], case["request"]) != (item["file"], item["request"])
                    or item != items[0]):
                raise ValueError(f"{path} differs on {case}\n{items[0]}\n{item}")
        files.add(case["file"])
        counts["editions"] += 1
        counts["chapters"] += items[0]["chapters"]
        counts["editionsWithWarnings"] += bool(items[0]["fields"])
        counts["unknownConfigKey"] += len(items[0]["fields"])
    if not files:
        raise ValueError("empty project list")
    archives = sum(name.endswith(".postext") for name in files)
    return dict(archives=archives, folders=len(files) - archives, projections=len(paths), **counts)


if __name__ == "__main__":
    print(json.dumps(compare(*sys.argv[1:]), indent=2))
