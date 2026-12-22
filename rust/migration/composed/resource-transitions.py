"""Verify the document immediately before and after an atomic transition."""
import argparse
from collections import Counter
import json
from pathlib import Path

from anchor_checks import check, digest, percentiles, read
from plates import compare

RESULTS = Path(__file__).resolve().parents[1] / "results" / "composed"


def without(obj, *fields):
    return {k: v for k, v in obj.items() if k not in fields}


def keep(key):
    return key.startswith(("review-1-", "review-2-", "keep-"))


def keys():
    yield from ("review-1-heading", "review-2-heading", "review-vertical-embed", "review-vertical-both")
    for cols in (1, 2):
        for form in "here paragraph free rules fill run tiny text page column".split():
            for n in range(10):
                yield f"keep-{cols}-{form}-{n}"
        for mode in ("flat", "upright"):
            for pos in ("auto", "top", "bottom", "here"):
                for cite in ("alone", "cited"):
                    for split in ("page", "twice", "column", "none"):
                        for end in ("end", "body"):
                            yield f"break-{cols}-{mode}-{pos}-{cite}-{split}-{end}"


def original(row, host, current, previous):
    check(row["host"] == digest(without(host, "review", "headings", "art")), "original builder")
    check(row["legacy"] == host["review"], "original findings")
    if not previous:
        check(row["geometry"] == digest(without(current, "review", "diagnostics", "headings", "art")),
              "original geometry")
        check(row["diagnostics"] == current["diagnostics"] and row["native"] == current["review"], "native review")


def main(a):
    inputs, wasm, node, rust = map(read, [a.inputs, a.wasm, a.node, a.rust])
    check(inputs.keys() == wasm.keys() == node.keys() == rust.keys() == set(keys()), "matrix")
    review = {r["key"]: r for r in json.loads(a.review.read_text())["rows"]}
    prior = {r["key"]: r for r in json.loads(a.before.read_text())["rows"]} if a.before else {}
    if a.before:
        check(prior.keys() == inputs.keys(), "before")
    counts = {"heading": Counter(), "break": Counter()}
    diagnostics, warnings, rows = Counter(), Counter(), []
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], rust[key]
        check((w["host"], n["host"]) == ("wasm", "native") and w["count"] == n["count"], key)
        check(w["count"] == 101 or a.smoke, key)
        check(w["controls"] == n["controls"] and len(r["controls"]) == len(w["controls"]) == 2, key)
        group = "heading" if keep(key) else "break"
        summary = counts[group]
        if key in review:
            check(digest(dict(without(req, "transitions"), plates=False)) == review[key]["inputs"], key)
        controls = []
        for i, (host, current) in enumerate(zip(w["controls"], r["controls"], strict=True)):
            if key in review:
                original(review[key]["controls"][i], host, current, prior)
            for record in (host, current):
                check(record["pages"] == len(record["art"]["sheets"]) and record["lines"], key)
                check(record["converged"] and record["passes"] == 1, (key, i, record["passes"]))
            check(not current["overlaps"], (key, i, current["overlaps"]))
            changes = compare(host, current)
            for field in ("headings", "review"):
                if current[field] != host[field]:
                    changes[field] = [host[field], current[field]]
            summary["states"] += 1
            summary["all"] += int(not changes)
            for field in ("pages", "lines", "sheets", "pictures", "headings", "review"):
                summary[field] += int(field not in changes)
            diagnostics.update(current["diagnostics"])
            warnings.update(item[0] for item in host["warnings"])
            controls.append(dict(host=digest(host), rust=digest(current), changes=changes,
                                 geometry=digest(without(current, "review", "diagnostics", "headings", "art")),
                                 diagnostics=current["diagnostics"]))
        if prior:
            check(prior[key]["inputs"] == digest(req), (key, "request"))
            for old, new in zip(prior[key]["controls"], controls, strict=True):
                check(old["host"] == new["host"], (key, "host"))
                check(old["diagnostics"] == new["diagnostics"], (key, "diagnostics"))
                if not old["changes"] or a.require not in (group, "all"):
                    check(old["rust"] == new["rust"], (key, "regression"))
        perf = {} if a.smoke else {
            name: {metric: percentiles(r[name][metric]) for metric in ("compose", "edit", "review")}
            for name in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, inputs=digest(req), controls=controls, wasm=w["ms"], node=n["ms"], **perf))
    print({k: dict(v) for k, v in counts.items()}, dict(diagnostics), dict(warnings))
    for group, summary in counts.items():
        if a.require in (group, "all"):
            check(summary["all"] == summary["states"], group)
    if a.output:
        check(not a.smoke, "smoke measurements cannot be published")
        result = dict(summary=counts, warnings=warnings, diagnostics=diagnostics,
                      samples=101, percentiles=[50, 95, 99], rows=rows)
        with a.output.open("x") as f:
            print(json.dumps(result, ensure_ascii=False, separators=(",", ":")), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust"):
        p.add_argument(name, type=Path)
    p.add_argument("--review", type=Path, default=RESULTS / "resource-review-typed.json")
    p.add_argument("--before", type=Path)
    p.add_argument("--require", choices=["heading", "break", "all"])
    p.add_argument("--output", type=Path)
    p.add_argument("--smoke", action="store_true")
    main(p.parse_args())
