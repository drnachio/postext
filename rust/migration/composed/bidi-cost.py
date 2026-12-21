"""Measure the Rust classifier, then replay pinned direction cases across hosts.

Run from rust/ after building bidi_cost, directions, the Node addon and
the embedded WASM module. Pass --bin to use another examples directory.
Without --record, check and summarize existing captures on disk.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import math
import os
import subprocess
import sys

HERE = Path(__file__).resolve().parent
BASE = HERE.parents[0] / "baseline" / "composed"
PROFILES = ["price", "isolate", "arabic", "vertical", "long", "unpaired"]
OPS = ["scalar", "fresh", "warm", "resolve-new", "resolve"]


def load(path):
    rows = list(map(json.loads, path.read_text().splitlines()))
    assert rows and len(set(r["key"] for r in rows)) == len(rows)
    return rows


def summary(data, repeat):
    assert len(data) == 101 and all(math.isfinite(x) and x >= 0 for x in data)
    return "/".join(f"{sorted(data)[i]*1e6/repeat:.1f}" for i in [50, 95, 99])


def capture(folder, binaries):
    folder.mkdir()
    with (folder / "rust.ndjson").open("xb") as f:
        subprocess.run([binaries / "bidi_cost"], stdout=f, check=True, env={"PATH": ""})
    for host in ("wasm", "native"):
        with (folder / f"{host}.ndjson").open("xb") as f:
            subprocess.run(["node", HERE / "directions.mjs", "--measure"], stdout=f, check=True,
                           env=dict(os.environ, POSTEXT_ENGINE=host, POSTEXT_THREADS="1"))
    with (folder / "wasm.ndjson").open("rb") as source, (folder / "lines.ndjson").open("xb") as f:
        subprocess.run([binaries / "directions", "--measure"], stdin=source, stdout=f, check=True, env={"PATH": ""})


def observations(rows):
    return [{k: v for k, v in r.items() if k not in ("times", "allocations", "bytes", "requests")} for r in rows]


def line_costs(lines, original):
    # directions.rs names its allocation counts requests. Preserve every
    # row and report performance separately from equality of glyphs.
    for candidate, previous in zip(lines, original, strict=True):
        for op in ("cold", "retained"):
            if not candidate["times"]:
                assert not previous["times"]
                continue
            def measured(r):
                t = summary(r["times"][op], 1)
                counts = []
                for key in ("requests", "bytes"):
                    values = r[key][op]
                    assert len(values) == 101 and all(isinstance(x, int) and x >= 0 for x in values)
                    counts.append(sorted(values)[50])
                return [t, *counts]
            print(candidate["key"], op, *measured(previous), "->", *measured(candidate))


def report(folder, before):
    rows = load(folder / "rust.ndjson")
    assert [r["key"] for r in rows] == PROFILES
    if before:
        assert observations(rows) == observations(load(before / "rust.ndjson"))
    for host in ("wasm", "native", "lines"):
        lines = load(folder / f"{host}.ndjson")
        if host != "lines":
            assert observations(lines) == observations(load(BASE / f"directions-{host}.ndjson"))
        if before:
            original = load(before / f"{host}.ndjson")
            assert observations(lines) == observations(original), host + " output changed"
            if host == "lines":
                line_costs(lines, original)
    subprocess.run([sys.executable, "-B", HERE / "directions.py", folder / "lines.ndjson",
                    "--wasm", folder / "wasm.ndjson", "--native", folder / "native.ndjson"], check=True)
    print("Nanoseconds per paragraph or scalar pass. Median allocation count and requested bytes per call.")
    for row in rows:
        n = row["repeat"]
        assert set(row["times"]) == set(OPS)
        for op in OPS:
            amounts = []
            for field in ("allocations", "bytes"):
                recorded = row[field][op]
                assert len(recorded) == 101 and all(isinstance(x, int) and x >= 0 for x in recorded)
                amounts.append(sorted(recorded)[50]/n)
            print(row["key"], row["units"], op, summary(row["times"][op], n), *amounts)
    for host in ("wasm", "native"):
        for r in load(folder / f"{host}.ndjson"):
            if r["times"]:
                print(host, r["key"], "resolve", summary(r["times"]["resolve"], 1))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--record", action="store_true")
    parser.add_argument("--bin", type=Path, default=Path("target/release/examples"))
    parser.add_argument("--before", type=Path)
    opt = parser.parse_args()
    if opt.record:
        capture(opt.folder, opt.bin.resolve())
    report(opt.folder, opt.before)
