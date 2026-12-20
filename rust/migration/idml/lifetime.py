"""Distinguish live allocations, transient peaks and OS residency on repeated reads."""
import argparse
import json
import os
import platform
import subprocess
import sys
from pathlib import Path
from measure import BASELINE, ROOT, digest, read


def measure(binary, source, iterations, retain):
    rows = []
    cmd = [binary, source, str(iterations)] + (["--retain"] if retain else [])
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, env={"PATH": ""}) as proc:
        def reply():
            proc.stdin.write("ok\n")
            proc.stdin.flush()

        def resident():
            return 1024 * int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(proc.pid)]))
        if proc.stdout.readline() != "ready\n":
            raise ValueError("could not load input")
        baseline = resident()
        reply()
        for i in range(iterations):
            sequence, live, peak, after = map(int, proc.stdout.readline().split())
            if sequence != i + 1 or peak < live or (after and (not retain or sequence == iterations)):
                raise ValueError(f"unreleased allocation at read {sequence}: {after}")
            rows.append(dict(live=live, peak=peak, after=after, resident=resident()))
            reply()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError(f"probe returned {proc.returncode}")
    print("retain" if retain else "drop", "first", rows[0], "last", rows[-1], file=sys.stderr)
    return dict(rows=rows, baseline=baseline, peakKiB=int(usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packages", type=Path)
    parser.add_argument("--case", default="pages-5000")
    parser.add_argument("--iterations", type=int, default=101)
    parser.add_argument("--program", type=Path, default=ROOT / "rust/target/release/examples/idml_lifetime")
    args = parser.parse_args()
    if args.iterations < 1:
        parser.error("at least one observation is required")
    source = args.packages / (args.case + ".idml")
    sha = digest(source)
    for k in ("native", "wasm"):
        if sha != read(BASELINE / f"write-{k}.json")["fixtures"][args.case]["sha256"]:
            raise ValueError("writer control changed")
    result = dict(platform=platform.platform(), case=args.case, sha256=sha, iterations=args.iterations)
    for retain in (True, False):
        result["retain" if retain else "drop"] = measure(args.program.resolve(), source, args.iterations, retain)
    print(json.dumps(result, separators=(",", ":")))


if __name__ == "__main__":
    main()
