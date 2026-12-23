"""Check both sides of each edit. Keep physical source and drawing evidence separate."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

from anchor_checks import check, digest, read, timed

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "comics"))
from audit import compare


def evidence(a, b, counts, cited=False):
    counts["states"] += 1
    counts["hostUnsettled"] += int(not a["converged"])
    counts["nativeUnsettled"] += int(not b["converged"])
    counts["matched"] += int(a == b)
    counts["figures"] += len(a["figures"])
    counts["sheets"] += len(a["pages"])
    counts["columns"] += sum(map(len, a["pages"]))
    counts["strips"] += len(a["strips"])
    counts["textBlocks"] += len(a["body"])
    counts["legends"] += sum(len(f["lines"]) for f in a["figures"])
    for field in ("converged", "body", "pages", "strips", "figures"):
        counts["matched_" + field] += int(a[field] == b[field])
    for field in ("page", "column", "frame", "picture", "source", "lines"):
        one, two = [[f[field] for f in v["figures"]] for v in (a, b)]
        counts["matched_figure_" + field] += int(one == two)
    if cited:
        for field in ("anchors", "warnings"):
            counts["matched_" + field] += int(a[field] == b[field])
        if "order" in a:
            counts["matched_order"] += int(a["order"] == b["order"])
        counts["matched_ids"] += int([f["id"] for f in a["figures"]] == [f["id"] for f in b["figures"]])
    else:
        check(a["figures"], "missing picture")
    check(all(f["picture"][k] > 0 for f in a["figures"] for k in ("width", "height")), "empty art")
    diff = dict(mismatches=0, maxDelta=0, first=[])
    compare(a, b, [], diff)
    counts["unequalFields"] += diff["mismatches"]
    return diff



def explain_legends(host, rust, translated):
    """Reconstruct geometry both ways. Never replace a compared scalar."""
    data = Counter()
    for key in host:
        for index, (a, b) in enumerate(zip(host[key]["control"], rust[key]["control"], strict=True)):
            check(b["converged"], (key, index, "native convergence"))
            unsettled = key in ("multi-close/bottom", "multi-close/auto") and index == 0
            check(a["converged"] != unsettled, (key, index, "1.x convergence"))
            for group in ("pages", "body", "strips"):
                check(a[group] == b[group], (key, index, group))
            for left, right in zip(a["figures"], b["figures"], strict=True):
                if left["id"] != "wide":
                    check(left == right, (key, index, "other art"))
                    continue
                for field in ("id", "page", "column", "frame", "picture", "source"):
                    check(left[field] == right[field], (key, index, field))
                page_y = left["frame"]["y"]
                at = page_y
                # A short closing stack is translated after the legend
                # has been placed at the default foot. Observe that foot in
                # the uncropped control with the same picture and style.
                if key.startswith("closing/") or key.startswith("room/") and key.endswith("/1"):
                    at = host["area/bottom/none"]["control"][index]["figures"][0]["frame"]["y"]
                shift = page_y - at
                if shift:
                    data["closingShifts"] += 1
                for row, (s, t) in enumerate(zip(left["lines"], right["lines"], strict=True)):
                    # The pinned 144 dpi controls use a 24 px figure
                    # line, half a line of space and an optional 5.6 px pad.
                    # Its note is separated by 0.35 em at 13.6 px.
                    text, bounds, baseline = s
                    label, native, axis = t
                    check(text == label and all(bounds[k] == native[k] for k in ("x", "width", "height")), key)
                    local = 0 if key.endswith("/above") else left["picture"]["height"] + 12
                    if key.endswith("/bar"):
                        local += 5.6
                    if row:
                        local = left["picture"]["height"] + 36 + 4.76
                    offset = bounds["height"] * 0.8
                    check(bounds["y"] == (at + local) + shift and baseline == (at + (local + offset)) + shift,
                          (key, index, row, "1.x translated field"))
                    if translated:
                        check(s == t, (key, index, row, "translated native line"))
                    else:
                        check(native["y"] == page_y + local and axis == native["y"] + offset,
                              (key, index, row, "native line"))
                    data["rows"] += 1
                    data["differentOrigins"] += bounds["y"] != native["y"]
                    data["differentBaselines"] += baseline != axis
    check(data["rows"] == 188, "missing picture fields")
    return dict(data)

def run(args):
    check(not args.require_anchors or args.cited, "--require-anchors needs --cited")
    check(not args.order or args.cited, "--order needs --cited")
    check(not args.require_order or args.order, "--require-order needs --order")
    def source(host, suffix):
        return read(args.folder / host / ("growth-" + suffix + ".jsonl"))
    cases = source("wasm", "inputs")
    check(cases == source("native", "inputs"), "input matrix")
    if args.chapters:
        expected = {f"sections/{p}/{m}" for p in ("bottom", "auto", "top", "here") for m in ("plain", "safe")}
        check(cases.keys() == expected, "section matrix")
    elif args.cited:
        names = ("implicit early next late repeat alias list heading chain box nested group "
                 "columns formula pair two note note-body default")
        check(cases.keys() == {"cite/" + key for key in names.split()}, "cited picture matrix")
        check(all(bool(row["inspectGrowth"].get("order")) == args.order for row in cases.values()), "order mode")
    elif args.bands:
        expected = {f"keepers/{n}/{mode}/{where}/{p}/{span}"
                    for n in (1, 2, 3) for mode in ("open", "balanced")
                    for where in ("first", "after", "between") for p in ("bottom", "auto", "top", "here")
                    for span in ("column", "page")}
        check(cases.keys() == expected, "successive band matrix")
    elif args.openers or args.paragraph:
        positions = ("paragraph",) if args.paragraph else ("bottom", "auto", "top", "here", "inline")
        expected = {f"keepers/{n}/{mode}/figure/{p}/{span}/{h}"
                    for n in (1, 2, 3) for mode in ("open", "balanced")
                    for p in positions
                    for span in (1, 2, "page") for h in (80, 240)}
        check(cases.keys() == expected, "opening picture matrix")
    else:
        check(len(cases) == 91 and "strips/numbers" in cases, "gap matrix")
    hosts = [source(name, "results") for name in ("wasm", "native")]
    direct, bare = map(read, [args.direct, args.bare])
    check(all(v.keys() == cases.keys() for v in [*hosts, direct, bare]), "case keys")
    before, after, counts, differences = {}, {}, Counter(), {}
    for key in cases:
        for host, rows in zip(("wasm", "native"), hosts):
            check(rows[key]["host"] == host, key)
        a, b = hosts[0][key]["control"], direct[key]["control"]
        check(a == hosts[1][key]["control"], (key, "1.x hosts"))
        check(b == bare[key]["control"], (key, "Rust targets"))
        check(len(a) == len(b) == 2, key)
        before[key], after[key] = digest(a), digest(b)
        for state, left, right in zip(("original", "edit"), a, b, strict=True):
            if args.chapters:
                check(len(left["figures"]) == 8, key)
            elif args.cited:
                anchors = left["anchors"]
                check(len(anchors) == (0 if key == "cite/note" else 2 if key in ("cite/pair", "cite/two") else 1), key)
                check(all((end > start) == (key == "cite/early") for _, start, end in anchors), key)
                check([f["id"] for f in left["figures"]] == [v[0] for v in anchors], key)
                check([v[0] for v in left["warnings"]] == (["paragraphCitedInNote"] if key == "cite/note" else []), key)
                if state == "edit":
                    for field in ("anchors", "warnings"):
                        check(left[field] == [[label, start + 7, end + 7] for label, start, end in a[0][field]], key)
                if args.order:
                    order = left["order"]
                    check([v[0] for v in order] == [v[0] for v in anchors] + ["after"], key)
                    check(all(isinstance(i, int) for _, i in order), key)
                    check(all(i[1] < j[1] for i, j in zip(order, order[1:])), key)
                    check(a[0]["order"] == order, key)
                    if args.require_order:
                        check(order == right["order"], (key, state, "order"))
                if args.require_anchors:
                    check(anchors == right["anchors"], (key, state, "anchors"))
                    check(left["warnings"] == right["warnings"], (key, state, "warnings"))
            elif args.openers or args.paragraph or args.bands:
                check([f["id"] for f in left["figures"]] == ["lamp"], key)
            else:
                check(any(f["id"] == "wide" for f in left["figures"]), key)
            diff = evidence(left, right, counts, args.cited)
            if diff["mismatches"]:
                differences[key + "/" + state] = diff
    reference = dict(inputs=digest(cases), hosts=digest(before))
    if args.before:
        original = json.loads(args.before.read_text())
        check(reference == original["reference"], "changed 1.x input or geometry")
    print(dict(counts))
    out = dict(reference=reference, native=digest(after), counts=counts, differences=differences)
    if args.explain_legends or args.translated_legends:
        check(not args.chapters and not args.openers and not args.paragraph and not args.cited and not args.bands, "use the short controls for the legend proof")
        out["legendArithmetic"] = explain_legends(hosts[0], direct, args.translated_legends)
        print(out["legendArithmetic"])
    if args.check:
        expected = json.loads(args.check.read_text())
        for field, value in out.items():
            check(value == expected[field], ("recorded result", field))
    if not args.smoke:
        out["medians"] = {name: timed(src) for name, src in
                          zip(("wasm", "node", "direct", "bare"), [*hosts, direct, bare])}
        print(out["medians"])
    if args.output:
        check(not args.smoke, "do not record a smoke run")
        with args.output.open("x", encoding="utf-8") as file:
            json.dump(out, file, ensure_ascii=False, indent=2, allow_nan=False)
            file.write("\n")
    if args.require:
        check(not differences, list(differences)[:8])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("folder", "direct", "bare"):
        parser.add_argument(name, type=Path)
    matrix = parser.add_mutually_exclusive_group()
    matrix.add_argument("--chapters", action="store_true")
    matrix.add_argument("--openers", action="store_true")
    matrix.add_argument("--bands", action="store_true")
    matrix.add_argument("--paragraph", action="store_true")
    matrix.add_argument("--cited", action="store_true")
    parser.add_argument("--require-anchors", action="store_true")
    parser.add_argument("--order", action="store_true")
    parser.add_argument("--require-order", action="store_true")
    parser.add_argument("--before", type=Path)
    parser.add_argument("--check", type=Path)
    parser.add_argument("--output", type=Path)
    proof = parser.add_mutually_exclusive_group()
    proof.add_argument("--explain-legends", action="store_true")
    proof.add_argument("--translated-legends", action="store_true")
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--smoke", action="store_true")
    run(parser.parse_args())
