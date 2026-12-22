"""Audit dedicated sheets, source crops, typography and text flow separately."""
import argparse
from collections import Counter
import json
from itertools import zip_longest
from pathlib import Path

from anchor_checks import check, digest, percentiles, read


def compare(host, rust):
    changes = {}
    if host["pages"] != rust["pages"]:
        changes["pages"] = [host["pages"], rust["pages"]]
    for field in ("sheets", "pictures", "lines"):
        a, b = [v[field] if field == "lines" else v["art"][field] for v in (host, rust)]
        for n, (u, v) in enumerate(zip_longest(a, b)):
            if u == v:
                continue
            if field == "pictures" and u and v:
                check(u.keys() == v.keys(), (u, v))
                diff = {k: [u[k], v[k]] for k in u if u[k] != v[k]}
            else:
                diff = [u, v]
            changes.setdefault(field, {})[n] = diff
    return changes


def main(args):
    inputs, wasm, node, rust = map(read, [args.inputs, args.wasm, args.node, args.rust])
    check(inputs.keys() == wasm.keys() == node.keys() == rust.keys(), "requests")
    kinds = """middle move after-break adjacent video left right poster plain paper
        small wide tall large svg cropped resolution caption note bar above inherited
        disabled inline turn mirror rtl start end pair repeat reference footnote vertical""".split()
    directions = ("content", "trim", "bleed")
    if args.across:
        directions = ("upright", "cw", "ccw")
        kinds = """small wide tall large caption wrapped note bar above plain left center right inline
            cropped opening resolution svg narrow shallow ignored""".split()
    check(set(inputs) == {f"{c}-{a}-{k}" for c in (1, 2) for a in directions
                          for k in kinds}, "case matrix")
    counts, warnings, diagnostics = Counter(), Counter(), Counter()
    rows = []
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], rust[key]
        check((w["host"], n["host"]) == ("wasm", "native") and w["count"] == n["count"] == 101, key)
        check(w["controls"] == n["controls"], (key, "builder mismatch"))
        check(len(r["controls"]) == len(w["controls"]) == 2, key)
        controls = []
        for i, (host, current) in enumerate(zip(w["controls"], r["controls"])):
            for ctrl in (host, current):
                check(ctrl["pages"] == len(ctrl["art"]["sheets"]) and ctrl["lines"], key)
                check(ctrl["converged"] and ctrl["passes"] == 1, (key, i, ctrl["passes"]))
                pictures = ctrl["art"]["pictures"]
                check(sorted(p["id"] for p in pictures) == sorted(p["id"] for p in req["resources"]), key)
                if key.endswith("-move") and ctrl is host:
                    check(pictures[0]["page"] == 1 + i, "boundary")
            check(not current["overlaps"], (key, i, current["overlaps"]))
            diff = compare(host, current)
            for prop in ("pages", "lines", "sheets", "pictures"):
                counts[prop] += int(prop not in diff)
            counts["all"] += int(not diff)
            counts["states"] += 1
            counts["plates"] += sum(p["scale"] is not None for p in host["art"]["pictures"])
            counts["edge"] += sum(s[-1] is not None for s in host["art"]["sheets"])
            warnings.update(z[0] for z in host["warnings"])
            diagnostics.update(current["diagnostics"])
            controls.append(dict(host=digest(host), rust=digest(current), changes=diff,
                                 warnings=host["warnings"], diagnostics=current["diagnostics"]))
        perf = {} if args.smoke else {
            name: {metric: percentiles(r[name][metric]) for metric in ("compose", "edit")}
            for name in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, inputs=digest(req), controls=controls, wasm=w["ms"], node=n["ms"], **perf))
    print(dict(counts), dict(diagnostics), dict(warnings))
    expected = (0, 0) if args.across else (384, 256)
    check((counts["plates"], counts["edge"]) == expected, "builder coverage")
    if args.before:
        prior = json.loads(args.before.read_text())
        for a, b in zip(prior["rows"], rows, strict=True):
            check((a["key"], a["inputs"]) == (b["key"], b["inputs"]), b["key"])
            for i, (old, new) in enumerate(zip(a["controls"], b["controls"], strict=True)):
                check(old["host"] == new["host"], (b["key"], i, "builder changed"))
                check(Counter(new["diagnostics"]) <= Counter(old["diagnostics"]), (b["key"], i, "diagnostics"))
                if not old["changes"]:
                    check(new["rust"] == old["rust"], (b["key"], i, "unchanged control"))
    if args.output:
        check(not args.smoke, "smoke measurements cannot be published")
        out = dict(summary=dict(counts), diagnostics=diagnostics, warnings=warnings,
                   samples=101, percentiles=[50, 95, 99], rows=rows)
        with args.output.open("x") as f:
            print(json.dumps(out, ensure_ascii=False, separators=(",", ":")), file=f)
    if args.require or args.require_geometry:
        check(counts["all"] == counts["states"], "unresolved geometry")
    if args.require:
        check(not diagnostics, "outstanding layout diagnostics")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--before", type=Path)
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--require-geometry", action="store_true",
                        help="Require every placement field. Keep warning review independent.")
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--across", action="store_true")
    main(parser.parse_args())
