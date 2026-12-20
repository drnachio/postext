"""Convert trusted Word fixtures to new projects. No modification of inputs."""
import argparse
import collections
import json
import math
import os
from pathlib import Path
import subprocess
import time
import zipfile


def record(args):
    out = args.output.resolve()
    out.mkdir()
    host = args.host
    env = {"PATH": ""} if host == "rust" else {**os.environ, "POSTEXT_ENGINE": host}
    exe = args.executable.resolve(strict=True)
    records = []
    for source in sorted(args.inputs.glob("*.docx")):
        name = source.stem
        target = out / (name + ".postext")
        command = [str(exe), "import-docx", str(source.resolve()), "--no-auto-thumbnail",
                   "--json", "-o", target.name]
        times, first = [], None
        # Always include all fixtures once, independently of timing selection.
        timed = not args.case or name in args.case
        for _ in range(args.samples if timed else 1):
            start = time.perf_counter_ns()
            result = subprocess.run(command, cwd=out, env=env, capture_output=True)
            wall = (time.perf_counter_ns() - start) / 1e6
            if result.returncode:
                raise RuntimeError(f"{name}: {result.stderr[:512]!r} {result.stdout[:512]!r}")
            info = json.loads(result.stdout)
            assert info["ok"] and not info["exitCode"]
            if first is None:
                first = target.read_bytes()
                (out / (name + ".json")).write_bytes(result.stdout)
            else:
                assert first == target.read_bytes(), name
            timing = info["timings"]
            times.append([wall, timing["total"], timing["read"], timing["convert"]])
        wall = sorted(t[0] for t in times)
        row = dict(id=name, bytes=len(first), chapters=info["chapters"],
                   verdict=info["report"]["verdict"], samples=times)
        if len(times) >= 100:
            for q in (50, 95, 99):
                row[f"p{q}"] = wall[math.ceil(q * len(wall) / 100) - 1]
        print(name, row["bytes"], len(times), round(wall[len(wall)//2], 3), flush=True)
        records.append(row)
    assert records and set(args.case) <= {r["id"] for r in records}
    (out / "timings.json").write_text(json.dumps(dict(host=host, times=records)) + "\n", encoding="utf-8")


def inspect(path):
    report = json.loads(path.with_suffix(".json").read_bytes())
    with zipfile.ZipFile(path) as book:
        names = book.namelist()
        assert len(set(names)) == len(names) and not book.testzip()
        manifest = json.loads(book.read("preset.json"))
        return dict(report=report["report"], tracking=report.get("styleTracking"), warnings=report["warnings"],
                    chapters=report["chapters"], manifest=manifest,
                    contents={name: book.read(name) for name in names if name != "preset.json"})


def compare(args):
    counts = collections.Counter()
    paths = sorted(args.reference.glob("*.postext"))
    assert paths and [p.name for p in paths] == sorted(p.name for p in args.candidate.glob("*.postext"))
    for source in paths:
        a, b = inspect(source), inspect(args.candidate / source.name)
        for key in a:
            if a[key] == b[key]:
                continue
            counts[key] += 1
            if isinstance(a[key], dict) and isinstance(b[key], dict):
                details = sorted(k for k in a[key].keys() | b[key].keys() if a[key].get(k) != b[key].get(k))
            else:
                details = [a[key], b[key]]
            print(json.dumps(dict(id=source.stem, field=key, details=details)))
    print(json.dumps(dict(documents=len(paths), differences=counts)))
    return int(bool(counts))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("record")
    run.add_argument("executable", type=Path)
    run.add_argument("host", choices=("wasm", "native", "rust"))
    run.add_argument("inputs", type=Path)
    run.add_argument("output", type=Path)
    run.add_argument("--samples", type=int, default=1)
    run.add_argument("--case", action="append", default=[])
    diff = commands.add_parser("compare")
    diff.add_argument("reference", type=Path)
    diff.add_argument("candidate", type=Path)
    options = parser.parse_args()
    if options.command == "compare":
        raise SystemExit(compare(options))
    if options.samples < 1:
        parser.error("--samples must be positive")
    record(options)
