#!/usr/bin/env python3
"""Compare two native frame runs with the same saved 1.x trees.

Run with three document_tree JSONL streams in input order. Write a row per
changed input to stdout and the totals to stderr. Keep the ordinal as well
as the name because separate batches can reuse local case names.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys
import unicodedata

import public


def text(lines):
    # Reflow can add line ends, discretionary hyphens and zero-width breaks.
    return re.sub(r"[\s\u200b\u00ad‐‑-]", "", unicodedata.normalize("NFC", "".join(lines)))


def parts(tree):
    body, titles, resources, frames = [], [], Counter(), []
    for page in tree["pages"]:
        frames.extend((page.get("composed") or {}).get("frames", []))
        blocks = [b for column in page["columns"] for b in column["blocks"]]
        for block in blocks + page.get("floats", []):
            if item := block.get("resourceBlock"):
                resources[item["resource"]["id"]] += 1
            body.extend(line["text"] for line in block.get("lines", []))
            for child in block.get("designOverlay", {}).get("blocks", []):
                if child.get("attr") == "title":
                    titles.extend(line["text"] for line in child.get("lines", []))
    ids = {frame["id"] for frame in frames}
    broken = sum(1 for frame in frames for field in ("continuedFrom", "continuesTo")
                 if (other := frame.get(field)) and (other == frame["id"] or other not in ids))
    return dict(pages=len(tree["pages"]), body=text(body), titles=text(titles), resources=resources,
                overflow=sum(frame.get("overflowPx", 0) for frame in frames), broken=broken)


def inspect(a, b):
    flags = []
    if a["pages"] != b["pages"]:
        flags.append("more pages" if a["pages"] < b["pages"] else "fewer pages")
    if abs(a["overflow"] - b["overflow"]) > .01:
        flags.append("more overflow" if a["overflow"] < b["overflow"] else "less overflow")
    if a["body"] != b["body"]:
        flags.append("order" if Counter(a["body"]) == Counter(b["body"]) else "body")
    if a["resources"] != b["resources"]:
        flags.append("resources")
    if Counter(a["titles"]) != Counter(b["titles"]):
        flags.append("titles")
    if b["broken"]:
        flags.append("links")
    return flags


def compare(reference, before, after, out):
    counts, decisions, flags = Counter(), Counter(), Counter()
    for index, (ref, left, right) in enumerate(zip(reference, before, after, strict=True)):
        counts["cases"] += 1
        old, control = json.loads(left), json.loads(ref)
        new = old if left == right else json.loads(right)
        key = old["key"]
        # The recordings use {} when no control exists at this ordinal.
        if key != new["key"] or (control and key != control.get("key")):
            raise ValueError(f"case {index} out of order: {key}, {new['key']}, {control.get('key')}")
        if left == right:
            continue
        if old.get("tree") is None or new.get("tree") is None:
            raise ValueError(f"missing native layout for changed case {index} ({key})")
        counts["changed"] += 1
        a, b = parts(old["tree"]), parts(new["tree"])
        counts["charactersBefore"] += len(a["body"])
        counts["resourcesBefore"] += a["resources"].total()
        checks = inspect(a, b)
        flags.update(checks)
        first = []
        if control.get("tree") is None:
            start = end = "no-control"
        else:
            _, start, _ = public.verdict((key, ref, left))
            _, end, found = public.verdict((key, ref, right))
            first = found[:1]
        decisions[f"{start} -> {end}"] += 1
        row = dict(index=index, key=key, before=start, after=end, inspect=checks,
                   pages=[a["pages"], b["pages"]], overflow=[a["overflow"], b["overflow"]],
                   firstDifference=first)
        print(json.dumps(row, ensure_ascii=False), file=out)
    if not counts:
        raise ValueError("empty input")
    return dict(counts=counts, transitions=decisions, inspect=flags)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("reference", "before", "after"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    with args.reference.open("rb") as ref, args.before.open("rb") as a, args.after.open("rb") as b:
        result = compare(ref, a, b, sys.stdout)
    print(json.dumps(result, sort_keys=True), file=sys.stderr)


if __name__ == "__main__":
    main()
