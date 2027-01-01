#!/usr/bin/env python3
"""Check the reviewed changes in column balancing, notes and title boxes.

Run review.py first. With --before, compare both retained native streams.
With --against, check the candidate and the earlier named examples without
requiring an old engine. The original 1.x verdicts are left intact.
"""
import argparse
from collections import Counter
import gzip
import hashlib
from itertools import chain
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path


def sibling(name):
    spec = spec_from_file_location("sandbox_" + name, Path(__file__).with_name(name + ".py"))
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


review = sibling("review")
examples = sibling("review_examples")
require = review.require
HISTORY = Path(__file__).resolve().parents[1] / "results/validators/sandbox-examples.json"
BOOKS = {"kokoro.ja", "senales.en", "senales.es"} | {
    "postext-guide." + lang for lang in ("ar", "de", "fr", "ru", "zh-Hans")
}
PAGE_MOVES = {"postext-guide.de/6/html-paged", "postext-guide.de/book/html-paged",
              "postext-guide.fr/9/paginate", "postext-guide.fr/9/unpaginated"}


def text(key, old, new):
    """Where the page break moves, even the line breaks must survive."""
    for group, left, right in zip(review.KINDS, review.passages(old), review.passages(new), strict=True):
        if group == "body" and key in PAGE_MOVES:
            require(left != right and list(chain.from_iterable(left)) == list(chain.from_iterable(right)), f"{key} changed body lines")
        else:
            require(left == right, f"{key} changed {group} text")


def changes(old, new):
    return {k for k in old.keys() | new.keys() if k not in old or k not in new or old[k] != new[k]}


def foot(box):
    return box["y"] + box["height"]


def notes(key, old, new, tally):
    require(changes(old, new) == {"columns", "footnoteAreas"}, f"{key} unexpected note changes")
    areas = [{a["columnIndex"]: a for a in page["footnoteAreas"]} for page in (old, new)]
    require(areas[0].keys() == areas[1].keys(), f"{key} changed note columns")
    for a, b in zip(old["columns"], new["columns"], strict=True):
        n = b["index"]
        if a == b:
            require(n not in areas[0] or areas[0][n] == areas[1][n], f"{key} unpaired rule")
            continue
        require(n in areas[0] and changes(a, b) <= {"blocks", "bbox", "availableHeight"},
                f"{key} changed column {n}")
        if a["bbox"] != b["bbox"]:
            require(changes(a["bbox"], b["bbox"]) == {"height"} and key.endswith("/html-paged")
                    and abs(b["bbox"]["height"] - a["bbox"]["height"] - 26.4) < 1e-6,
                    f"{key} unexpected change in column bounds")
            tally["oneMoreLine"] += 1
        before, after = (area[n] for area in areas)
        require(changes(before, after) <= {"bbox", "rule"} and before["noteIds"] == after["noteIds"], f"{key} replaced notes")
        band, rect = after["bbox"], b["bbox"]
        rule = after["rule"]
        first = next(i for i, block in enumerate(b["blocks"]) if block.get("footnoteNote"))
        top = max([rect["y"]] + [foot(block["bbox"]) for block in b["blocks"][:first]])
        require(top <= band["y"] and abs(band["y"] - (rule["y"] - rule["lineWidthPx"] / 2)) <= 1e-6
                and rule["y"] + rule["lineWidthPx"] / 2 <= b["blocks"][first]["bbox"]["y"],
                f"{key} separator outside column or over text")
        require(foot(band) <= foot(rect) + 1e-6 and all(foot(v["bbox"]) <= foot(rect) + 1e-6
                                                       for v in b["blocks"]), f"{key} note below column")
        tally["separatorsMovedIn" if before["bbox"]["y"] < rect["y"] else "neighbourColumns"] += 1


def headings(key, old, new, tally):
    require(changes(old, new) == {"openerBand"}, f"{key} changed page outside heading")
    a, b = old["openerBand"], new["openerBand"]
    require(changes(a, b) == {"blocks"}, f"{key} changed heading")
    for block, current in zip(a["blocks"], b["blocks"], strict=True):
        if block == current:
            continue
        cut = block.get("truncated", {})
        require(changes(block, current) == {"truncated"} and not current.get("truncated") and
                cut.get("elementId") in ("cover-title", "cover-author", "tp-title", "tp-author"),
                f"{key} changed title content or geometry")
        tally["falseCutsRemoved"] += 1


