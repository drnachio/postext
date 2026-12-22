"""Identify the downstream effect of the fitted size correction on each sheet."""
from collections import Counter
import argparse
import json
from pathlib import Path
from audit import check, digest, read, compare


def records(path, proof, legacy, host):
    inputs = read(path / "illustrated-inputs.jsonl")
    results = read(path / "illustrated-results.jsonl")
    check(len(inputs) == 562 and list(inputs) == list(results), path, "incomplete traces")
    check(all(r["host"] == host for r in results.values()), path, host)
    check(digest(list(inputs.values())) == proof["plates"]["input"], path, "inputs changed")
    controls = {k: v["control"] for k, v in results.items()}
    stamp = digest([(req, controls[k]) for k, req in inputs.items()])
    if legacy:
        check(stamp == proof["plates"]["reference"], path, "original changed")
    return controls, stamp


def marks(page):
    return {b["elementId"]: b for b in page["comic"]["balloons"]}


def count(page):
    balloons = page["comic"]["balloons"]
    check(len(marks(page)) == len(balloons), "duplicate element id")
    return Counter(balloons=len(balloons),
                   lines=sum(len(t["lines"]) for b in balloons for t in b["text"]),
                   overflow=sum(w["kind"] == "comicBalloonOverflow" for w in page["warnings"]),
                   warnings=len(page["warnings"]))


def delta(old, new, sizes):
    check(len(old["requests"]) == len(new["requests"]), "panel count")
    check(len(old["pages"]) == len(new["pages"]), "page count")
    touched = []
    changes = Counter()
    for i, (a, b) in enumerate(zip(old["requests"], new["requests"])):
        check(a["env"] == b["env"] and a["items"] == b["items"], i, "item change")
        if any(u["style"]["fontSizePx"] in sizes for u in a["items"]):
            touched.append(i)
        if a["panel"] != b["panel"]:
            fields = {k for k in a["panel"].keys() | b["panel"].keys()
                      if a["panel"].get(k) != b["panel"].get(k)}
            check(fields <= {"foreign", "foreignTails"}, fields, "changed background")
            changes["downstreamInputs"] += 1
    for a, b in zip(old["pages"], new["pages"]):
        def other(page):
            return {k: v for k, v in page["comic"].items() if k != "balloons"}
        check(other(a) == other(b), "modified page geometry or source")
        before, after = marks(a), marks(b)
        for key in before.keys() | after.keys():
            if key not in before or key not in after:
                changes["removedOrAdded"] += 1
            elif before[key] != after[key]:
                changes["changedBalloons"] += 1
                for field in ("bbox", "text", "shape", "tailTip"):
                    if before[key].get(field) != after[key].get(field):
                        changes[field] += 1
        if a["warnings"] != b["warnings"]:
            changes["changedWarningLists"] += 1
    return touched, changes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("fixed", type=Path)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    proof = json.loads(args.before.read_text())
    sizes = {r["request"]["size"] for r in proof["records"].values() if r["control"]["unmeasured"]}
    old, stamp = records(args.original / "wasm", proof, True, "wasm")
    new, current = records(args.fixed / "wasm", proof, False, "wasm")
    for folder, legacy, expected in ((args.original, True, stamp), (args.fixed, False, current)):
        _, peer = records(folder / "native", proof, legacy, "native")
        check(peer == expected, folder, "hosts differ")
    changed = {}
    total = Counter()
    for k in old:
        seen, changes = delta(old[k], new[k], sizes)
        if seen:
            total["viewsWithFittedSize"] += 1
        if old[k] == new[k]:
            continue
        total.update(changes)
        diff = dict(mismatches=0, maxDelta=0, first=[])
        compare(old[k], new[k], [k], diff)
        changed[k] = dict(inputPanels=seen, changed=changes, comparison=diff,
                          before=digest(old[k]), after=digest(new[k]))
    def counts(rows):
        totals = Counter()
        for r in rows.values():
            for page in r["pages"]:
                totals.update(count(page))
        return totals
    report = dict(views=len(old), differingViews=len(changed), totals=total,
                  before=counts(old), after=counts(new), original=stamp, fixed=current)
    check(all(v["inputPanels"] for v in changed.values()), "unexplained change outside fitted sizes")
    check(current == "6be5cb9dd4d59c50257e26a7d0c9e904bc8fea475c969cc3c05f873b9a18b906", "changed fixed sheet corpus", current)
    print(report)
    if args.output:
        with args.output.open("x") as f:
            json.dump(dict(report, differences=changed), f, indent=2, ensure_ascii=False)
            f.write("\n")


if __name__ == "__main__":
    main()
