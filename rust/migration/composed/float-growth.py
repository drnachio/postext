"""Check both sides of each edit. Keep physical source and drawing evidence separate."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median
import sys

from anchor_checks import check, digest, percentiles, read

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "comics"))
from audit import compare


def timed(samples):
    data = {}
    for stat in ("ms", "requests", "bytes"):
        if stat not in next(iter(samples.values())):
            continue
        data[stat] = {}
        for op in next(iter(samples.values()))[stat]:
            rows = []
            for v in samples.values():
                if "host" in v:
                    check(v["count"] == 101 and len(v[stat][op]) == 3, v["key"])
                    rows.append(v[stat][op])
                else:
                    rows.append(percentiles(v[stat][op]))
            data[stat][op] = list(map(median, zip(*rows, strict=True)))
    return data


def evidence(a, b, counts):
    counts["states"] += 1
    counts["hostUnsettled"] += int(not a["converged"])
    counts["nativeUnsettled"] += int(not b["converged"])
    counts["matched"] += int(a == b)
    counts["figures"] += len(a["figures"])
    counts["sheets"] += len(a["pages"])
    counts["columns"] += sum(map(len, a["pages"]))
    counts["strips"] += len(a["strips"])
    counts["textBlocks"] += len(a["body"])
    counts["legends"] += sum(len(f["lines"]) for f in a["figures"])
    for field in ("converged", "body", "pages", "strips", "figures"):
        counts["matched_" + field] += int(a[field] == b[field])
    for field in ("page", "column", "frame", "picture", "source", "lines"):
        one, two = [[f[field] for f in v["figures"]] for v in (a, b)]
        counts["matched_figure_" + field] += int(one == two)
    check(a["figures"], "missing picture")
    check(all(f["picture"][k] > 0 for f in a["figures"] for k in ("width", "height")), "empty art")
    diff = dict(mismatches=0, maxDelta=0, first=[])
    compare(a, b, [], diff)
    counts["unequalFields"] += diff["mismatches"]
    return diff


def run(args):
    def source(host, suffix):
        return read(args.folder / host / ("growth-" + suffix + ".jsonl"))
    cases = source("wasm", "inputs")
    check(cases == source("native", "inputs"), "input matrix")
    if args.chapters:
        expected = {f"sections/{p}/{m}" for p in ("bottom", "auto", "top", "here") for m in ("plain", "safe")}
        check(cases.keys() == expected, "section matrix")
    else:
        check(len(cases) == 91 and "strips/numbers" in cases, "gap matrix")
    hosts = [source(name, "results") for name in ("wasm", "native")]
    direct, bare = map(read, [args.direct, args.bare])
    check(all(v.keys() == cases.keys() for v in [*hosts, direct, bare]), "case keys")
    before, after, counts, differences = {}, {}, Counter(), {}
    for key in cases:
        for host, rows in zip(("wasm", "native"), hosts):
            check(rows[key]["host"] == host, key)
        a, b = hosts[0][key]["control"], direct[key]["control"]
        check(a == hosts[1][key]["control"], (key, "1.x hosts"))
        check(b == bare[key]["control"], (key, "Rust targets"))
        check(len(a) == len(b) == 2, key)
        before[key], after[key] = digest(a), digest(b)
        for state, left, right in zip(("original", "edit"), a, b, strict=True):
            if args.chapters:
                check(len(left["figures"]) == 8, key)
            else:
                check(any(f["id"] == "wide" for f in left["figures"]), key)
            diff = evidence(left, right, counts)
            if diff["mismatches"]:
                differences[key + "/" + state] = diff
    reference = dict(inputs=digest(cases), hosts=digest(before))
    if args.before:
        original = json.loads(args.before.read_text())
        check(reference == original["reference"], "changed 1.x input or geometry")
    print(dict(counts))
    out = dict(reference=reference, native=digest(after), counts=counts, differences=differences)
    if not args.smoke:
        out["medians"] = {name: timed(src) for name, src in
                          zip(("wasm", "node", "direct", "bare"), [*hosts, direct, bare])}
        print(out["medians"])
    if args.output:
        check(not args.smoke, "do not record a smoke run")
        with args.output.open("x", encoding="utf-8") as file:
            json.dump(out, file, ensure_ascii=False, indent=2, allow_nan=False)
            file.write("\n")
    if args.require:
        check(not differences, list(differences)[:8])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("folder", "direct", "bare"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--chapters", action="store_true")
    parser.add_argument("--before", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--smoke", action="store_true")
    run(parser.parse_args())
