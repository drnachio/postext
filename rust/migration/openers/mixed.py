"""Audit ordinary text, authored headings and visible slots as separate contracts."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

here = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(here / "composed"))
sys.path.insert(0, str(here / "comics"))
from anchor_checks import check, digest, read, timed
from audit import compare


def breakdown(x):
    heads, slots, lines = x["heads"], x["slots"], x["body"]
    return {
        "headingHeights": [h["frame"]["height"] for h in heads],
        "headingLines": [h["lines"] for h in heads],
        "headingSpans": [h["source"] for h in heads],
        "reservations": [(s["page"], s["column"], s["frame"]) for s in slots],
        "artwork": [s["marks"] for s in slots],
        "bodyText": [r["text"] for _, _, _, r in lines],
        "bodySources": [r["source"] for _, _, _, r in lines],
        "bodyPlacement": [(p, c, r["frame"]["x"], r["frame"]["y"]) for p, c, _, r in lines],
        "columnFrames": [c[:3] for c in x["columns"]],
    }


def evidence(x, y, counts):
    check(x.keys() == y.keys(), (list(x), list(y)))
    counts["states"] += 1
    counts["exact"] += int(x == y)
    counts["ordinaryPages"] += sum(not p[2] for p in x["pages"])
    for k in ("body", "heads", "slots", "columns", "pages"):
        counts[k] += len(x[k])
    for s in x["slots"]:
        counts["advanced" if s["advanced"] else "synthesized"] += 1
        counts["opener" if s["owner"] else "overlay"] += 1
        for m in s["marks"]:
            counts[m["kind"]] += 1
    a, b = breakdown(x), breakdown(y)
    for k in a:
        counts["equal_" + k] += int(a[k] == b[k])
    details = {}
    for k in x:
        ok = x[k] == y[k]
        counts["equal_" + k] += int(ok)
        if ok:
            continue
        d = dict(mismatches=0, maxDelta=0, first=[])
        compare(x[k], y[k], [k], d)
        check(d["mismatches"], k)
        d["first"] = d["first"][0]
        if len(x[k]) != len(y[k]):
            d["lengths"] = [len(x[k]), len(y[k])]
        details[k] = d
    return details


def run(args):
    def source(host, suffix):
        return read(args.folder / host / ("mixed-" + suffix + ".jsonl"))
    cases = source("wasm", "inputs")
    check(cases == source("native", "inputs"), "inputs")
    guides = [k for k in cases if k.endswith("/postext-guide.postext#10")]
    if args.principal:
        check(len(cases) == 60 and all(k.startswith("principal/") for k in cases), "ordinary page columns")
    elif args.recover:
        check(len(cases) == 56 and all(k.startswith("recover/") for k in cases), "recovery suite")
    elif args.trims:
        check(len(cases) == 75 and all(k.startswith("trim/") for k in cases), "page presets")
    elif args.breaks:
        check(len(cases) == 80 and all(k.startswith("breaks/") for k in cases), "consecutive title breaks")
    elif args.short:
        check(len(cases) == 100 and all(k.startswith("short/") for k in cases), "short columns")
    elif args.middle:
        check(len(cases) == 192 and all(k.startswith("middle/") for k in cases), "page-wide headings later on a sheet")
    elif args.grids:
        check(len(cases) == 432 and all(k.startswith("grids/") for k in cases), "per-style grid rules")
    elif args.inside:
        check(len(cases) == 192 and all(k.startswith("inside/") for k in cases), "spaces inside insets")
    elif args.space:
        check(len(cases) == 128 and all(k.startswith("space/") for k in cases), "explicit spaces")
    elif args.runs or args.panels:
        group = "runs" if args.runs else "panels"
        check(len(cases) == 192 and all(k.startswith(group + "/") for k in cases), group)
    elif args.keepers:
        check(len(cases) == 144 and all(k.startswith("keepers/") for k in cases), "heading keeps and earlier floats")
    elif args.titles:
        check(len(cases) == 88 and all(k.startswith("titles/") for k in cases), "authored heading text")
    elif args.labels:
        check(len(cases) == 82 and all(k.startswith("labels/") for k in cases), "heading labels")
    elif args.limits:
        check(len(cases) == 32 and all(k.startswith("limits/") for k in cases), "heading limits")
    elif args.projects:
        check(len(cases) == 71 and len({k.rsplit("#", 1)[0] for k in cases}) == 61,
              "complete isolated archives")
    elif args.design:
        check(len(cases) == 42 and all(k.startswith("slot/") for k in cases), "design suite")
    else:
        check(len(cases) == 19 and len(guides) == 2, "mixed suite")
        check(sum(k.startswith("tail/") for k in cases) == 6, "derived mixed cases")
    hosts = [source(name, "results") for name in ("wasm", "native")]
    direct, bare = map(read, [args.direct, args.bare])
    check(all(list(s) == list(cases) for s in [*hosts, direct, bare]), "case order")
    before, after, counts, changes = {}, {}, Counter(), {}
    for k, row in cases.items():
        check(len(row["markdown"].encode("utf-16-le")[:2 * row["at"]].decode("utf-16-le").encode())
              == row["inspectMixed"]["start"], (k, "UTF-8 offset"))
        for name, result in zip(("wasm", "native"), hosts):
            check(result[k]["host"] == name, k)
        a, b = hosts[0][k]["control"], direct[k]["control"]
        check(a == hosts[1][k]["control"], (k, "original hosts"))
        check(b == bare[k]["control"], (k, "direct targets"))
        check(len(a) == len(b) == 2, k)
        if args.principal:
            other = k.replace("/0/", "/1/")
            check(a == hosts[0][other]["control"], (k, "1.x opt-out changed a document without fences"))
            if args.capacity:
                check(b == direct[other]["control"], (k, "native opt-out changed a document without fences"))
                if k.split("/")[1] in ("single", "double", "three"):
                    check(a == b, (k, "ordinary page columns changed"))
        before[k], after[k] = digest(a), digest(b)
        for i, (x, y) in enumerate(zip(a, b)):
            details = evidence(x, y, counts)
            if details:
                changes[f"{k}/{i}"] = details
    reference = dict(inputs=digest(cases), control=digest(before))
    if args.before:
        old = json.loads(args.before.read_text())
        check(reference == old["reference"], "changed 1.x input or geometry")
    print(dict(counts))
    out = dict(reference=reference, native=digest(after), counts=counts, differences=changes)
    if not args.smoke:
        groups = dict(all=list(cases))
        if guides:
            groups["guide"] = guides
        out["medians"] = {}
        for tag, keys in groups.items():
            summary = {name: timed({k: records[k] for k in keys}) for name, records in
                       zip(("wasm", "node", "direct", "bare"), [*hosts, direct, bare])}
            print(tag, summary)
            out["medians"][tag] = summary
    if args.output:
        check(not args.smoke, "do not record a smoke run")
        with args.output.open("x", encoding="utf-8") as file:
            json.dump(out, file, ensure_ascii=False, indent=2, allow_nan=False)
            file.write("\n")
    if args.check:
        old = json.loads(args.check.read_text())
        for field in ("reference", "native", "counts", "differences"):
            check(old[field] == out[field], field)
    if args.require:
        check(not changes, list(changes)[:6])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("folder", "direct", "bare"):
        parser.add_argument(name, type=Path)
    for name in ("before", "output", "check"):
        parser.add_argument("--" + name, type=Path)
    for name in ("design", "recover", "projects", "limits", "trims", "breaks", "short", "middle", "keepers", "runs", "panels", "grids", "inside", "space", "titles", "labels", "principal", "capacity", "require", "smoke"):
        parser.add_argument("--" + name, action="store_true")
    args = parser.parse_args()
    if args.capacity and not args.principal:
        parser.error('--capacity requires --principal')
    run(args)
