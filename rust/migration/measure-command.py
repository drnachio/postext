#!/usr/bin/env python3
"""Measure a release command against 1.x in separate processes on macOS or Linux.

    python3 rust/migration/measure-command.py OLD NEW BOOK --runs 21 > timings.json

Both commands read the same local files offline. This comparison never updates
a golden result. Inspect the layout fingerprints before interpreting the times.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time


def measure(binary, args, folder, export):
    if export:
        export.unlink(missing_ok=True)
    with tempfile.TemporaryFile() as output, tempfile.TemporaryFile() as log:
        start = time.perf_counter_ns()
        child = subprocess.Popen([binary, *args], stdout=output, stderr=log, cwd=folder)
        _, status, usage = os.wait4(child.pid, 0)
        elapsed = (time.perf_counter_ns() - start) / 1e6
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode not in ((0, 3) if args[0] == "check" else (0,)):
            log.seek(0)
            raise RuntimeError(f"{binary} {args} failed: {log.read().decode(errors='replace')[-1000:]}")
        row = dict(wallMs=elapsed, peakBytes=usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024))
        if args[0] == "--version":
            return row, None
        output.seek(0)
        report = json.load(output)
    if export:
        with export.open("rb") as pdf:
            if pdf.read(5) != b"%PDF-":
                raise ValueError(f"{binary} did not write a PDF")
        row["pdfBytes"] = export.stat().st_size
    for name in ("total", "layout", "firstPage"):
        if name in report["timings"]:
            row[name + "Ms"] = report["timings"][name]
    # Only check prints line and place fingerprints. PDF reports a
    # page count on the output itself.
    layout = ({"pages": next(o["pages"] for o in report["outputs"] if o["kind"] == "pdf")}
              if export else report["layout"])
    if layout["pages"] < 1:
        raise ValueError(f"{binary} reported an empty book")
    return row, {key: layout.get(key) for key in ("measure", "pages", "lines", "places")}


def summarize(rows):
    def stats(key):
        values = sorted(r[key] for r in rows)
        return {f"p{p}": values[math.ceil(p * len(rows) / 100) - 1] for p in (50, 95, 99)}

    return {key: stats(key) for key in rows[0]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("book", type=Path)
    parser.add_argument("--runs", type=int, default=21)
    args = parser.parse_args()
    if args.runs < 1 or sys.platform not in ("darwin", "linux"):
        parser.error("use a positive run count on macOS or Linux")
    book = args.book.resolve(strict=True)
    bins = {k: getattr(args, k).resolve(strict=True) for k in ("old", "new")}
    if bins["old"].samefile(bins["new"]):
        parser.error("supply two different executables")
    result = dict(platform=platform.platform(), book=book.name, runs=args.runs, binaries={}, cases={})
    for key, path in bins.items():
        version = subprocess.check_output([path, "--version"], text=True).strip()
        result["binaries"][key] = dict(version=version, bytes=path.stat().st_size,
                                       sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    with tempfile.TemporaryDirectory() as folder:
        pdf = Path(folder).resolve() / "book.pdf"
        for name, command in (("start", ["--version"]), ("check", ["check", book, "--offline", "--json"]),
                              ("pdf", ["pdf", book, "--offline", "--json", "-o", pdf])):
            rows = {k: [] for k in bins}
            layouts = {}
            # Warm the filesystem once per binary and alternate execution order.
            for index in range(args.runs + 1):
                for key in (list(bins) if index % 2 == 0 else list(reversed(bins))):
                    row, layout = measure(bins[key], command, folder, pdf if name == "pdf" else None)
                    if layouts.setdefault(key, layout) != layout:
                        raise ValueError(f"unstable layout for {name} with {key}")
                    if index:
                        rows[key].append(row)
            result["cases"][name] = {key: dict(layout=layouts[key], stats=summarize(samples), samples=samples)
                                     for key, samples in rows.items()}
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
