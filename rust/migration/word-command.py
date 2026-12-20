"""Record and compare the Word command in a fresh directory per build.

Each invocation is a new process. Pass only a trusted local executable.
The reference directories and all files in them are read-only inputs.
"""
import argparse
import base64
import collections
import json
import math
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import time
import xml.etree.ElementTree as ET
import zipfile
import zlib

ROOT = Path(__file__).resolve().parents[2]
SHORT = """---
title: Stories
author: Rosa
---

# Day

One **small** light 🏮.

A [reference](https://example.net).
"""
W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"
DESIGNS = ("semantic", "formatted", "facsimile")


def inspect(path):
    with zipfile.ZipFile(path) as book:
        assert len(set(book.namelist())) == len(book.namelist()) and not book.testzip()
        body = ET.fromstring(book.read("word/document.xml"))
        data = ET.fromstring(book.read("customXml/item1.xml"))
        review = json.loads(zlib.decompress(base64.b64decode(data.text), -15))
        fonts = ET.fromstring(book.read("word/fontTable.xml"))
        names = {}
        if "word/_rels/fontTable.xml.rels" in book.namelist():
            names = {node.get("Id"): node.get("Target") for node in
                     ET.fromstring(book.read("word/_rels/fontTable.xml.rels"))}
        faces = {}
        for family in fonts.iter(W + "font"):
            for face in family:
                if face.tag.startswith(W + "embed"):
                    slot = (family.get(W + "name"), face.tag.removeprefix(W))
                    assert slot not in faces
                    faces[slot] = (face.get(W + "fontKey"), book.read("word/" + names[face.get(R + "id")]))
        assert len(faces) == sum(n.endswith(".odttf") for n in book.namelist())
        links = {node.get("Id"): node.get("Target") for node in
                 ET.fromstring(book.read("word/_rels/document.xml.rels"))}
        # Keep the raw snapshot for measuring format and timestamp differences.
        return dict(text=[t.text for t in body.iter(W + "t")],
                    links=[(links.get(h.get(R + "id")), h.get(W + "anchor"),
                            "".join(t.text or "" for t in h.iter(W + "t"))) for h in body.iter(W + "hyperlink")],
                    chapters=review["chapters"], sources=review["snapshot"]["chapters"],
                    cells=sum(1 for _ in body.iter(W + "tc")),
                    fragments=review["fragments"], faces=faces,
                    media=sorted(n for n in book.namelist() if n.startswith("word/media/")),
                    resources=review["snapshot"].get("resources", {}))


def resource_fields(a, b, parent=""):
    """Diagnose missing and altered values without excluding generated dates."""
    for key in sorted(a.keys() | b.keys()):
        path = f"{parent}/{key}"
        if key not in a:
            yield path, "added"
        elif key not in b:
            yield path, "missing"
        elif isinstance(a[key], dict) and isinstance(b[key], dict):
            yield from resource_fields(a[key], b[key], path)
        elif a[key] != b[key]:
            yield path, "changed"


def compare(before, after):
    differences = collections.Counter()
    count = 0
    for reference in sorted(before.glob("*.docx")):
        filename = reference.name
        a, b = inspect(reference), inspect(after / filename)
        count += 1
        for field in a:
            if a[field] != b[field]:
                differences[field] += 1
                if field == "resources":
                    print(json.dumps(dict(id=filename, field=field, paths=dict(resource_fields(a[field], b[field])))))
                    continue
                print(json.dumps(dict(id=filename, field=field,
                                      expected=len(a[field]), observed=len(b[field]))
                                 if isinstance(a[field], (dict, list)) else
                                 dict(id=filename, field=field, expected=a[field], observed=b[field])))
    assert count == 12, "expected two inputs, three designs, two embedding policies"
    print(json.dumps(dict(count=count, differences=differences)))
    # Strict by design. Investigate remaining fields, including metadata.
    return int(bool(differences))


def run(args):
    out = args.output.resolve()
    out.mkdir()
    (out / "short.md").write_text(SHORT, encoding="utf-8")
    shutil.copyfile(ROOT / "docs/examples/open-bundle/lantern.postext", out / "lantern.postext")
    host = args.host
    env = {"PATH": ""} if host == "rust" else {**os.environ, "POSTEXT_ENGINE": host}
    exe = args.executable.resolve(strict=True)
    records = []
    for source in ("short.md", "lantern.postext"):
        for design in DESIGNS:
            for embed in (False, True):
                stem = f"{Path(source).stem}-{design}-{'embedded' if embed else 'external'}"
                target = out / (stem + ".docx")
                cmd = [str(exe), "docx", source, "--variant", design, "--offline",
                       "--json", "-o", target.name]
                if not embed:
                    cmd.append("--no-embed-fonts")
                times, raw = [], None
                for attempt in range(args.samples):
                    start = time.perf_counter_ns()
                    result = subprocess.run(cmd, check=True, capture_output=True, cwd=out, env=env)
                    wall = (time.perf_counter_ns() - start) / 1e6
                    result = json.loads(result.stdout)
                    report = result["outputs"][0]
                    assert result["ok"] and report["variant"] == design and report["kind"] == "docx"
                    assert report["bytes"] == target.stat().st_size
                    assert ("pages" in report) == (design == "facsimile")
                    if not attempt:
                        raw = target.read_bytes()
                        facts = inspect(target)
                        assert len(facts["sources"]) == (2 if source.endswith(".postext") else 1)
                        if not embed or design == "semantic":
                            assert not facts["faces"]
                    elif host == "rust":
                        assert target.read_bytes() == raw, stem
                    times.append([wall, result["timings"]["total"], result["timings"]["docx"]])
                wall = sorted(t[0] for t in times)
                rank = lambda q: wall[math.ceil(q * len(wall)) - 1]
                row = dict(id=stem, bytes=len(raw), faces=len(facts["faces"]), cells=facts["cells"],
                           warnings=[w["kind"] for w in result["warnings"]], samples=times,
                           p50=statistics.median(wall), p95=rank(.95), p99=rank(.99))
                records.append(row)
                print(stem, row["bytes"], row["faces"], round(row["p50"], 3), flush=True)
    (out / "timings.json").write_text(json.dumps(dict(host=host, times=records)) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    record = commands.add_parser("record")
    record.add_argument("executable", type=Path)
    record.add_argument("host", choices=("wasm", "native", "rust"))
    record.add_argument("output", type=Path)
    record.add_argument("--samples", type=int, default=1)
    diff = commands.add_parser("compare")
    diff.add_argument("reference", type=Path)
    diff.add_argument("candidate", type=Path)
    args = parser.parse_args()
    if args.command == "compare":
        raise SystemExit(compare(args.reference, args.candidate))
    if args.samples < 1:
        parser.error("--samples must be positive")
    run(args)
