"""Verify JS-recorded shorter settings, then time exactly those calls in Rust."""
from argparse import ArgumentParser
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess

PIN = Path(__file__).resolve().parents[1] / "baseline/composed/shorter-breaks.json"


def summarize(samples):
    ordered = sorted(samples)
    if not all(type(v) in (float, int) and math.isfinite(v) and v >= 0 for v in ordered):
        raise ValueError("invalid measurements")
    return [ordered[math.ceil(q * len(ordered) / 100) - 1] for q in (50, 95, 99)]


def collect(rows, calls, labels, results):
    samples = list(map(json.loads, rows.splitlines()))
    for index, (sample, call, label) in enumerate(zip(samples, calls, labels, strict=True)):
        if (sample["id"] != index or sample["breaks"] != call["breaks"]
                or sample["items"] != len(call["items"]) or sample["looseness"] != call["options"]["looseness"]):
            raise ValueError((index, label, "different search"))
        data = results.setdefault(label, dict(items=sample["items"], lines=len(sample["breaks"])))
        for metric in ("times", "requests", "bytes"):
            for name, n in (("cold", 1), ("search", 101)):
                values = sample[metric][name]
                if len(values) != n or metric != "times" and any(type(v) is not int for v in values):
                    raise ValueError((index, label, name, metric))
                data.setdefault(metric, {}).setdefault(name, []).extend(values)


def finish(results):
    for case in results.values():
        for metric in ("times", "requests", "bytes"):
            for name, values in case[metric].items():
                case[metric][name] = summarize(values)
    return results


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("binary", type=Path, nargs="?")
    parser.add_argument("--check", action="store_true", help="only check recorded input and decision identity")
    parser.add_argument("--before", type=Path)
    parser.add_argument("--pairs", type=int, default=1)
    args = parser.parse_args()
    base = json.loads(PIN.read_bytes())
    raw = args.corpus.read_bytes()
    if args.pairs < 1 or hashlib.sha256(raw).hexdigest() != base["sha256"]:
        parser.error("expected a positive run count and the original corpus")
    if args.check:
        if args.binary or args.before or args.pairs != 1:
            parser.error("--check verifies a recording without running a benchmark")
        return
    if not args.binary:
        parser.error("pass a Rust probe or use --check")
    calls = list(map(json.loads, raw.splitlines()))
    labels = list(base["cases"])
    binaries = {"after": args.binary}
    if args.before:
        binaries["before"] = args.before
    results = {key: {} for key in binaries}
    for i in range(args.pairs):
        for key in sorted(binaries, reverse=i % 2 == 0):
            output = subprocess.check_output([binaries[key].resolve(), args.corpus.resolve()], env=dict(os.environ, PATH=""))
            collect(output, calls, labels, results[key])
    print(json.dumps({"pairs": args.pairs, **{k: finish(v) for k, v in results.items()}}, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
