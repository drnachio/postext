"""Verify complete CLI reports and instrumented input providers without rewriting controls."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median

from anchor_checks import check, digest, percentiles


def report(args):
    groups = [json.loads(p.read_text(encoding="utf-8")) for p in (args.wasm, args.node, args.rust)]
    check(all(len(rows) == 58 for rows in groups), "case count")
    counts, matches = Counter(), 0
    cases = []
    for a, b, c in zip(*groups, strict=True):
        times = [r.pop("ms") for r in (a, b, c)]
        check(a == b, (a, b))
        key = a["key"]
        check(key == c["key"], key)
        matches += a == c
        counts.update(name for name in a if a[name] != c[name])
        if args.require:
            check(a == c, (a, c))
        cases.append(dict(key=key, expected=a, actual=c, ms=times))
    check(len({row["key"] for row in cases}) == 58, "keys")
    check(sum(r["expected"]["status"] == 1 for r in cases) == 14, "required file cases")
    commands = dict(exact=matches, differences=counts, reference=digest([r["expected"] for r in cases]),
                    medianMs=[median(c["ms"][i] for c in cases) for i in range(3)], cases=cases)
    print("commands", matches, counts, commands["medianMs"])
    with args.opening.open(encoding="utf-8") as file:
        measurements = [json.loads(line) for line in file]
    check(len(measurements) == 8, "eight open controls")
    expected = [(n, present) for n in (1, 100, 1000, 5000) for present in (True, False)]
    for row, (count, present) in zip(measurements, expected, strict=True):
        check((row["count"], row["supplied"]) == (count, present), "input order")
        for field in ("ms", "requests", "bytes"):
            check(set(row[field]) == {"archive", "provider", "deferred", "parts"}, field)
            row[field] = {k: percentiles(v) for k, v in row[field].items()}
        check(row["reads"] == 4 and row["probes"] == (count if args.require else 0), "provider")
        check(row["issues"] == int(args.require and not present), "missing poster")
        if present:
            print(count, row["ms"]["archive"], row["ms"]["provider"], row["reads"], row["bytesRead"])
    if args.before:
        with args.before.open(encoding="utf-8") as file:
            old = json.load(file)
        check(commands["reference"] == old["commands"]["reference"], "reference client changed")
        for prev, now in zip(old["commands"]["cases"], cases, strict=True):
            if prev["expected"] == prev["actual"]:
                check(prev["actual"] == now["actual"], now["key"])
        for prev, now in zip(old["opening"], measurements, strict=True):
            for key in ("count", "supplied", "archiveBytes", "reads", "bytesRead"):
                check(prev[key] == now[key], (key, prev[key], now[key]))
    with args.output.open("x", encoding="utf-8") as file:
        print(json.dumps(dict(commands=commands, opening=measurements, samples=101, percentiles=[50, 95, 99]),
                         separators=(",", ":"), ensure_ascii=False, allow_nan=False), file=file)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("wasm", "node", "rust", "opening"):
        p.add_argument(name, type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--require", action="store_true")
    p.add_argument("--output", type=Path, required=True)
    report(p.parse_args())
