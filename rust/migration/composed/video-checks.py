"""Compare real video controls, media resolution and print primitives at sheet coordinates."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median

from anchor_checks import read, digest, check, percentiles
from video_bounds import bounds


def records(items):
    for item in items:
        kind = item["kind"]
        if kind == "image":
            yield [kind, item["fileId"]]
            continue
        fill = item.get("fill", "").lower()
        if kind == "rect":
            yield ["rect", fill, bounds(item), item.get("radius", 0)]
            continue
        check(kind == "path", kind)
        stroke = item.get("stroke")
        if stroke:
            stroke = [stroke["color"].lower(), stroke["widthPx"], stroke["join"]]
        for sub in item["subpaths"]:
            if [p["op"] for p in sub] == ["M", "L", "L", "L", "Z"]:
                xs, ys = ([p[axis] for p in sub[:-1]] for axis in ("x", "y"))
                yield ["rect", fill, [min(xs), min(ys), max(xs)-min(xs), max(ys)-min(ys)], 0]
            else:
                yield ["path", fill, sub, stroke]


def fixed(value):
    # Same 1e-5 layout pixel unit as the independent plate corpus.
    if isinstance(value, float):
        return round(value * 100000)
    if type(value) is int:
        return value * 100000
    if isinstance(value, dict):
        return {k: fixed(v) for k, v in value.items()}
    if isinstance(value, list):
        return [fixed(v) for v in value]
    return value


def difference(left, right, path=""):
    if left == right:
        return None
    if isinstance(left, dict) and isinstance(right, dict):
        if left.keys() != right.keys():
            return (path, sorted(left.keys() ^ right.keys()))
        return next(difference(v, right[k], path + "." + k) for k, v in left.items() if v != right[k])
    if isinstance(left, list) and isinstance(right, list):
        if len(left) != len(right):
            return path, "length", len(left), len(right)
        return next(difference(a, b, path + f"[{i}]") for i, (a, b) in enumerate(zip(left, right)) if a != b)
    return path, str(left)[:128], str(right)[:128]


def check_replay(expanded, rows):
    previous = {r["key"]: r for r in json.loads(expanded.read_text())["rows"]}
    check(previous.keys() == {r["key"] for r in rows}, "expanded coverage")
    for row in rows:
        key = row["key"]
        baseline = previous[key]
        for field in ("controls", "model", "drawing"):
            check(baseline[field] == row[field], (key, field))
        for a, b in zip(baseline["exports"], row["exports"], strict=True):
            for field in ("format", "result", "reads"):
                check(a[field] == b[field], (key, a["format"], field))
        for field in ("requests", "bytes"):
            check(row[field]["replay"] == [0, 0, 0], (key, "replay", field))
            for stage in ("display", "clip"):
                check(row[field][stage][-1] <= baseline[field][stage][-1], (key, stage, field))
    for stage in ("display", "clip"):
        print(stage, "maximum bytes at p99", max(r["bytes"][stage][-1] for r in rows))


def run(args):
    inputs, wasm, node, native = map(read, [args.inputs, args.wasm, args.node, args.rust])
    check(inputs.keys() == wasm.keys() == node.keys() == native.keys() and len(inputs) == 51, "coverage")
    old = {r["key"]: r for r in json.loads(args.before.read_text())["rows"]} if args.before else {}
    if args.before:
        check(old.keys() == inputs.keys(), "before coverage")
    totals, failures, rows, payloads = Counter(), Counter(), [], Counter()
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], native[key]
        check(w["host"] == "wasm" and n["host"] == "native" and w["samples"] == n["samples"] == 101, key)
        actual = r["control"]
        reference = {k: v for k, v in w.items() if k not in ("ms", "host")}
        check(all(n[k] == v for k, v in reference.items()), key)
        for k in ("body", "pages", "page"):
            check(w[k] == actual[k], (key, k))
        check(fixed(bounds(w["items"][0])) == fixed([actual["placed"][field]
              for field in ("x", "y", "width", "height")]), (key, "physical rectangle"))
        poster = w["items"][0].get("fileId")
        check(poster == actual["file"] and req["resource"]["altText"] == actual["alt"], (key, "poster"))
        controls = dict(request=digest(req), original=digest(reference),
                        geometry=digest([actual[k] for k in ("body", "page", "pages", "placed", "file", "alt")]))
        if old:
            check(old[key]["controls"] == controls, (key, "input or placement changed"))
        projection = ("video", "triangle", "runs")
        expected = fixed({k: w[k] for k in projection})
        observed = fixed({k: actual.get(k) for k in projection})
        ink = fixed(list(records(w["items"])))
        printed = fixed(list(records(actual["items"])))
        totals.update({"geometry": 1, "posters": int(poster is not None), "runs": len(w["runs"]),
                       "play": int(bool(w["triangle"])), "qr": int(bool(w["runs"])),
                       "controls": int(expected == observed), "ink": int(printed == ink)})
        if args.require:
            check(expected == observed, (key, "control", difference(expected, observed)))
            check(ink == printed, (key, "ink", difference(ink, printed)))
        exports = []
        for e in r.get("exports", []):
            result, reads = e["result"], e["reads"]
            totals["exports"] += 1
            if args.require:
                check("error" not in result, (key, e["format"], result))
                check("reel.mp4" not in reads, (key, e["format"], reads))
                for issue in result["issues"]:
                    check(issue not in ("picture-format", "pictureFormat", "picture-missing", "pictureMissing",
                                        "svg-raster-failed", "svgWithoutFallback"), (key, e["format"], issue))
                check(reads.count("lamp.png") <= 1, (key, e["format"], reads))
            if "error" in result:
                failures[e["format"]] += 1
            if "reel.mp4" in reads:
                payloads[e["format"]] += 1
            timing = {} if args.smoke else {k: percentiles(e[k]) for k in ("ms", "requests", "bytes")}
            exports.append(dict(format=e["format"], result=result, reads=reads, **timing))
        if args.require and r.get("exports") and old:
            check([e["format"] for e in exports] == [e["format"] for e in old[key]["exports"]], (key, "formats"))
        timing = {} if args.smoke else {name: {k: percentiles(v) for k, v in r[name].items()}
                                       for name in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, controls=controls, model=digest(observed), drawing=digest(printed),
                         wasm=w["ms"], node=n["ms"], exports=exports, **timing))
    print(totals, "failures", failures, "movie reads", payloads)
    if not args.smoke:
        for field in ("compose", "display", "clip", "replay"):
            if field == "replay" and field not in rows[0]["ms"]:
                continue  # The first capture predates the replay timer.
            print(field, [median(r["ms"][field][i] for r in rows) for i in [0, 1, 2]],
                  median(r["requests"][field][0] for r in rows), median(r["bytes"][field][0] for r in rows))
    if args.expanded:
        check(not args.smoke and totals["exports"] == 60, "replay coverage")
        check_replay(args.expanded, rows)
    if args.output:
        check(not args.smoke and totals["exports"] == 60, "publication coverage")
        with args.output.open("x") as f:
            print(json.dumps(dict(samples=101, percentiles=[50, 95, 99], totals=totals, failures=failures,
                                  movieReads=payloads, rows=rows), separators=(",", ":"), allow_nan=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust"):
        p.add_argument(name, type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--expanded", type=Path)
    p.add_argument("--require", action="store_true")
    p.add_argument("--smoke", action="store_true")
    p.add_argument("--output", type=Path)
    run(p.parse_args())
