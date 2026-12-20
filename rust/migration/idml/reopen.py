"""Verify the owned Rust document on every exported IDML control."""
import argparse
import hashlib
import json
import platform
import sys
from pathlib import Path
from measure import BASELINE, PROGRAM, compare, digest, read, run


def bytes_view(values):
    data = bytes(values)
    return {"length": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def binary_fields(doc):
    # Host control encoding replaces Uint8Array with its digest record.
    for entry in doc["files"]:
        entry[1] = bytes_view(entry[1])
    stack = [doc]
    while stack:
        at = stack.pop()
        if isinstance(at, dict):
            if "graphic" in at and isinstance(at["graphic"], dict):
                img = at["graphic"]
                if isinstance(img.get("data"), list):
                    img["data"] = bytes_view(img["data"])
            stack.extend(at.values())
        elif isinstance(at, list):
            stack.extend(at)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packages", type=Path, help="frozen IDML files from publish.mjs")
    parser.add_argument("control", type=Path, help="control directory from reopen.mjs")
    parser.add_argument("output", type=Path, help="new directory for Rust models")
    parser.add_argument("--program", type=Path, default=PROGRAM)
    parser.add_argument("--iterations", type=int, default=11)
    args = parser.parse_args()
    if args.iterations < 1:
        parser.error("at least one observation is required")
    program = args.program.resolve()
    out = args.output.resolve()
    out.mkdir()
    controls = [read(BASELINE / f"reopen-{k}.json")["fixtures"] for k in ("native", "wasm")]
    if controls[0].keys() != controls[1].keys():
        raise ValueError("the two controls name different inputs")
    results = {}
    mismatches = 0
    for name in controls[0]:
        src = args.packages / f"{name}.idml"
        target = args.control / f"{name}.model.json"
        for cases in controls:
            if cases[name]["sha256"] != digest(src) or cases[name]["model"]["sha256"] != digest(target):
                raise ValueError(f"{name} control changed")
        dest = out / name
        results[name] = run(program, src, dest, args.iterations, ["--model-only"])
        count = 0
        actual = read(dest / "model.json")
        binary_fields(actual)
        for message in compare(read(target), actual, name):
            if count < 4:
                print(message, file=sys.stderr)
            count += 1
        del actual
        print(name, count, "differences", file=sys.stderr)
        mismatches += count
    if mismatches:
        raise SystemExit(f"{mismatches} mismatches, inspect {out}")
    print(json.dumps({"backend": "rust", "platform": platform.platform(), "iterations": args.iterations,
                      "binaryBytes": program.stat().st_size, "fixtures": results}, separators=(",", ":")))


if __name__ == "__main__":
    main()
