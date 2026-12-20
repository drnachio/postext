"""Replay the same positioned pages and verify every IDML member, warning and companion."""
import argparse
import hashlib
import json
import platform
import sys
import zipfile
from pathlib import Path
from measure import BASELINE, ROOT, compare, digest, read, run

PROGRAM = ROOT / "rust/target/release/examples/idml_write_probe"


def fixtures(action, kinds=("native", "wasm")):
    cases = [read(BASELINE / f"{action}-{k}.json")["fixtures"] for k in kinds]
    if any(c.keys() != cases[0].keys() for c in cases):
        raise ValueError(f"{action} controls cover different fixtures")
    return cases


def controls(displays, packages):
    traces = fixtures("display")
    originals = fixtures("write", ("native", "wasm", "native-repeat"))
    for name in originals[0]:
        base = name.removesuffix("-frames").removesuffix("-reflow")
        trace = displays / f"{base}.json"
        archive = packages / f"{name}.idml"
        manifest = packages / f"{name}.parts.json"
        for cases in traces:
            if cases[base]["sha256"] != digest(trace) or cases[base]["source"] != originals[0][name]["source"]:
                raise ValueError(f"{name} display control changed")
        for cases in originals:
            spec = cases[name]
            if spec["sha256"] != digest(archive) or spec["manifest"] != digest(manifest):
                raise ValueError(f"{name} package control changed")
            if spec["policy"] != originals[0][name]["policy"] or spec["source"] != originals[0][name]["source"]:
                raise ValueError(f"{name} policy or source changed")
        flags = [] if name == base else ["--" + name[len(base)+1:]]
        yield name, trace, archive, read(manifest), flags, originals[0][name]


def verify(dest, reference, manifest, observed, spec):
    # The frozen policies produce no companions. Require a byte-level
    # companion check before admitting a linked package to this corpus.
    if manifest["links"] or manifest["fonts"]:
        raise ValueError("unexpected external asset in the reference")
    for key in ("pages", "warnings"):
        yield from compare(spec[key], observed[key], key)
    yield from compare([], observed["files"], "companions")
    with zipfile.ZipFile(dest) as result, zipfile.ZipFile(reference) as expected:
        names = result.namelist()
        yield from compare(expected.namelist(), names, "members")
        if not names or names[0] != "mimetype" or result.getinfo(names[0]).compress_type != zipfile.ZIP_STORED:
            yield "missing stored first MIME member"
        seen = set(names)
        for part in manifest["parts"]:
            name = part["path"]
            data = expected.read(name)
            if hashlib.sha256(data).hexdigest() != part["sha256"] or len(data) != part["length"]:
                raise ValueError(f"mismatched reference part {name}")
            if name in seen:
                actual = result.read(name)
                if data != actual:
                    at = next((i for i, (a, b) in enumerate(zip(data, actual)) if a != b), min(len(data), len(actual)))
                    yield f"{name} byte {at}, expected {data[at:at+50]!r}, got {actual[at:at+50]!r}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("displays", type=Path, help="frozen inputs from display.mjs")
    parser.add_argument("packages", type=Path, help="control directory from publish.mjs")
    parser.add_argument("output", type=Path, help="new directory for native IDML")
    parser.add_argument("--program", type=Path, default=PROGRAM)
    parser.add_argument("--iterations", type=int, default=101)
    args = parser.parse_args()
    if args.iterations < 1:
        parser.error("at least one observation is required")
    program = args.program.resolve()
    out = args.output.resolve()
    out.mkdir()
    # Unlike host comparison, the Rust reference includes DEFLATE choices.
    # A change in archive bytes needs investigation even for identical XML.
    frozen = read(BASELINE / "write-rust-first.json")["fixtures"]
    results = {}
    mismatches = 0
    for name, trace, archive, manifest, flags, spec in controls(args.displays, args.packages):
        work = out / name
        work.mkdir()
        row = run(program, trace, work, args.iterations, flags)
        dest = out / f"{name}.idml"
        (work / "out.idml").rename(dest)
        work.rmdir()
        row["display"] = row.pop("sha256")
        row["sha256"] = digest(dest)
        row["length"] = dest.stat().st_size
        row["parts"] = len(manifest["parts"])
        row["expanded"] = sum(p["length"] for p in manifest["parts"])
        results[name] = row
        count = 0
        if row["sha256"] != frozen[name]["sha256"] or row["display"] != frozen[name]["display"]:
            print(name, "Rust archive or trace digest changed", file=sys.stderr)
            count += 1
        for message in verify(dest, archive, manifest, row, spec):
            if count < 4:
                print(name, message, file=sys.stderr)
            count += 1
        print(name, row["parts"], "parts,", count, "differences", file=sys.stderr)
        mismatches += count
    if results.keys() != frozen.keys():
        raise ValueError("the two Rust runs cover different publications")
    if mismatches:
        raise SystemExit(f"{mismatches} mismatches, inspect {out}")
    print(json.dumps({"backend": "rust", "platform": platform.platform(), "iterations": args.iterations,
                      "binaryBytes": program.stat().st_size, "fixtures": results}, separators=(",", ":")))


if __name__ == "__main__":
    main()
