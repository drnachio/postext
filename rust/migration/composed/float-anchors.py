"""Cross-check figure positions, page flow, line and source evidence independently."""
import argparse
import hashlib
import json
import math
from collections import Counter
from pathlib import Path


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def read(path):
    raw = [json.loads(row) for row in path.read_text().splitlines()]
    result = {row["key"]: row for row in raw}
    check(len(raw) == len(result), path)
    return result


def digest(obj):
    data = json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(data.encode()).hexdigest()


def percentiles(values):
    check(len(values) == 101 and all(math.isfinite(x) and x >= 0 for x in values), "sample")
    return [sorted(values)[i] for i in [50, 95, 99]]


def mismatch(u, v):
    result = {}
    for prop in ["figures", "lines"]:
        match = {n for n, (a, b) in enumerate(zip(u[prop], v[prop])) if a == b}
        indices = sorted(set(range(max(len(u[prop]), len(v[prop])))) - match)
        if indices:
            result[prop] = [
                [n, *[x[prop][n] if n < len(x[prop]) else None for x in (u, v)]] for n in indices
            ]
    if u["pages"] != v["pages"]:
        result["pages"] = [u["pages"], v["pages"]]
    return result


def report(args):
    inputs, wasm, node, rust = map(read, [args.inputs, args.wasm, args.node, args.rust])
    check(inputs.keys() == wasm.keys() == node.keys() == rust.keys(), "requests")
    check(len(inputs) == (96 if args.references else 66), "case count")
    counts = Counter()
    rows = []
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], rust[key]
        check((w["host"], n["host"]) == ("wasm", "native") and w["count"] == n["count"] == 101, key)
        check(w["controls"] == n["controls"], (key, "builder mismatch"))
        check(len(r["controls"]) == len(w["controls"]) == 2, key)
        controls = []
        for i, (host, current) in enumerate(zip(w["controls"], r["controls"])):
            check(not current["overlaps"], (key, i, current["overlaps"]))
            check(len(current["figures"]) == len(host["figures"]) == len(req["resources"]), key)
            check(len(host["lines"]) and len(current["lines"]), key)
            diff = mismatch(host, current)
            for prop in ["figures", "lines", "pages"]:
                counts[prop] += int(prop not in diff)
            counts["all"] += int(not diff)
            counts["cycles"] += int("float-convergence" in current["diagnostics"])
            counts["overlaps"] += len(current["overlaps"])
            counts["states"] += 1
            controls.append(dict(host=digest(host), rust=digest(current), figures=current["figures"],
                                 pages=current["pages"], warnings=host["warnings"],
                                 diagnostics=current["diagnostics"], changes=diff))
            if args.references:
                target = current["target"]
                figures = current["figures"]
                check(target["resource"] == bool(figures), key)
                valid = not figures or (target["role"] == "Figure" and
                                        [target["page"], target["anchor"]] == [figures[0][0], figures[0][2]])
                controls[-1].update(target=target, placed=valid, passes=current["passes"])
                counts["validDestinations"] += int(valid)
                counts["resourceFeedback"] += int(bool(figures) and current["passes"] > 1)
        perf = {name: {metric: percentiles(r[name][metric]) for metric in ("compose", "edit")}
                for name in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, inputs=digest(req), controls=controls, wasm=w["ms"], node=n["ms"], **perf))
    print(dict(counts))
    out = dict(summary=dict(counts), samples=101, percentiles=[50, 95, 99], rows=rows)
    if args.before:
        prior = json.loads(args.before.read_text())
        check(len(prior["rows"]) == len(rows), "prior size")
        for a, b in zip(prior["rows"], rows):
            check((a["key"], a["inputs"]) == (b["key"], b["inputs"]), b["key"])
            for i, (old, new) in enumerate(zip(a["controls"], b["controls"])):
                check(old["host"] == new["host"], (b["key"], i, "original 1.x input or output changed"))
                check(set(new["diagnostics"]) <= set(old["diagnostics"]), (b["key"], i, "new diagnostic"))
                check(new["changes"].keys() <= old["changes"].keys(), (b["key"], i, new["changes"]))
                if args.references:
                    if not new["target"]["resource"]:
                        check(old["rust"] == new["rust"], (b["key"], i, "anchor changed"))
                    check(new["placed"] and not new["changes"], (b["key"], i, "resource projection"))
                elif "float-convergence" not in old["diagnostics"] and not old["changes"]:
                    check(old["rust"] == new["rust"], (b["key"], i, "stable control changed"))
        check(counts["cycles"] == 0 and counts["resourceFeedback"] == 0, counts)
    with args.output.open("x") as f:
        print(json.dumps(out, indent=2, ensure_ascii=False), file=f)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--before", type=Path)
    parser.add_argument("--references", action="store_true")
    report(parser.parse_args())
