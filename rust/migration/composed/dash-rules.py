"""Verify every original dash, including its painted glyph and PDF placement."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import runpy

shared = runpy.run_path(str(Path(__file__).with_name("part-pages.py")))
compare, timings = shared["compare"], shared["timings"]
PIN = "ba2c22238475b7f81900adab3f93f5b34001b5f24711d0567a9643ac4617d1a7"
PREFIX = "dfbea2a716f7a654cb111c7d316f849d9a96a52a4064f894109d87a7d29253ef"


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def records(path, pin=False):
    data = path.read_bytes()
    if pin:
        body = re.sub(rb',"times":\[[0-9eE.,+\-]*\]}\n', b',"times":[]}\n', data)
        check(hashlib.sha256(body).hexdigest() == PIN, path)
        check(hashlib.sha256(b"".join(body.splitlines(True)[:320])).hexdigest() == PREFIX, path)
    rows = [json.loads(row) for row in data.splitlines()]
    result = {r["key"]: r for r in rows}
    check(len(result) == len(rows) == 416, path)
    return result


def page(path, key):
    import pymupdf
    with pymupdf.open(path / (key + ".pdf")) as file:
        check(len(file) == 1, key)
        trace = file[0].get_texttrace()
        marks = [(c[0], *c[2], int(s["dir"][1]), c[1] == -1) for s in trace for c in s["chars"] if c[0] in (8212, 8213)]
        missing = sum(c[1] == 0 for s in trace for c in s["chars"])
        rgb = file[0].get_pixmap(dpi=144)
        return marks, missing, hashlib.sha256(rgb.samples).hexdigest()


def distance(a, b):
    return max(abs(a[i] - b[i]) for i in (1, 2))


def source_marks(row):
    # All witnesses use BMP source. Glyph intervals are block-local.
    text = row["markdown"][row["observed"]["ranges"][0][0]:]
    return [[ord(ch), i, i+1] for i, ch in enumerate(text) if ch in "—―"]


def pdf_report(paths, host, rows):
    import pymupdf
    counts, differences = Counter(), []
    for key, row in rows.items():
        expected = page(paths[0], key)
        check(expected == page(paths[1], key), "host PDF", key)
        reference, lost, raster = expected
        actual, missing, pixels = page(paths[2], key)
        check(not missing, "missing native glyph", key)
        check([c[0] for c in reference] == [c[0] for c in source_marks(host[key])], key)
        counts["hostGlyphZeroPages"] += bool(lost)
        counts["identical144dpi"] += pixels == raster
        flags = []
        if lost:
            flags.append("fallback")
        if pixels != raster:
            flags.append("raster")
        # A true ligature carries both UTF-16 units. MuPDF exposes its
        # extra Unicode values at the same origin with glyph index -1.
        commands = [(cmd, n > 0) for cmd in row["marks"] for n in range(cmd[6] - cmd[5])]
        for a, b, (cmd, joined) in zip(reference, actual, commands, strict=True):
            check(b[4] == joined, "cluster width", key)
            counts["hostJoinedUnits"] += a[4]
            counts["nativeJoinedUnits"] += b[4]
            if a[4] != b[4] and "cluster" not in flags:
                flags.append("cluster")
            check(a[0] == b[0] == cmd[0] and b[3] == cmd[3], "lost glyph or turn", key)
            counts["glyphs"] += 1
            counts["turns"] += a[3] == b[3]
            counts["positions"] += distance(a, b) < 0.0001
            counts["inSheet"] += 0 <= b[1] <= 360 and 0 <= b[2] <= 364
            counts["nativeOrigin"] += distance(b, cmd) < 0.0001
            for field, unequal in (("turn", a[3] != b[3]), ("position", distance(a, b) >= 0.0001),
                                   ("display", distance(b, cmd) >= 0.0001)):
                if unequal and field not in flags:
                    flags.append(field)
        if flags:
            differences.append([key, *flags])
    return {"reader": pymupdf.__version__, "counts": dict(counts), "differences": differences}


def require(result, control):
    uncovered = [k for k in control if k.startswith("h-0-")]
    check(len(uncovered) == 32, "horizontal uncovered controls")
    check([(k, f) for k, f, *_ in result["differences"]] ==
          [(k, f) for k in uncovered for f in ("boxes/0/2", "origins/0/1")], "line differences")
    if "pdf" not in result:
        return
    report = result["pdf"]
    totals = report["counts"]
    check(all(totals[f] == 1360 for f in ("glyphs", "turns", "inSheet", "nativeOrigin")), totals)
    check(totals["hostJoinedUnits"] == totals["nativeJoinedUnits"] == 9, totals)
    check(totals["positions"] == 1248 and totals["hostGlyphZeroPages"] == 64, totals)
    for k, *flags in report["differences"]:
        check(set(flags) <= {"raster", "fallback", "position"}, k, flags)
        check(("position" in flags) == (k in uncovered), k, flags)
        check(("fallback" in flags) == k.startswith(("v-0-", "h-0-")), k, flags)
        if "fallback" not in flags:
            check(k.startswith(("v-autoja-", "v-zhkana-", "v-jakana-")) or
                  k.startswith("v-1-") and "-26-" in k, "unexpected raster", k)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pdf", nargs=3, type=Path, metavar=("WASM", "ADDON", "RUST"))
    parser.add_argument("--require", action="store_true", help="reject new line and physical discrepancies")
    args = parser.parse_args()
    control, addon = records(args.wasm, True), records(args.addon, True)
    rows = records(args.rust)
    check(list(control) == list(rows), "case order")
    counts, differences = Counter(), []
    for key, row in control.items():
        found = rows[key]
        check(found["missing"] == 0, key)
        spans = [[m[0], i, i+1] for m in found["marks"] for i in range(m[5], m[6])]
        check(source_marks(row) == spans, "source", key)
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
        result["pdf"] = pdf_report(args.pdf, control, rows)
        print(result["pdf"]["counts"])
    print(result["matches"], "matching lines", dict(counts))
    if args.require:
        require(result, control)
    with args.output.open("x") as stream:
        json.dump(result, stream, indent=2, allow_nan=False)
        stream.write("\n")


if __name__ == "__main__":
    main()
