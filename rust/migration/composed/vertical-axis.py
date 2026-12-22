"""Check the logical line, display commands and optionally actual PDF glyphs."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import runpy

shared = runpy.run_path(str(Path(__file__).with_name("part-pages.py")))
compare, timings = shared["compare"], shared["timings"]
PIN = "36e4c70085978c44c17a10351d09dd89667a5f82881007778c0ebb7e54bb2fe5"


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def records(path, pin=False):
    data = path.read_bytes()
    if pin:
        body = re.sub(rb',"times":\[[0-9eE.,+\-]*\]}\n', b',"times":[]}\n', data)
        check(hashlib.sha256(body).hexdigest() == PIN, path)
    rows = [json.loads(row) for row in data.splitlines()]
    result = {r["key"]: r for r in rows}
    check(len(result) == len(rows) == 144, path)
    return result


def page(path, key):
    import pymupdf
    with pymupdf.open(path / (key + ".pdf")) as file:
        check(len(file) == 1, key)
        trace = file[0].get_texttrace()
        [(direction, (x, y))] = [(s["dir"], c[2]) for s in trace for c in s["chars"] if c[0] == 65]
        check(direction in [(0., 1.), (1., 0.)], key, direction)
        missing = sum(c[1] == 0 for s in trace for c in s["chars"])
        rgb = file[0].get_pixmap(dpi=144)
        return (x, y, direction == (0., 1.)), missing, hashlib.sha256(rgb.samples).hexdigest()


def pdf_cases(hosts, native, control, rows):
    import pymupdf
    counts = Counter()
    distance, own = 0., 0.
    failures, ink, glyphs = [], [], []
    for key, row in control.items():
        expected = page(hosts[0], key)
        check(expected == page(hosts[1], key), "host PDF", key)
        (x, y, turn), missing, bitmap = expected
        [(_, ax, ay, vertical)] = row["observed"]["origins"]
        check(max(abs(x - ax), abs(y - ay)) < 0.0001 and turn == vertical, "host origin", key)
        (a, b, turned), absent, pixels = page(native, key)
        check(absent == 0, "native missing glyph", key)
        [(_, nx, ny, rotated)] = rows[key]["observed"]["origins"]
        check(turned == rotated, "native turn", key)
        own = max(own, abs(nx - a), abs(ny - b))
        delta = max(abs(x - a), abs(y - b))
        distance = max(distance, delta)
        counts["turn"] += turn == turned
        counts["origin"] += delta < 0.0001
        counts["identical144dpi"] += pixels == bitmap
        counts["hostGlyphZero"] += missing
        if turn != turned or delta >= 0.0001:
            failures.append(key)
        if pixels != bitmap:
            ink.append(key)
        if missing:
            glyphs.append(key)
    return {"reader": pymupdf.__version__, "counts": dict(counts), "maxHostDeltaPt": distance,
            "maxDisplayDeltaPt": own, "placementDifferences": failures,
            "rasterDifferences": ink, "hostGlyphZero": glyphs}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pdf", nargs=3, type=Path, metavar=("WASM", "ADDON", "RUST"))
    parser.add_argument("--require", action="store_true")
    args = parser.parse_args()
    control, addon = records(args.wasm, True), records(args.addon, True)
    rows = records(args.rust)
    check(list(control) == list(rows), "case order")
    counts, differences = Counter(), []
    for key, row in control.items():
        found = rows[key]
        check(found["missing"] == 0, key)
        check(set(row["observed"]) == set(found["observed"]), key)
        for field, value in row["observed"].items():
            match = compare(value, found["observed"][field], field)
            if match:
                differences.append([key, *match])
            counts[field] += not match
    result = {"observations": PIN, "cases": len(rows),
              "matches": len(rows) - len({d[0] for d in differences}),
              "fields": counts, "differences": differences, "costs": timings(control, addon, rows)}
    if args.pdf:
        result["pdf"] = pdf_cases(args.pdf[:2], args.pdf[2], control, rows)
        print(result["pdf"]["counts"])
    print(result["matches"], "matching cases", dict(counts))
    with args.output.open("x") as stream:
        json.dump(result, stream, indent=2, allow_nan=False)
        stream.write("\n")
    if args.require:
        # Keep the four existing EB Garamond .notdef controls visible.
        expected = [(f"horizontal-0-{pitch}-{case}", field)
                    for pitch in (16, 23) for case in ("mixed", "heavy") for field in ("boxes/0/2", "origins/0/1")]
        check([(k, f) for k, f, *_ in differences] == expected, differences[:4])
        if args.pdf:
            pdf = result["pdf"]
            check(pdf["placementDifferences"] == [k for k, f in expected if f.startswith("origins/")],
                  pdf["placementDifferences"])
            check(pdf["counts"]["turn"] == 144 and pdf["maxDisplayDeltaPt"] < 0.0001, pdf["counts"])


if __name__ == "__main__":
    main()
