"""Preserve original edition selection and compare the physical sheet before pagination."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def read(path):
    return [json.loads(line) for line in path.read_bytes().splitlines()]


def run(args):
    control, node, native = map(read, [args.wasm, args.node, args.rust])
    check(control == node, "original hosts differ")
    paths = {v["file"] for v in control}
    check(len(control) == len(native) == 2445 and len(paths) == 613, "incomplete edition set")
    check(sum(p.endswith(".postext") for p in paths) == 602, "archive inventory")
    check(sum(v["chapters"] for v in control) == 3479, "chapter count")
    changes = []
    for expected, actual in zip(control, native):
        if expected == actual:
            continue
        check(actual | {"trim": expected["trim"]} == expected, (expected, actual))
        changes.append(dict(expected, measured=actual["trim"]))
    report = {
        "reference": hashlib.sha256(args.wasm.read_bytes()).hexdigest(),
        "cases": len(control),
        "presets": dict(Counter(v["sizePreset"] for v in control)),
        "differentFiles": len({v["file"] for v in changes}),
        "differences": changes,
    }
    print(report["reference"], report["cases"], report["differentFiles"], len(changes),
          dict(Counter(v["sizePreset"] for v in changes)))
    if args.before:
        old = json.loads(args.before.read_text())
        check(report["reference"] == old["reference"], "original trim witness changed")
    if args.output:
        with args.output.open("x", encoding="utf-8") as f:
            json.dump(report, f, ensure_ascii=False, indent=2, allow_nan=False)
            f.write("\n")
    if args.check:
        check(report == json.loads(args.check.read_text()), "recorded differences changed")
    if args.require:
        check(not changes, changes[:2])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("wasm", "node", "rust"):
        parser.add_argument(name, type=Path)
    for name in ("before", "output", "check"):
        parser.add_argument("--" + name, type=Path)
    parser.add_argument("--require", action="store_true")
    run(parser.parse_args())
