"""Pin independent 1.x output and compare the ordered native slot text."""
from argparse import ArgumentParser
import hashlib
import json
from math import ceil, isfinite
from pathlib import Path
import re
from statistics import median


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def digest(value):
    data = json.dumps(value, separators=(",", ":"), ensure_ascii=False).encode()
    return hashlib.sha256(data).hexdigest()


def samples(values):
    require(len(values) == 11 and all(isfinite(x) and x >= 0 for x in values), values)
    data = sorted(values)
    return [data[ceil(len(values) * p / 100) - 1] for p in (50, 95, 99)]


def main():
    parser = ArgumentParser()
    parser.add_argument("inputs", type=Path)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--prior", type=Path)
    parser.add_argument("--original", nargs=2, type=Path, metavar=("WASM", "ADDON"),
                        help="also prove the exact first-page change from the original builders")
    parser.add_argument("--require", action="store_true")
    args = parser.parse_args()
    inputs, wasm, addon, rust = [json.loads(p.read_bytes()) for p in (args.inputs, args.wasm, args.addon, args.rust)]
    require(wasm["engine"] == "wasm" and addon["engine"] == "native", "wrong 1.x modules")
    require(wasm["input"] == addon["input"] == digest(inputs), "unmatched Markdown or config")
    names = [row["key"] for row in inputs]
    require(len(set(names)) == len(names) == 39, "case ids")
    for result in (wasm, addon, rust):
        require((result["samples"], result["warmups"]) == (11, 2), "timing protocol")
        require([r["key"] for r in result["rows"]] == names, "input order")
    controls = [r["pages"] for r in wasm["rows"]]
    require(controls == [r["pages"] for r in addon["rows"]], "1.x disagreement")
    pinned = dict(input=digest(inputs), controls=digest(controls))
    baseline = pinned
    changes = []
    if args.original:
        require(args.prior, "supply the checked-in before report with --original")
        for path, current in zip(args.original, (wasm, addon)):
            original = json.loads(path.read_bytes())
            for key in ("engine", "input", "samples", "warmups"):
                require(original[key] == current[key], (path, key))
            require([r["key"] for r in original["rows"]] == names, "original order")
            earlier = [r["pages"] for r in original["rows"]]
            baseline = dict(input=pinned["input"], controls=digest(earlier))
            require(baseline == json.loads(args.prior.read_bytes())["pinned"], "original capture changed")
        for name, old, new in zip(names, earlier, controls):
            require(len(old) == len(new), (name, "builder pagination"))
            for i, (a, b) in enumerate(zip(old, new)):
                if a != b:
                    require(a[:2] == b[:2] and a[3:] == b[3:], (name, i, "other fields"))
                    changes.append(dict(key=name, page=i, headerBefore=a[2], headerNow=b[2]))
        require(changes == [dict(key="legacy-key", page=0, headerBefore=["R 1"], headerNow=[])],
                ("unexpected builder change", changes))
    if args.prior:
        before = json.loads(args.prior.read_bytes())
        require(before["pinned"] == baseline, "changed 1.x controls")
    labels = ["role", "folio", "header", "footer"]
    differences = []
    matches = {k: 0 for k in labels}
    equal = count = printed = visible = 0
    metrics = []
    for a, b, row in zip(wasm["rows"], addon["rows"], rust["rows"]):
        name = row["key"]
        require(len(a["pages"]) == len(row["pages"]), (name, "page count"))
        require(row["lines"] == sum(len(p[2]) + len(p[3]) for p in row["pages"]), (name, "display list"))
        for index, (original, current) in enumerate(zip(a["pages"], row["pages"])):
            require(len(current) == len(original) == 4, name)
            equal += original == current
            count += 1
            printed += len(original[2]) + len(original[3])
            visible += len(current[2]) + len(current[3])
            diff = []
            for field, p, q in zip(labels, original, current):
                if p == q:
                    matches[field] += 1
                else:
                    diff.append(field)
            if diff:
                differences.append(dict(key=name, page=index, fields=diff, host=original, rust=current))
        compact = dict(key=name, wasm=a["compose"], addon=b["compose"], visible=row["lines"])
        for metric in ("ms", "requests", "bytes"):
            compact[metric] = {op: samples(row[metric][op]) for op in ("compose", "inspect")}
        metrics.append(compact)
    require((count, printed) == (80, 506 - len(changes)), "changed page or element counts")
    coverage = dict(pages=count, complete=equal, fields=matches, hostLines=printed, rustLines=visible)
    costs = {metric: {op: median(r[metric][op][0] for r in metrics) for op in ("compose", "inspect")}
             for metric in ("ms", "requests", "bytes")}
    costs.update({k: median(r[k][0] for r in metrics) for k in ("wasm", "addon")})
    data = dict(pinned=pinned, version=wasm["version"], node=wasm["node"], samples=11, warmups=2,
                percentiles=[50, 95, 99], coverage=coverage, medianOfMedians=costs,
                differences=differences, rows=metrics)
    if changes:
        data.update(original=baseline, builderChanges=changes)
    log = args.rust.with_suffix(".log")
    if log.exists():
        peak = re.search(r"(\d+)\s+maximum resident set size", log.read_text())
        if peak:
            data["peakResidentBytesMacOS"] = int(peak.group(1))
    with args.output.open("x") as stream:
        print(json.dumps(data, indent=2, ensure_ascii=False), file=stream)
    print(coverage, costs)
    if args.require and differences:
        raise SystemExit(f"{len(differences)} pages differ")


if __name__ == "__main__":
    main()
