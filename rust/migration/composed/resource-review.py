"""Compare first-use, physical and review findings while pinning layout."""
import argparse
from collections import Counter
import json
from pathlib import Path

from anchor_checks import check, digest, percentiles, read

CODES = {"emptyCaption", "resourceMoved", "rotateIgnoredVertical", "videoWithoutPoster",
         "videoWithoutUrl", "videoUrlInvalid"}
ROOT = Path(__file__).resolve().parents[1] / "results" / "composed"


def without(obj, *fields):
    return {k: v for k, v in obj.items() if k not in fields}


def originals():
    stored = {}
    for name in ("plates", "across"):
        for row in json.loads((ROOT / (name+"-compact.json")).read_text())["rows"]:
            check(row["key"] not in stored, row["key"])
            stored[row["key"]] = row
    check(len(stored) == 330, "geometry controls")
    return stored


def issues(items):
    return [w for w in items if w["kind"] in CODES]


def main(args):
    inputs, wasm, node, rust = map(read, [args.inputs, args.wasm, args.node, args.rust])
    check(inputs.keys() == wasm.keys() == node.keys() == rust.keys(), "requests")
    original = originals()
    check(original.keys() <= inputs.keys() and len(inputs) == 424, "review matrix")
    count = 3 if args.smoke else 101
    rows = []
    summary = Counter()
    expected, actual, others = Counter(), Counter(), Counter()
    before = json.loads(args.before.read_text())["rows"] if args.before else {}
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], rust[key]
        check((w["host"], n["host"]) == ("wasm", "native") and w["count"] == n["count"], key)
        check(w["count"] == 101 or args.smoke, key)
        check(w["controls"] == n["controls"], (key, "builder mismatch"))
        check(len(r["controls"]) == len(w["controls"]) == 2, key)
        ref = original.get(key)
        if ref:
            check(ref["inputs"] == digest(req), (key, "inputs changed"))
        controls = []
        for i, (host, current) in enumerate(zip(w["controls"], r["controls"], strict=True)):
            h = digest(without(host, "review"))
            geometry = digest(without(current, "review", "diagnostics"))
            diagnostics = current["diagnostics"]
            unrelated = [q for q in diagnostics if q not in CODES]
            if ref:
                baseline = ref["controls"][i]
                check(h == baseline["host"], (key, i, "old builder changed"))
                # Every previously checked field except the separately
                # audited layout diagnostics has to match its prior bytes.
                prior = dict(without(current, "review"), diagnostics=baseline["diagnostics"])
                check(digest(prior) == baseline["rust"], (key, i, "old geometry changed"))
                check(unrelated == [q for q in baseline["diagnostics"] if q not in CODES], (key, i, unrelated))
                summary["oldControls"] += 1
            first, second = map(issues, [host["review"], current["review"]])
            others.update(q["kind"] for q in host["review"] if q["kind"] not in CODES)
            expected.update(q["kind"] for q in first)
            actual.update(q["kind"] for q in second)
            summary["states"] += 1
            summary["ordered"] += int(first == second)
            summary["same"] += int(sorted(first, key=digest) == sorted(second, key=digest))
            summary["duplicates"] += len(second)-len(set(map(digest, second)))
            controls.append(dict(host=h, geometry=geometry, legacy=host["review"],
                                 native=current["review"], diagnostics=diagnostics))
        perf = {} if args.smoke else {
            name: {metric: percentiles(r[name][metric]) for metric in ("compose", "edit", "review")}
            for name in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, inputs=digest(req), controls=controls, wasm=w["ms"], node=n["ms"], **perf))
    if args.transition_projection and not args.before:
        raise ValueError("the transition comparison requires the original review report")
    if args.video_projection and not args.before:
        raise ValueError("the video comparison requires the original review report")
    if args.before:
        # Keep the default check strict. A separate transition in #2593
        # can supply both media projections for the original 27 pairs.
        media = {}
        if args.video_projection:
            old_media, new_media = [
                {r["key"]: r for r in json.loads(file.read_text())["rows"] if r["key"].startswith("review-")}
                for file in args.video_projection
            ]
            check(old_media.keys() == new_media.keys() and len(old_media) == 27, "video controls")
            for key, old in old_media.items():
                new = new_media[key]
                check(old["inputs"] == new["inputs"] == digest(dict(inputs[key], plates=True)), key)
                media[key] = (old, new)
        transitions = {}
        if args.transition_projection:
            cases = {"review-1-heading", "review-2-heading", "review-vertical-embed", "review-vertical-both"}
            left, right = [
                {r["key"]: r for r in json.loads(file.read_text())["rows"] if r["key"] in cases}
                for file in args.transition_projection
            ]
            check(left.keys() == right.keys() == cases, "transition coverage")
            for key, old in left.items():
                request = dict(inputs[key], transitions=True, plates=True)
                check(old["inputs"] == right[key]["inputs"] == digest(request), (key, "request"))
                transitions[key] = (old, right[key])
        for a, b in zip(before, rows, strict=True):
            check((a["key"], a["inputs"]) == (b["key"], b["inputs"]), b["key"])
            for i, (old, new) in enumerate(zip(a["controls"], b["controls"], strict=True)):
                for k in ("host", "legacy"):
                    check(old[k] == new[k], (b["key"], i, k))
                other = lambda z: [q for q in z["diagnostics"] if q not in CODES]
                if b["key"] in media:
                    first, last = (r["controls"][i] for r in media[b["key"]])
                    check(first["host"] == last["host"] and not last["changes"], (b["key"], i, "video parity"))
                    for state, proof in [(old, first), (new, last)]:
                        check(state["host"] == proof["original"] and state["geometry"] == proof["geometry"],
                              (b["key"], i, "video projection"))
                        check(other(state) == other(proof), (b["key"], i, "video layout diagnostics"))
                elif old["geometry"] != new["geometry"] and b["key"] in transitions:
                    first, last = (r["controls"][i] for r in transitions[b["key"]])
                    check(first["host"] == last["host"] and first["changes"] and not last["changes"],
                          (b["key"], i, "transition parity"))
                    for state, proof in [(old, first), (new, last)]:
                        for k in ("geometry", "diagnostics"):
                            check(state[k] == proof[k], (b["key"], i, k))
                else:
                    check(old["geometry"] == new["geometry"], (b["key"], i, "geometry"))
                    check(other(old) == other(new), (b["key"], i, "other layout diagnostics"))
    print(dict(summary), "original", dict(expected), "Rust", dict(actual), "other", dict(others))
    if args.require:
        check(not summary["duplicates"] and summary["ordered"] == summary["states"], "review mismatch")
    if args.output:
        check(not args.smoke, "smoke measurements cannot be published")
        result = dict(summary=summary, original=expected, native=actual, unrelated=others,
                      samples=count, percentiles=[50, 95, 99], rows=rows)
        with args.output.open("x") as f:
            print(json.dumps(result, ensure_ascii=False, separators=(",", ":")), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust"):
        p.add_argument(name, type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--video-projection", type=Path, nargs=2, metavar=("BEFORE", "AFTER"))
    p.add_argument("--transition-projection", type=Path, nargs=2, metavar=("BEFORE", "AFTER"))
    p.add_argument("--output", type=Path)
    p.add_argument("--require", action="store_true")
    p.add_argument("--smoke", action="store_true")
    main(p.parse_args())
