"""Verify the two original hosts and count real uses of advanced heading slots."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inspect(args):
    a, b = args.wasm.read_bytes(), args.native.read_bytes()
    check(a == b, "different inventories from 1.x WASM and the Node add-on")
    rows = [json.loads(line) for line in a.splitlines()]
    check(len({r["key"] for r in rows}) == len(rows) and rows, "duplicate paths")
    check(len({r["faces"] for r in rows}) == 1, "font profile changed")
    counts, drawings, elements = Counter(), Counter(), Counter()
    unresolved, cases = [], {}
    for r in rows:
        key = r["key"]
        check("error" not in r, (key, r.get("error")))
        counts["archives"] += 1
        defs = r["declared"]
        counts["levels"] += defs["levels"]
        counts["styles"] += defs["named"]
        counts["minimumHeights"] += defs["minimum"]
        elements.update(defs["elements"])
        if not (defs["levels"] or defs["named"]):
            continue
        counts["enabled"] += 1
        counts["missingFaces"] += bool(r["missing"])
        used = Counter()
        for i, doc in enumerate(r["chapters"]):
            counts["chapters"] += 1
            counts["sheets"] += doc["sheets"]
            if not doc["settled"]:
                unresolved.append(f"{key}#{i}")
            for band in doc["bands"]:
                if not band["advanced"]:
                    counts["default"] += 1
                    continue
                used["opener" if band["owner"] else "overlay"] += 1
                drawings.update(band["kinds"])
        counts["used"] += bool(used)
        counts["bandsWithAllFacesMeasured"] += 0 if r["missing"] else sum(used.values())
        counts.update(used)
        cases[key] = [used["opener"], used["overlay"], len(r["missing"])]
    result = dict(inputs=rows[0]["faces"], capture=digest(a), counts=counts, elements=elements,
                  placed=drawings, unsettled=unresolved, cases=cases)
    print(dict(counts), dict(drawings), unresolved)
    if args.check:
        check(result == json.loads(args.check.read_text()), "changed archive or observation")
    if args.output:
        with args.output.open("x", encoding="utf-8") as file:
            json.dump(result, file, ensure_ascii=False, indent=2, allow_nan=False)
            file.write("\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("--check", type=Path)
    parser.add_argument("--output", type=Path)
    inspect(parser.parse_args())
