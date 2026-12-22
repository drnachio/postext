"""Independently replay callout children without changing the original projections."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "composed"))
from anchor_checks import read, digest, check


def run(args):
    inputs = read(args.folder / "wasm" / "mixed-inputs.jsonl")
    controls = read(args.folder / "wasm" / "mixed-results.jsonl")
    check(inputs == read(args.folder / "native" / "mixed-inputs.jsonl"), "original inputs")
    other = read(args.folder / "native" / "mixed-results.jsonl")
    before = json.loads((Path(__file__).resolve().parents[1] / "results" / "heading-recover-before.json").read_text())
    check(before["reference"]["inputs"] == digest(inputs), "frozen inputs")
    original = {k: digest(v["control"]) for k, v in controls.items()}
    check(before["reference"]["control"] == digest(original), "frozen controls")
    check(original == {k: digest(v["control"]) for k, v in other.items()}, "both hosts")
    cases = list(inputs)
    check(len(cases) == 56, cases)
    if args.emit:
        for k in cases:
            print(json.dumps({**inputs[k], "includeChildren": True}, ensure_ascii=False))
        return
    direct, bare = map(read, [args.direct, args.bare])
    check(list(direct) == list(bare) == cases, "case order")
    warnings = read(args.warnings)
    check(list(warnings) == cases, "warning order")
    count = notices = 0
    extras = []
    for k in cases:
        check(direct[k]["control"] == bare[k]["control"], k)
        for i, (x, y) in enumerate(zip(controls[k]["control"], direct[k]["control"], strict=True)):
            check(all(x[name] == y[name] for name in ("pages", "columns", "heads", "slots")), (k, i))
            check(len(x["body"]) == len(y["body"]), (k, i, "line count"))
            for n, (left, right) in enumerate(zip(x["body"], y["body"], strict=True)):
                if k.endswith("/nested") and "flow" not in k and n == 1:
                    # The default note has half a leading of inset, then
                    # one leading of first-line indentation. Reproduce
                    # both addition orders from the measured column.
                    origin = next(c[2]["x"] for c in x["columns"] if c[:2] == left[:2])
                    indent = left[3]["frame"]["height"]
                    pad = indent / 2
                    previous = origin + (pad + indent)
                    physical = (origin + pad) + indent
                    check(left[3]["frame"]["x"] == previous, (k, i, "relative inset"))
                    check(right[3]["frame"]["x"] == physical, (k, i, "absolute inset"))
                    wanted = [*left[:3], {**left[3], "frame": {**left[3]["frame"], "x": physical}}]
                    check(right == wanted, (k, i, right, wanted))
                else:
                    check(left == right, (k, i, left, right))
            expected = warnings[k]["control"][i]
            notices += len(expected)
            actual = y["warnings"]
            check(actual[:len(expected)] == expected, (k, i, expected, actual))
            if actual[len(expected):]:
                extras.append([k, i, actual[len(expected):]])
            if k.endswith("/nested") and "flow" not in k:
                check(y["body"][1][3]["text"] == "A lamp shone across the bay.", (k, i))
                count += 1
    check(count == 6, "missing callout")
    check(notices == 68, notices)
    expected_extras = [["recover/flow/overflow", i, [["frame-overflow", 44, 653], ["raggedLine", 44, 76]]]
                       for i in range(2)]
    check(extras == expected_extras, extras)
    print("112 states, 68 exact slot warnings and six inset addition orders verified.")
    print("Additional native diagnostics", extras)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("direct", nargs="?", type=Path)
    parser.add_argument("bare", nargs="?", type=Path)
    parser.add_argument("warnings", nargs="?", type=Path)
    parser.add_argument("--emit", action="store_true")
    arguments = parser.parse_args()
    if not arguments.emit and not (arguments.direct and arguments.bare and arguments.warnings):
        parser.error("provide both target traces and the slot checks, or --emit")
    run(arguments)
