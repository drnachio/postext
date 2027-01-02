#!/usr/bin/env python3
"""Check the four reviewed changes since the original 630-chapter run.

    review_changes.py WORK MATCH [--before OLD_WORK OLD_MATCH] [--against REPORT]

Use the directories of review.py check. Adding the two earlier directories
also checks the transition field by field. Neither run is modified.
"""
import argparse
from collections import Counter
import json
import sys
from pathlib import Path

import public
import review
from review import identity, require

HISTORY = Path(__file__).resolve().parents[1] / "results/validators/chapter-review.json"
PADDING = {"clinical-paper-line-edges": 19 / 12, "colour-coded-study-highlights": 21 / 8,
           "prose-without-stacks": 2}


def close(a, b):
    return abs(a - b) < 1e-8


def blocks(tree):
    for page in tree["pages"]:
        for column in page["columns"]:
            yield from column["blocks"]


def highlights(a, b, pad):
    count = Counter()
    for x, y in zip(a.get("highlights", []), b.get("highlights", []), strict=True):
        if x == y:
            continue
        require(x["radiusLeft"] == x["radiusRight"] == 0, "A rounded end changed")
        require(close(x["width"] - y["width"], pad), "Unexpected highlight width")
        if x["x"] == y["x"]:
            count["right"] += 1
        else:
            require(close(x["x"], -pad) and y["x"] == 0, "Unexpected highlight start")
            count["left"] += 1
        x.update(x=y["x"], width=y["width"])
        require(x == y, "Other highlight fields changed")
    return count


def words(row):
    """Compare each span between spaces, including its advance."""
    spans = []
    for run in row["segments"]:
        kind, text, width = run["kind"], run["text"], run["width"]
        require(set(run) == {"kind", "text", "width"}, "Unexpected style in a plain run")
        require(kind in ("text", "space") and (kind == "space") == text.isspace(), "Changed kind")
        if spans and spans[-1][0] == kind:
            spans[-1][1] += text
            spans[-1][2] += width
        else:
            spans.append([kind, text, width])
    return spans


def regroup(a, b):
    for left, right in zip(words(a), words(b), strict=True):
        require(left[:2] == right[:2] and close(left[2], right[2]), "Words or advances changed")
    require(close(a["bbox"]["width"], b["bbox"]["width"]), "Line width changed")
    a["segments"] = b["segments"]
    a["bbox"]["width"] = b["bbox"]["width"]


def revise(key, old, new, matched):
    """Account for each permitted field on a private copy, then compare the entire record."""
    name = key.split("/")[0]
    count = Counter()
    if matched:
        require(key in review.SPEC["chapters"] and "opticalFonts" not in old, key)
        names = new.get("opticalFonts", [])
        require(len(names) == (5 if name == "variable-font-axes" else 1), key)
        require(names == sorted(set(names)) and all(f.partition("@")[0] == "Roboto Flex" for f in names), key)
        old["opticalFonts"] = names
        count["opticalFonts"] = len(names)
    else:
        for left, right in zip(blocks(old), blocks(new), strict=True):
            if left == right:
                continue
            ids = []
            for a, b in zip(left.get("lines", []), right.get("lines", []), strict=True):
                if name == "haiku-and-tanka":
                    for x, y in zip(a["segments"], b["segments"], strict=True):
                        if "ruby" in y:
                            ids.append(y["ruby"]["id"])
                            if x["ruby"]["id"] != ids[-1]:
                                x["ruby"]["id"] = ids[-1]
                                count["rubyIds"] += 1
                elif a != b and name == "thai-declaration-word-breaks":
                    regroup(a, b)
                    count["thaiLines"] += 1
                elif a != b and name in PADDING:
                    count.update(highlights(a, b, PADDING[name]))
            require(ids == sorted(set(ids)), f"{key} repeated or unordered ruby")
    require(old == new and count, f"{key} unreviewed tree changes")
    return dict(count)


def trees(work):
    return (json.loads(row) for row in public.lines(work, "new", public.parts(work)))


def transitions(before, after, matched, inspect=revise):
    observations = {}
    for previous, current in zip(trees(before), trees(after), strict=True):
        key = current["key"]
        require(key == previous["key"], "Compare recordings in the same chapter order")
        if previous == current:
            continue
        observations[key] = inspect(key, previous["tree"], current["tree"], matched)
        require(previous == current, f"{key} changed outside the tree")
    return observations


def supplement(report, historical):
    require(report.keys() == historical.keys(), "Unexpected report fields")
    for field in report.keys() - {"original", "withMatchedFonts", "review"}:
        require(report[field] == historical[field], f"Changed {field}")
    old = historical["review"]
    require(report["review"].keys() == old.keys(), "Different chapter set")
    changes = {}
    for key, row in report["review"].items():
        if old[key] == row:
            continue
        delta = {k: v for k, v in row.items() if old[key].get(k) != v}
        require(row.keys() == old[key].keys() and delta.keys() <= {
            "original", "reviewed", "differences", "differenceSHA256"
        }, f"{key} changed text or pages")
        changes[key] = delta
    return dict(previousSHA256=identity(historical), reviewSHA256=identity(report),
                original=report["original"], withMatchedFonts=report["withMatchedFonts"], changes=changes)


def tree_digest(work, match, changes):
    """Cover full changed records, including fields elided by comparison summaries."""
    selected = {}
    for folder in (work, match):
        for row in trees(folder):
            key = row["key"]
            if key in changes:
                selected[key] = row
    require(selected.keys() == changes.keys(), "Missing tree for reviewed chapter")
    return identity(selected)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("match", type=Path)
    parser.add_argument("--before", type=Path, nargs=2)
    parser.add_argument("--against", type=Path)
    args = parser.parse_args()
    require(args.before or args.against, "Supply the earlier run or the reviewed supplement")
    previous = json.loads(HISTORY.read_text(encoding="utf-8"))
    current = review.check(args)
    result = supplement(current, previous)
    result["changedTreesSHA256"] = tree_digest(args.work, args.match, result["changes"])
    if args.before:
        work, match = args.before
        require(review.check(argparse.Namespace(work=work, match=match)) == previous, "Wrong earlier run")
        seen = transitions(work, args.work, False)
        seen.update(transitions(match, args.match, True))
        require(seen.keys() == result["changes"].keys(), "Changed trees and findings differ")
        for key in sorted(seen):
            print(key, seen[key], file=sys.stderr)
    if args.against:
        require(result == json.loads(args.against.read_text(encoding="utf-8")), "Unreviewed chapter differences")
    print(json.dumps(result, indent=2, sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    main()
