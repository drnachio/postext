"""Measure transferring a parsed book into the native engine."""
import argparse
import json
import platform
import sys
from pathlib import Path
from idml.measure import PROGRAM, digest, read, run_job

BASELINE = Path(__file__).parent / "baseline/project-parts-provider.json"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--program", type=Path, default=PROGRAM.with_name("project_parts"))
    parser.add_argument("--mode", choices=("provider", "direct"), default="provider")
    parser.add_argument("--iterations", type=int, default=101)
    args = parser.parse_args()
    args.output.mkdir()
    rows = {}
    for n in (100, 500, 1000, 5000):
        dest = args.output / f"{n}.postext"
        row = run_job(args.program, str(n), dest, args.iterations, (args.mode,))
        row["sha256"] = digest(dest)
        if args.mode == "direct" or BASELINE.is_file():
            if row["sha256"] != read(BASELINE)["cases"][str(n)]["sha256"]:
                raise ValueError(f"{n} chapters: project byte mismatch")
        times = sorted(row["samples"]["adopt"])
        print(n, [times[int(q * (len(times) - 1))] for q in (.5, .95, .99)],
              *(sorted(row[k]["adopt"])[len(times)//2] for k in ("allocationRequests", "allocatedBytes")),
              row["resident"], row["peakKiB"], row["sourceBytes"], file=sys.stderr)
        rows[n] = row
    print(json.dumps({"mode": args.mode, "iterations": args.iterations, "machine": platform.machine(),
                      "programBytes": args.program.stat().st_size, "cases": rows}, separators=(",", ":")))


if __name__ == "__main__":
    main()
