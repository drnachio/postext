"""Verify the frozen paragraph decisions and pool interleaved release runs."""
from argparse import ArgumentParser
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import subprocess

BASE = Path(__file__).resolve().parents[1] / "baseline/composed/tracking-trials.json"
METRICS = ("times", "requests", "bytes")


def invoke(binary, *flags):
    return subprocess.check_output([binary.resolve(), *flags], env=dict(os.environ, PATH=""))


def merge(rows, pool):
    seen = set()
    for line in rows.splitlines():
        row = json.loads(line)
        key = row.pop("key")
        if key in seen or row["missing"] or row["lines"] != row["naturalLines"] - int(row["choice"] is not None):
            raise ValueError((key, "invalid line, glyph or decision count"))
        seen.add(key)
        group = pool.setdefault(key, {})
        for metric in METRICS:
            for field in ("natural", "compose"):
                samples = row[metric][field]
                if len(samples) != 101 or any(type(n) not in (int, float) or not math.isfinite(n) or n < 0
                                              or metric != "times" and type(n) is not int for n in samples):
                    raise ValueError((key, metric, field))
                group.setdefault(metric, {}).setdefault(field, []).extend(samples)
            del row[metric]
        if group.setdefault("expected", row) != row:
            raise ValueError((key, "differing paragraph outcomes"))
    if seen != set(pool) or len(seen) != 13:
        raise ValueError("incomplete trial series")


def summarize(pool):
    for group in pool.values():
        for metric in METRICS:
            for name, numbers in group[metric].items():
                numbers.sort()
                group[metric][name] = [numbers[math.ceil(q * len(numbers) / 100) - 1] for q in (50, 95, 99)]
    return pool


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--before", type=Path)
    parser.add_argument("--pairs", type=int, default=1)
    args = parser.parse_args()
    if args.pairs < 1:
        parser.error("at least one run required")
    base = json.loads(BASE.read_bytes())
    executables = {"after": args.binary}
    if args.before:
        executables["before"] = args.before
    pools = {tag: {} for tag in executables}
    for path in executables.values():
        scan = invoke(path, "--scan")
        if sha256(scan).hexdigest() != base["scan"] or len(scan.splitlines()) != 786:
            raise ValueError("the width sweep changed")
    for run in range(args.pairs):
        for tag in sorted(executables, reverse=run % 2 == 0):
            merge(invoke(executables[tag]), pools[tag])
            for key, group in pools[tag].items():
                if group["expected"] != base["cases"][key]["expected"]:
                    raise ValueError((key, "decision changed"))
    result = {tag: summarize(pool) for tag, pool in pools.items()}
    print(json.dumps({"samples": 101 * args.pairs, **result}, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
