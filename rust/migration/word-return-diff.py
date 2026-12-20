#!/usr/bin/env python3
"""Feed a native probe only the document id and original chapter inputs.
Compare every row to the frozen Word reader without updating the oracle.
"""
import argparse
import json
from pathlib import Path
import sys


def rows(path):
    with path.open(encoding="utf-8") as file:
        for line in file:
            yield json.loads(line)


def inputs(cases):
    for row in cases:
        print(json.dumps({k: row[k] for k in ("id", "chapters") if k in row}, ensure_ascii=False))


def compare(expected, actual, output, visible_only):
    fields = ("title", "author", "blocks", "single", "split", "pictures", "tables", "skipped", "headingNotes")
    if not visible_only:
        fields += ("result",)
    errors = 0
    counts = dict(packages=0, blocks=0, chapters=0, pictures=0, tables=0, reviews=0, changes=0, comments=0)
    times = []
    for old, new in zip(expected, rows(actual), strict=True):
        if old["id"] != new["id"]:
            raise ValueError(f'expected {old["id"]}, got {new["id"]}')
        if "error" in new:
            print(old["id"], new["error"], file=sys.stderr)
            errors += 1
            continue
        for key in fields:
            if old.get(key) != new.get(key):
                errors += 1
                print(old["id"], key, repr(old.get(key))[:400], "vs", repr(new.get(key))[:400], file=sys.stderr)
        if not visible_only and new.get("result") is not None:
            counts["reviews"] += 1
            counts["changes"] += len(new["result"]["edits"])
            counts["comments"] += len(new["result"]["comments"])
        counts["packages"] += 1
        counts["blocks"] += new["blocks"]
        counts["chapters"] += len(new["split"])
        counts["pictures"] += len(new["pictures"])
        counts["tables"] += len(new["tables"])
        times.append(new["times"])
    if not counts["packages"] or errors:
        raise SystemExit(f"{errors} discrepancies, {counts['packages']} packages read")
    print(json.dumps(counts))
    if output:
        data = {"engine": "postext-engine", "times": times}
        with output.open("x", encoding="utf-8") as file:
            print(json.dumps(data, separators=(",", ":")), file=file)
        for t in times:
            if "samples" not in t:
                continue
            def summary(values):
                return "/".join(f"{sorted(values)[p]:.4f}" for p in (50, 95, 99))
            print(t["id"], *map(summary, zip(*t["samples"], strict=True)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("controls", type=Path)
    parser.add_argument("actual", nargs="?", type=Path)
    parser.add_argument("--timings", type=Path)
    parser.add_argument("--visible-only", action="store_true", help="run the pre-review reader comparison")
    args = parser.parse_args()
    cases = rows(args.controls / "cases.ndjson")
    if args.actual:
        compare(cases, args.actual, args.timings, args.visible_only)
    else:
        inputs(cases)
