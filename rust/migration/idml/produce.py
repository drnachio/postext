"""Replay the same positioned pages and verify every IDML member, warning and companion."""
import argparse
import hashlib
import json
import platform
import re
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


def arabic_reflow(name, data):
    """Apply only the four paragraph corrections and two measured indents in ADR 536."""
    story = {
        "Stories/Story_u100.xml": b"Heading 1",
        "Stories/Story_u102.xml": b"Body",
        "Stories/Story_u104.xml": b"Body",
        "Stories/Story_u109.xml": b"Footer",
    }.get(name)
    if story:
        tag = b'<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/' + story + b'"'
        if data.count(tag + b">") != 1:
            raise ValueError(f"unexpected 1.x story {name}")
        attrs = b' ParagraphDirection="RightToLeftDirection" Composer="$ID/HL Single Optyca"'
        if name == "Stories/Story_u104.xml":
            attrs += b' FirstLineIndent="103.2252"'
        return data.replace(tag + b">", tag + attrs + b">")
    if name == "Resources/Styles.xml":
        body = re.search(rb'<ParagraphStyle Self="ParagraphStyle/Body"[^>]+>', data)
        if not body:
            raise ValueError("missing 1.x body paragraph style")
        return data[:body.end() - 1] + b' FirstLineIndent="12"' + data[body.end() - 1:]
    return data


def verify(dest, reference, manifest, observed, spec, rtl=False):
    # The frozen policies produce no companions. Require a byte-level
    # companion check before admitting a linked package to this corpus.
    if manifest["links"] or manifest["fonts"]:
        raise ValueError("unexpected external asset in the reference")
    yield from compare(spec["pages"], observed["pages"], "pages")
    if rtl and [w["code"] for w in spec["warnings"]] != ["text.rtl"]:
        raise ValueError("unexpected RTL warning control")
    yield from compare([] if rtl else spec["warnings"], observed["warnings"], "warnings")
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
            if rtl:
                data = arabic_reflow(name, data)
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
    parser.add_argument("--check-rtl", action="store_true", help="require the Arabic reflow corrections in ADR 536")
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
        rtl = args.check_rtl and name == "arabic-reflow"
        if rtl:
            print(name, "verifying the ADR 536 changes against the original members", file=sys.stderr)
        changed = row["sha256"] != frozen[name]["sha256"]
        if changed != rtl or row["display"] != frozen[name]["display"]:
            print(name, "unexpected Rust archive or trace digest", file=sys.stderr)
            count += 1
        for message in verify(dest, archive, manifest, row, spec, rtl):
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
                      "binaryBytes": program.stat().st_size, "checkRtl": args.check_rtl, "fixtures": results}, separators=(",", ":")))


if __name__ == "__main__":
    main()
