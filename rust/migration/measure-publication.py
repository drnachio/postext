"""Measure completed in-memory exports, allocation requests and RSS.

One isolated process per sample. Only the parent invokes the system's ps.
The output includes raw samples so small sample counts are unambiguous.
"""
import argparse
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

RUST = Path(__file__).resolve().parents[1]
PROGRAM = RUST / "target/release/examples/publication_bench"


def sample(program, pages, fmt):
    memory = {}
    with subprocess.Popen([program.resolve(), str(pages), fmt], cwd=RUST, env={"PATH": ""},
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        for step in ("composed", "exported"):
            if child.stdout.readline().strip() != ("@" + step).encode():
                raise RuntimeError(f"benchmark failed before {step}")
            memory[step + "RSS"] = int(subprocess.check_output(
                ["ps", "-o", "rss=", "-p", str(child.pid)])) * 1024
            child.stdin.write(b"ok\n")
            child.stdin.flush()
        report = json.loads(child.stdout.readline())
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f"benchmark exited with {child.returncode}")
    memory["peakRSS"] = int(usage.ru_maxrss) * (1 if sys.platform == "darwin" else 1024)
    return report | memory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path, default=PROGRAM)
    parser.add_argument("--pages", nargs="+", type=int, default=[100, 500, 1000, 5000])
    parser.add_argument("--formats", nargs="+", default=["fixed", "flow"])
    parser.add_argument("--iterations", type=int, default=3)
    args = parser.parse_args()
    if args.iterations < 1:
        parser.error("at least one sample required")
    results = []
    for fmt in args.formats:
        for pages in args.pages:
            trials = [sample(args.program, pages, fmt) for _ in range(args.iterations)]
            assert len({(t["crc32"], t["bytes"]) for t in trials}) == 1
            results.extend(trials)
            ms = sorted(t["ms"] for t in trials)[len(trials) // 2]
            mib = max(t["peakRSS"] for t in trials) / 2**20
            print(f"{fmt}: {pages} pages, p50 {ms:.2f} ms, peak {mib:.2f} MiB", flush=True)
    with args.out.open("x") as f:
        json.dump({"runtime": platform.platform(), "binaryBytes": args.program.stat().st_size,
                   "iterations": args.iterations, "samples": results}, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
