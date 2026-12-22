"""Measure the cost of obtaining the initial snapshot at both revisions."""
import argparse
import json
from math import ceil, isfinite
import os
from pathlib import Path
import re
import subprocess
import sys


def quantiles(series, length):
    if len(series) != length or not all(isfinite(x) and x >= 0 for x in series):
        raise ValueError(f"invalid samples: {series[:5]}")
    values = sorted(series)
    return [values[ceil(p * length / 100) - 1] for p in (50, 95, 99)]


def collect(path, case, count, rounds, result):
    exe = [str(path.resolve()), case, str(count), str(rounds), "--prepare"]
    if sys.platform == "darwin":
        exe = ["/usr/bin/time", "-l", *exe]
    process = subprocess.run(exe, env=dict(os.environ, PATH=""), capture_output=True, text=True)
    if process.returncode:
        raise RuntimeError(process.stderr)
    record = json.loads(process.stdout)
    if (record["pages"], record["rounds"]) != (count, rounds):
        raise ValueError((path, case, count))
    if any(first > total + 0.000002 for first, total in zip(record["first"], record["ms"]["compose"])):
        raise ValueError("first page delay exceeds composition time")
    result.setdefault("first", []).extend(record["first"])
    for metric in ("ms", "requests", "bytes"):
        for stage in ("engineAndFonts", "open", "compose"):
            result.setdefault(metric, {}).setdefault(stage, []).extend(record[metric][stage])
    peak = re.search(r"(\d+)\s+maximum resident set size", process.stderr)
    if peak:
        key = "peakResidentBytesMacOS"
        result[key] = max(result.get(key, 0), int(peak.group(1)))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--folios", action="store_true")
    args = parser.parse_args()
    if args.output.exists() or args.before.samefile(args.after):
        parser.error("supply two different executables and a fresh output path")
    blocks = [3] if args.smoke else [25, 26, 25, 25]
    samples = sum(blocks)
    report = dict(samples=samples, blocks=blocks, warmupsPerBlock=5, percentiles=[50, 95, 99], rows=[])
    cases = ("folio", "folio-columns", "folio-total") if args.folios else ("tail", "tail-columns")
    for count in ([8] if args.smoke else [100, 500, 1000, 5000]):
        for case in cases:
            row = dict(key=case, pages=count, before={}, after={})
            for index, rounds in enumerate(blocks):
                for revision in (("after", "before") if index % 2 else ("before", "after")):
                    collect(getattr(args, revision), case, count, rounds, row[revision])
            for revision in ("before", "after"):
                result = row[revision]
                result["first"] = quantiles(result["first"], samples)
                for metric in ("ms", "requests", "bytes"):
                    result[metric] = {k: quantiles(v, samples) for k, v in result[metric].items()}
                print(count, case, revision, result["first"], result["ms"]["compose"], flush=True)
            report["rows"].append(row)
    with args.output.open("x") as stream:
        print(json.dumps(report, indent=2), file=stream)


if __name__ == "__main__":
    main()
