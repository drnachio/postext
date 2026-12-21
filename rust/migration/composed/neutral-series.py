#!/usr/bin/env python3
"""Compare the verified neutral series across Rust, 1.x WASM and the Node addon."""
import argparse
from collections import defaultdict
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess

from compare import difference

HERE = Path(__file__).resolve().parent
PIN = "c3cfc652f21ad42c1a8bdb20c7447f532c4a3cd63e4db238c165b2099344f239"
KEYS = [(kind, n) for kind in ("prefix", "suffix", "isolated", "words") for n in (128, 512, 2048)]
HOSTS = ("wasm-before", "addon-before", "wasm-after", "addon-after")
RUST = ("rust-before", "rust-after")
SCHEDULE = list(HOSTS) + list(RUST) + list(reversed(RUST)) + list(RUST)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)


def capture(args):
    spec = json.loads((HERE / "named-faces.json").read_bytes())["faces"]
    face = next(f for f in spec if f["family"] == "Noto Naskh Arabic"
                and f["weight"] == 400 and f["style"] == "normal")
    font = args.cache / face["file"]
    require(hashlib.sha256(font.read_bytes()).hexdigest() == face["sha256"], "font mismatch")
    saved = []
    reference = None
    for i, name in enumerate(SCHEDULE):
        if i < len(HOSTS):
            data = args.hosts[i].read_bytes()
        else:
            binary = (args.before, args.after)[RUST.index(name)]
            cmd = [binary.resolve(strict=True), font, "--punctuation"]
            if args.smoke:
                cmd.append("--smoke")
            data = subprocess.check_output(cmd, env=dict(os.environ, PATH=""))
        records = [json.loads(line) for line in data.splitlines()]
        require([(row["key"], row["words"]) for row in records] == KEYS, name)
        geometry = [{k: row[k] for k in ("key", "words", "lines", "contexts", "geometry")} for row in records]
        if i < len(HOSTS):
            require(hashlib.sha256(encode(geometry).encode()).hexdigest() == PIN, f"{name} changed")
        if reference is None:
            reference = geometry
        mismatch = difference(reference, geometry)
        require(not mismatch, f"{name} first difference {mismatch}")
        for row in records:
            del row["geometry"]
            saved.append(dict(host=name, **row))
    return saved


def check(rows, count):
    expected = [(s, k, n) for s in SCHEDULE for k, n in KEYS]
    require([(r["host"], r["key"], r["words"]) for r in rows] == expected, "incomplete run")
    samples = defaultdict(list)
    for r in rows:
        kind, n = r["key"], r["words"]
        require(r["contexts"] == (n if kind in ("prefix", "suffix") else 0), "incomplete probe")
        lines = ([15, 57, 228] if kind == "words" else [9, 33, 129])[(128, 512, 2048).index(n)]
        require(r["lines"] == lines, "line count")
        for field in (("times", "requests", "bytes") if r["host"] in RUST else ("times",)):
            values = r[field]
            require(len(values) == count and all(type(x) in (float, int) and math.isfinite(x) and x >= 0
                                                  for x in values), f"invalid {field}")
            if field != "times":
                require(all(type(x) is int for x in values), f"invalid counter {field}")
            samples[kind, n, r["host"], field].extend(values)

    def stats(host, key):
        seq = sorted(samples[key[0], key[1], host, "times"])
        q = "/".join(f"{seq[math.ceil(p * len(seq) / 100) - 1]:.5f}" for p in (50, 95, 99))
        if host in RUST:
            counters = [samples[key[0], key[1], host, f] for f in ("requests", "bytes")]
            q += " " + "/".join(str(sorted(c)[len(c) // 2]) for c in counters)
        return q

    print("ms p50/p95/p99, Rust median requests/bytes")
    for group in (RUST, HOSTS):
        print(*group)
        for key in KEYS:
            print(*key, *(stats(host, key) for host in group))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path)
    parser.add_argument("--hosts", nargs=4, type=Path, help="1.x WASM, addon, then the rebuilt pair")
    for arg in ("before", "after", "cache"):
        parser.add_argument("--" + arg, type=Path)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    inputs = (args.hosts, args.before, args.after, args.cache)
    if any(inputs) and not all(inputs):
        parser.error("capture needs --hosts, --before, --after and --cache")
    rows = capture(args) if args.hosts else [json.loads(line) for line in args.samples.read_bytes().splitlines()]
    check(rows, 2 if args.smoke else 101)
    if args.hosts:
        with args.samples.open("x") as out:
            for row in rows:
                print(encode(row), file=out)


if __name__ == "__main__":
    main()
