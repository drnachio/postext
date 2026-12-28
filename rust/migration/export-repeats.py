#!/usr/bin/env python3
"""The first and the next exports of each format in one session.

    python3 rust/migration/export-repeats.py PROGRAM BOOK... > table.md

PROGRAM is the example `export_repeat` of the engine, built with
`--release --all-features`. Each of ROUNDS (7) processes composes the book,
which is not timed, and writes the format six times. Times are in
milliseconds: the median and the slowest. MEMORY is the largest resident size
of the process, with the composition and one kept copy of the file.
"""
import json
import os
import pathlib
import statistics
import subprocess
import sys

ROUNDS = int(os.environ.get("ROUNDS", 7))
FORMATS = ["pdf", "html", "html-reflowable", "epub-fixed", "epub", "docx", "idml", "jats", "bits", "scorm", "brf", "pef"]


def run(command):
    child = subprocess.Popen(command, stdout=subprocess.PIPE)
    out = child.stdout.read()
    _, status, used = os.wait4(child.pid, 0)
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise SystemExit(f"{command} ended with {child.returncode}")
    return json.loads(out), used.ru_maxrss / (1 if sys.platform == "darwin" else 1 / 1024) / 1e6


def main():
    program, *books = sys.argv[1:]
    show = lambda times: f"{statistics.median(times):,.1f} / {max(times):,.1f}"
    for book in books:
        print(f"\n`{pathlib.Path(book).stem}`\n\n| Format | First, median / slowest | Next, median / slowest | Memory, MB | File, bytes |")
        print("| --- | ---: | ---: | ---: | ---: |")
        for name in FORMATS:
            runs = [run([program, book, name]) for _ in range(ROUNDS)]
            first = [r["ms"][0] for r, _ in runs]
            again = [t for r, _ in runs for t in r["ms"][1:]]
            print(f"| {name} | {show(first)} | {show(again)} | {max(m for _, m in runs):,.0f} | {runs[0][0]['bytes']:,} |", flush=True)


main()
