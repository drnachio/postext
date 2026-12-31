#!/usr/bin/env python3
"""Verify the reviewed change to the diagnostics of the recorded endpapers.

Run review.py WORK RUN > current.json first. Supply --streams WORK OLD NEW
to audit the actual two retained replays, or --against to verify the current
report against the audit. The original 1.x verdicts and version check stay
in review.py. This comparison never changes a verdict.
"""
import argparse
from collections import Counter
import gzip
import hashlib
from itertools import zip_longest
import json
from pathlib import Path
import re


HISTORY = Path(__file__).resolve().parents[1] / "results/validators/sandbox-review.json"
ARABIC = "alf-layla.ar"
BOOKS = {ARABIC} | {"pepper-carrot." + lang for lang in
                    "ar ca de el en es fr it ja pt-BR ru zh-Hans".split()}
SIDES = {"book/cover-hardcover-endpaper" + side for side in ("Front", "Back")}
EXTRA = {("title", "spine-title"): 5.8, ("volumes", "blurb"): 285.3, ("volumes", "imprint"): 61.3}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, ensure_ascii=False,
                                     separators=(",", ":")).encode()).hexdigest()


def isolate(row, expected):
    """Remove only measured distances and the three additional overlaps.
    The input is a private copy parsed from a single row of the archive.
    """
    tree = row["tree"]
    page, = tree["pages"]
    composed = page["composed"]
    require(re.fullmatch(r"frames-[0-9a-f]{16}", composed.pop("layoutKey")), "Invalid frame key")
    for parent, key, covered, amount in ((tree, "contentWarnings", "frameCovered", "overlapMm2"),
                                         (composed, "log", "covered", "areaMm2")):
        keep, added = [], Counter()
        for notice in parent[key]:
            if notice["kind"] == covered:
                pair = notice["frame"], notice.get("coveredBy", notice.get("cause"))
                if pair in expected:
                    require(notice[amount] == EXTRA[pair], f"Different overlap in {pair}")
                    added[pair] += 1
                    continue
                notice.pop(amount)
            if notice["kind"] == "frameOutsideArea":
                for side in ("left", "right"):
                    notice["sides"].pop(side, None)
            if notice["kind"] in ("frameOutsideArea", "frameCovered"):
                for proposal in notice.get("proposals", []):
                    if proposal["kind"] == "move":
                        for axis in ("dxMm", "dyMm"):
                            proposal.pop(axis, None)
            keep.append(notice)
        require(added == Counter(expected), f"Unexpected {key} additions in {row['key']}")
        parent[key] = keep
    return row


def compare_rows(name, old, new):
    key = old["key"]
    require(name in BOOKS and key in {name + "/" + s for s in SIDES}, f"Unexpected change in {key}")
    require(new["key"] == key, f"Out of order at {key}")
    require(isolate(old, set()) == isolate(new, set(EXTRA) if name == ARABIC else set()),
            f"{key} changed beyond the reviewed frame measurements")
    return key.removeprefix(name + "/")


def audit(work, before, after, prior, current):
    affected = {}
    for name in sorted(BOOKS):
        filename = name + ".jsonl.gz"
        old, new = hashlib.sha256(), hashlib.sha256()
        sides = set()
        with gzip.open(work / "out" / before / filename) as first, gzip.open(work / "out" / after / filename) as second:
            for a, b in zip_longest(first, second):
                require(a and b, f"Different stream length in {name}")
                old.update(a)
                new.update(b)
                if a == b:
                    continue
                side = compare_rows(name, json.loads(a), json.loads(b))
                require(side not in sides, f"Duplicate change in {name}")
                sides.add(side)
        require(sides == SIDES, f"Expected both endpapers in {name}")
        require(old.hexdigest() == prior["editions"][name]["nativeSHA256"], f"Wrong earlier run for {name}")
        require(new.hexdigest() == current["editions"][name]["nativeSHA256"], f"Wrong candidate for {name}")
        affected[name] = new.hexdigest()
    return affected


def summary(prior, current):
    require(set(prior["editions"]) == set(current["editions"]), "Edition list changed")
    for name, old in prior["editions"].items():
        new = current["editions"][name]
        if name not in BOOKS:
            require(old == new, f"Unexpected change in {name}")
            continue
        for field in old.keys() | new.keys():
            if field not in ("nativeSHA256", "comparisonSHA256", "different"):
                require(old.get(field) == new.get(field), f"{name} changed {field}")
        changes = new["different"].copy()
        for side in SIDES - old["different"].keys():
            require(changes.pop(side, None) == ["literal"] * 3, f"Text changed in {name}/{side}")
        require(changes == old["different"], f"Other differences changed in {name}")
    for field in ("builds", "keysSHA256", "knownSHA256", "engine", "versionDifferences", "textFields"):
        require(current[field] == prior[field], f"Changed {field}")
    return dict(previousSHA256=digest(prior), currentSHA256=digest(current),
                sheets=sorted(SIDES), nativeSHA256={n: current["editions"][n]["nativeSHA256"] for n in sorted(BOOKS)},
                raw=current["raw"], excludingVersion=current["excludingVersion"], text=current["text"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--streams", nargs=3, metavar=("WORK", "OLD", "NEW"))
    parser.add_argument("--against", type=Path)
    args = parser.parse_args()
    if not (args.streams or args.against):
        parser.error("Supply the two retained streams or the report of their audit")
    prior = json.loads(HISTORY.read_bytes())
    current = json.loads(args.report.read_bytes())
    result = summary(prior, current)
    if args.streams:
        work, old, new = args.streams
        require(audit(Path(work), old, new, prior, current) == result["nativeSHA256"], "Audit mismatch")
    if args.against:
        require(json.loads(args.against.read_bytes()) == result, "The Sandbox replay differs from the frame review")
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
