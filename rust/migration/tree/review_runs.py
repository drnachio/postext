#!/usr/bin/env python3
"""Check formula ink and Korean word shaping since chapter-changes.json.

    review_runs.py WORK MATCH [--before OLD_WORK OLD_MATCH] [--against APPROVED.json]

Use --before to compare all raw fields with the previous native build.
Without those directories --against checks the complete review, the
previously affected trees, and all four newly affected trees.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

import review
import review_changes as earlier
from review import identity, require

HISTORY = earlier.HISTORY.with_name("chapter-changes.json")
KOREAN = "korean-essay-word-breaks"
MATHS = "course-notes-accessible-maths"
EXPECTED = {f"{name}/{lang}/{name}.postext#0": counts
            for lang in ("en", "es")
            for name, counts in ((KOREAN, {"lines": 4}),
                                 (MATHS, {"display": 7, "inline": 57, "caption": 4}))}


def drawings(block):
    if "mathRender" in block:
        yield "display", block["mathRender"]
    for kind, lines in (("inline", block.get("lines", [])),
                        ("caption", block.get("resourceBlock", {}).get("captionLines", []))):
        for row in lines:
            for run in row.get("segments", []):
                if "mathRender" in run:
                    yield kind, run["mathRender"]


def inspect(key, old, new, matched):
    """Account for each permitted edit, then require equality of the entire records."""
    require(not matched and key in EXPECTED, f"Unexpected changes in {key}")
    count = Counter()
    for a, b in zip(earlier.blocks(old), earlier.blocks(new), strict=True):
        if a == b:
            continue
        if key.startswith(MATHS + "/"):
            for (kind, x), (other, y) in zip(drawings(a), drawings(b), strict=True):
                if x == y:
                    continue
                require(kind == other and x["svg"].startswith("<svg "), f"{key} changed formula kind")
                x["svg"] = x["svg"].replace("<svg ", '<svg color="#1d2130" ', 1)
                require(x == y, f"{key} changed formula content or metrics")
                count[kind] += 1
        else:
            for left, right in zip(a["lines"], b["lines"], strict=True):
                if left == right:
                    continue
                earlier.regroup(left, right)
                if "justifiedSpaceRatio" in left:
                    field = "justifiedSpaceRatio"
                    require(abs(left[field] - right[field]) < 1e-12, f"{key} changed justification")
                    left[field] = right[field]
                count["lines"] += 1
    require(old == new and count == EXPECTED[key], f"{key} unreviewed changes {count}")
    return dict(count)


def check(args):
    previous = json.loads(HISTORY.read_text(encoding="utf-8"))
    report = review.check(args)
    require(earlier.tree_digest(args.work, args.match, previous["changes"]) == previous["changedTreesSHA256"],
            "A previously reviewed chapter changed again")
    result = dict(previousSHA256=previous["reviewSHA256"], reviewSHA256=identity(report),
                  original=report["original"], withMatchedFonts=report["withMatchedFonts"],
                  changedTreesSHA256=earlier.tree_digest(args.work, args.match, EXPECTED), changes=EXPECTED)
    if args.before:
        work, match = args.before
        before = review.check(argparse.Namespace(work=work, match=match))
        require(identity(before) == previous["reviewSHA256"], "Wrong previous recording")
        delta = earlier.supplement(report, before)
        require(set(delta["changes"]) == {k for k in EXPECTED if k.startswith(KOREAN + "/")}
                and all(set(row) == {"differenceSHA256"} for row in delta["changes"].values()),
                "Changed verdict, text, page or finding count")
        seen = earlier.transitions(work, args.work, False, inspect)
        require(not earlier.transitions(match, args.match, True, inspect), "Changed matched recording")
        require(seen == EXPECTED, f"Unexpected changed chapters {seen.keys() ^ EXPECTED.keys()}")
        for key in sorted(seen):
            print(key, seen[key], file=sys.stderr)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("match", type=Path)
    parser.add_argument("--before", type=Path, nargs=2)
    parser.add_argument("--against", type=Path)
    options = parser.parse_args()
    require(options.before or options.against, "Supply the earlier run or the reviewed record")
    result = check(options)
    if options.against:
        require(result == json.loads(options.against.read_text(encoding="utf-8")), "Unreviewed chapter differences")
    print(json.dumps(result, indent=2, sort_keys=True, ensure_ascii=False))