def columns(key, old, new, tally):
    require(changes(old, new) == {"columns"}, f"{key} changed outside columns")
    for a, b in zip(old["columns"], new["columns"], strict=True):
        if a == b:
            continue
        rect = b["bbox"]
        for v in b["blocks"]:
            box = v["bbox"]
            require(box["y"] + 1e-6 >= rect["y"] and foot(box) <= foot(rect) + 1e-6,
                    f"{key} block {v['contentIndex']} outside column")
        tally["guideColumns"] += 1


def inspect(old, new, tally):
    key = old["key"]
    allowed = {"tree", "blocks"} if key in PAGE_MOVES else {"tree"}
    require(changes(old, new) == allowed, f"{key} unexpected recording change")
    a, b = old["tree"], new["tree"]
    check = notes if key.startswith("senales.") else headings if key.startswith("kokoro.") else columns
    if check == headings:
        # The frozen input includes the two genuine clips in the old
        # contents template. Both must still be flagged in the book.
        retained = b.get("contentWarnings", [])
        cuts = ["cover-title", "cover-author", "tp-title"]
        if key.endswith("/paginate"):
            cuts.append("tp-author")
        expected = ["toc-part-leader", "toc-part-page"] if "/book/" in key else []
        require([w["elementId"] for w in retained] == expected, f"{key} lost contents warning")
        warnings = a["contentWarnings"]
        require([w["elementId"] for w in warnings] == cuts + expected and warnings[len(cuts):] == retained
                and all(v["kind"] == "designTextTruncated" for v in warnings), f"{key} unexpected warnings")
    expected = {"pages", "contentWarnings"} if check == headings else {"pages"}
    require(changes(a, b) == expected, f"{key} changed tree outside pages")
    text(key, a, b)
    for p, q in zip(a["pages"], b["pages"], strict=True):
        if p != q:
            check(key, p, q, tally)
    tally["movedBreaks" if key in PAGE_MOVES else "literal"] += 1


def compare(work, before, run, prior, current, history, books, check):
    require(review.digest(prior) == review.read(history)["currentSHA256"], "Unexpected previous review")
    old, new = prior["editions"], current["editions"]
    changed = changes(old, new)
    require(changed == books, f"Unexpected changes in {changed ^ books}")
    keys, tally = set(), Counter()
    for name in sorted(changed):
        require(old[name]["referenceSHA256"] == new[name]["referenceSHA256"], f"{name} changed 1.x input")
        paths = [work / "out" / v / (name + ".jsonl.gz") for v in (before, run)]
        hashes = [hashlib.sha256(), hashlib.sha256()]
        with gzip.open(paths[0]) as left, gzip.open(paths[1]) as right:
            for a, b in zip(left, right, strict=True):
                hashes[0].update(a)
                hashes[1].update(b)
                if a == b:
                    continue
                x, y = json.loads(a), json.loads(b)
                require("key" in x and x["key"] not in keys, f"{name} changed config or duplicate")
                check(x, y, tally)
                keys.add(x["key"])
        for h, data in zip(hashes, (old, new)):
            require(h.hexdigest() == data[name]["nativeSHA256"], f"Mismatched {name} recording")
    return keys, tally


def audit(work, before, run, prior, current):
    keys, tally = compare(work, before, run, prior, current, HISTORY, BOOKS, inspect)
    require(len(keys) == 30 and PAGE_MOVES <= keys, "Expected the 30 reviewed changes")
    return dict(builds=sorted(keys), checks=dict(tally))


def summary(directory, report):
    history = review.read(HISTORY)
    verified = examples.verify(directory, report)
    for key in ("boxes", "codeSamples", "figures"):
        require(verified.pop(key) == history[key], f"Earlier {key} review changed")
    return dict(previousSHA256=history["currentSHA256"], **verified)


def main(description, summarize, verify):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("work", type=Path)
    parser.add_argument("run")
    parser.add_argument("report", type=Path)
    parser.add_argument("--before", nargs=2, metavar=("RUN", "REPORT"))
    parser.add_argument("--against", type=Path)
    args = parser.parse_args()
    if not (args.before or args.against):
        parser.error("Provide --before or --against")
    data = review.read(args.report)
    result = summarize(args.work / "out" / args.run, data)
    if args.before:
        name, file = args.before
        result["comparison"] = verify(args.work, name, args.run, review.read(Path(file)), data)
    if args.against:
        approved = review.read(args.against)
        if not args.before:
            del approved["comparison"]
        require(result == approved, "The retained review differs")
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(__doc__, summary, audit)
