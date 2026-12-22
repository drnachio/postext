"""Audit ordinary illustration dimensions, physical flow and ordered review independently."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median

from anchor_checks import check, digest, percentiles, read
from plates import compare


def fields(control):
    return {k: control[k] for k in ("art", "lines", "pages", "passes", "converged")}


def overflow(art):
    (pic,) = art["pictures"]
    _, y, _, height = pic["frame"]
    _, top, _, depth = art["sheets"][pic["page"]][2]
    return y < top or y + height > top + depth


def run(args):
    inputs, wasm, node, rust = map(read, [args.inputs, args.wasm, args.node, args.rust])
    kinds = """lamp svg small wide tall oversize near crop svgcrop ppi low policy file conflict
        header uncertain unknown caption note band above body safe inside safezoom""".split()
    slots = "first here break half fixed column top bottom span".split()
    expected = {f"still-{m}-{s}-{k}" for m in ("natural", "fit") for s in slots for k in kinds}
    check(inputs.keys() == wasm.keys() == node.keys() == rust.keys() == expected, "case matrix")
    baseline = {}
    if args.before:
        baseline = {r["key"]: r for r in json.loads(args.before.read_text())["rows"]}
        check(baseline.keys() == expected, "baseline matrix")
    counts, warnings, diagnostics = Counter(), Counter(), Counter()
    rows = []
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], rust[key]
        check((w["host"], n["host"]) == ("wasm", "native") and w["count"] == n["count"] == 101, key)
        check(w["controls"] == n["controls"] and len(w["controls"]) == len(r["controls"]) == 2, key)
        request = digest(req)
        if baseline:
            check(baseline[key]["inputs"] == request, (key, "request changed"))
        controls = []
        for i, (host, current) in enumerate(zip(w["controls"], r["controls"])):
            for ctrl in (host, current):
                check(ctrl["pages"] == len(ctrl["art"]["sheets"]) and ctrl["lines"], (key, i))
                check(ctrl["converged"] and ctrl["passes"] == 1, (key, i, ctrl["passes"]))
                check([p["id"] for p in ctrl["art"]["pictures"]] == ["ship"], (key, i))
            diff = compare(host, current)
            notes = current["review"]
            remarks = current["diagnostics"]
            change = host["review"] != notes
            outside = overflow(host["art"])
            if outside:
                check(not req["config"]["layout"]["fitFiguresToPage"], (key, i))
            warnings.update(n["kind"] for n in host["review"])
            diagnostics.update(remarks)
            counts.update({"states": 1, "geometry": int(not diff), "pages": int(host["pages"] == current["pages"]),
                           "review": int(not change), "outside": int(outside), "overlap": int(bool(current["overlaps"])),
                           "matched": int(not diff and not change)})
            original = digest(host)
            if baseline:
                prior = baseline[key]["controls"][i]
                check(prior["host"] == original, (key, i, "original changed"))
                if not prior["changes"]:
                    check(not diff, (key, i, "geometry regressed"))
            if args.require:
                check(not diff and not change and not current["overlaps"], (key, i, diff, host["review"], notes))
                check(remarks == (["frame-overflow"] if outside else []), (key, i, "overflow", remarks))
            controls.append(dict(host=original, geometry=digest(fields(current)), changes=diff, outside=outside,
                                 warnings=host["review"], review=notes, diagnostics=remarks, overlaps=current["overlaps"]))
        perf = {} if args.smoke else {
            name: {stage: percentiles(r[name][stage]) for stage in ("compose", "edit", "review")}
            for name in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, inputs=request, controls=controls, wasm=w["ms"], node=n["ms"], **perf))
    print(counts, warnings, diagnostics)
    if not args.smoke:
        for host in ("wasm", "node"):
            print(host, [median(r[host][i] for r in rows) for i in range(3)])
        for stage in ("compose", "edit", "review"):
            print(stage, [median(r["ms"][stage][i] for r in rows) for i in range(3)],
                  median(r["requests"][stage][0] for r in rows), median(r["bytes"][stage][0] for r in rows))
    if args.output:
        check(not args.smoke, "smoke measurements cannot be published")
        out = dict(summary=counts, warnings=warnings, diagnostics=diagnostics, samples=101,
                   percentiles=[50, 95, 99], rows=rows)
        with args.output.open("x") as f:
            print(json.dumps(out, ensure_ascii=False, separators=(",", ":"), allow_nan=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust"):
        p.add_argument(name, type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--output", type=Path)
    p.add_argument("--smoke", action="store_true")
    p.add_argument("--require", action="store_true")
    run(p.parse_args())
