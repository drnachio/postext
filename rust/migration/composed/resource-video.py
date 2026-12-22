"""Audit video geometry independently of URL and poster diagnostics."""
import argparse
from collections import Counter
import json
from pathlib import Path

from anchor_checks import check, digest, percentiles, read
from plates import compare


def without(obj, *fields):
    return {k: v for k, v in obj.items() if k not in fields}


def main(args):
    inputs, wasm, node, rust = map(read, [args.inputs, args.wasm, args.node, args.rust])
    check(inputs.keys() == wasm.keys() == node.keys() == rust.keys(), "requests")
    review = {q["key"]: q for q in json.loads(args.review.read_text())["rows"]
              if q["key"].startswith(("review-video-", "review-source-"))}
    modes = "here top half fixed cw ccw upright content trim bleed".split()
    variants = """poster bitmap tiny wide tall dpi crop movie empty partial empty-crop zero
        compact implicit implicit-empty compact-crop""".split()
    matrix = {f"media-{c}-{a}-{v}" for c in (1, 2) for a in modes for v in variants}
    check(len(review) == 27 and set(inputs) == matrix | review.keys(), "matrix")
    rows = []
    counts, warnings, diagnostics = Counter(), Counter(), Counter()
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], rust[key]
        check((w["host"], n["host"]) == ("wasm", "native") and w["count"] == n["count"], key)
        check(w["count"] == 101 or args.smoke, key)
        check(w["controls"] == n["controls"], (key, "builder mismatch"))
        check(len(r["controls"]) == len(w["controls"]) == 2, key)
        controls = []
        if key in review:
            check(digest(dict(req, plates=False)) == review[key]["inputs"], (key, "review request"))
        for i, (host, current) in enumerate(zip(w["controls"], r["controls"], strict=True)):
            for ctrl in (host, current):
                check(ctrl["pages"] == len(ctrl["art"]["sheets"]) and ctrl["lines"], key)
                check(ctrl["converged"] and ctrl["passes"] == 1, (key, i, ctrl["passes"]))
                pictures = ctrl["art"]["pictures"]
                check([p["id"] for p in pictures] == ([] if key == "review-source-unused" else ["ship"]), key)
            check(not current["overlaps"], (key, i, current["overlaps"]))
            changes = compare(host, current)
            if args.require:
                # The host can leave an overheight frame on a fresh page.
                # Preserve native overflow reporting only for that geometry.
                overflow = 0
                for picture in host["art"]["pictures"]:
                    frame = picture["frame"]
                    body = host["art"]["sheets"][picture["page"]][2]
                    overflow += frame[1] + frame[3] > body[1] + body[3] + 1000  # 0.01 layout units
                check(current["diagnostics"].count("frame-overflow") == overflow, (key, i, overflow))
                check("float-convergence" not in current["diagnostics"], (key, i, "unstable float"))
            counts["states"] += 1
            counts["all"] += int(not changes)
            for prop in ("pages", "lines", "sheets", "pictures"):
                counts[prop] += int(prop not in changes)
            counts["plates"] += sum(p["scale"] is not None for p in host["art"]["pictures"])
            counts["edge"] += sum(s[-1] is not None for s in host["art"]["sheets"])
            warnings.update(z[0] for z in host["warnings"])
            diagnostics.update(current["diagnostics"])
            original = digest(without(host, "art"))
            geometry = digest(without(current, "diagnostics", "art"))
            if key in review:
                prev = review[key]["controls"][i]
                check(original == prev["host"], (key, i, "original projection"))
                if not args.before:
                    check(geometry == prev["geometry"], (key, i, "initial geometry"))
            controls.append(dict(host=digest(host), rust=digest(without(current, "diagnostics")),
                                 original=original, geometry=geometry, changes=changes,
                                 warnings=host["warnings"], diagnostics=current["diagnostics"]))
        perf = {} if args.smoke else {
            name: {metric: percentiles(r[name][metric]) for metric in ("compose", "edit")}
            for name in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, inputs=digest(req), controls=controls, wasm=w["ms"], node=n["ms"], **perf))
    print(dict(counts), dict(diagnostics), dict(warnings))
    check((counts["plates"], counts["edge"]) == (192, 128), "builder coverage")
    if args.before:
        prior = json.loads(args.before.read_text())
        for a, b in zip(prior["rows"], rows, strict=True):
            check((a["key"], a["inputs"]) == (b["key"], b["inputs"]), b["key"])
            for i, (old, new) in enumerate(zip(a["controls"], b["controls"], strict=True)):
                check(old["host"] == new["host"], (b["key"], i, "builder changed"))
                unrelated = lambda state: [q for q in state["diagnostics"] if q != "frame-overflow"]
                check(unrelated(old) == unrelated(new), (b["key"], i, "other layout diagnostics"))
                if not old["changes"]:
                    check(new["rust"] == old["rust"], (b["key"], i, "unchanged control"))
    if args.require:
        check(counts["all"] == counts["states"], "unresolved geometry")
    if args.output:
        check(not args.smoke, "smoke measurements cannot be published")
        out = dict(summary=dict(counts), diagnostics=diagnostics, warnings=warnings,
                   samples=101, percentiles=[50, 95, 99], rows=rows)
        with args.output.open("x") as f:
            print(json.dumps(out, ensure_ascii=False, separators=(",", ":")), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust"):
        p.add_argument(name, type=Path)
    p.add_argument("--review", type=Path, default=Path(__file__).resolve().parents[1]
                   / "results/composed/resource-review-before.json")
    p.add_argument("--output", type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--require", action="store_true")
    p.add_argument("--smoke", action="store_true")
    main(p.parse_args())
