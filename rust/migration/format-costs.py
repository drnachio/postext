#!/usr/bin/env python3
"""What each format costs with both commands: time, size of the file and memory.

    python3 rust/migration/format-costs.py POSTEXT_NATIVE BOOK... > costs.md

Each command runs in a new process, the two programs one after the other in
each round, so no cache is kept in memory between runs. The first round is not
counted. TIME is the wall clock and CPU the time of all threads, in
milliseconds, as a median and the slowest of ROUNDS runs (7). MEMORY is the
largest resident size. 1.x runs from its sources with Bun (BUN=path).
"""
import os
import pathlib
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
BUN = os.environ.get("BUN", str(pathlib.Path.home() / ".bun/bin/bun"))
ROUNDS = int(os.environ.get("ROUNDS", 7))
FORMATS = {
    "PDF": ("pdf", "pdf", []),
    "PDF/UA-1": ("pdf", "pdf", ["--pdfua", "1"]),
    "PDF/X-4": ("pdf", "pdf", ["--pdfx", "x4"]),
    "HTML": ("html", "html", []),
    "EPUB, fixed": ("epub", "epub", ["--layout", "fixed"]),
    "EPUB, reflowable": ("epub", "epub", ["--layout", "reflowable"]),
    "Word": ("docx", "docx", []),
    "IDML": ("idml", "idml", []),
    "JATS": ("jats", "xml", []),
    "BITS": ("bits", "xml", []),
    "SCORM": ("scorm", "zip", []),
    "BRF": ("brf", "brf", []),
    "PEF": ("pef", "pef", []),
    "Image of a page": ("image", "png", ["--page", "1"]),
}


def run(command, out):
    start = time.perf_counter()
    child = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd=ROOT)
    error = child.stderr.read()
    _, status, used = os.wait4(child.pid, 0)
    child.returncode = os.waitstatus_to_exitcode(status)
    wall = (time.perf_counter() - start) * 1000
    if child.returncode or not out.exists():
        return error.decode(errors="replace").strip().splitlines()[:1] or [f"exit {child.returncode}"]
    memory = used.ru_maxrss / (1 if sys.platform == "darwin" else 1 / 1024) / 1e6
    return wall, (used.ru_utime + used.ru_stime) * 1000, memory, out.stat().st_size


def main():
    native, *books = sys.argv[1:]
    programs = {"1.x": [BUN, str(ROOT / "packages/postext-cli/src/main.ts")], "native": [str(pathlib.Path(native).resolve())]}
    for book in books:
        print(f"\n`{pathlib.Path(book).stem}`\n")
        print("| Format | Program | Time, median / slowest | CPU, median | Memory, MB | File, bytes |")
        print("| --- | --- | ---: | ---: | ---: | ---: |")
        for name, (command, suffix, options) in FORMATS.items():
            got = {program: [] for program in programs}
            with tempfile.TemporaryDirectory() as folder:
                for step in range(ROUNDS + 1):
                    for program, start in programs.items():
                        out = pathlib.Path(folder) / f"out.{suffix}"
                        out.unlink(missing_ok=True)
                        got[program].append(run([*start, command, str(pathlib.Path(book).resolve()), "-o", str(out), *([] if command == "scorm" else ["--offline"]), *options], out))
            for program, runs in got.items():
                runs = runs[1:]
                bad = next((r for r in runs if isinstance(r, list)), None)
                if bad:
                    print(f"| {name} | {program} | {bad[0][:110]} | | | |")
                    continue
                wall, cpu, memory, size = zip(*runs)
                print(f"| {name} | {program} | {statistics.median(wall):,.0f} / {max(wall):,.0f} | {statistics.median(cpu):,.0f} | {max(memory):,.0f} | {size[-1]:,} |")
            sys.stdout.flush()


main()
