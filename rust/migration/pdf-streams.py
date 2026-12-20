"""Measure retained PDF exports. The verifier is external to the Rust process.

Requires Python with wait4 (Unix), zlib and PyMuPDF. Use the same
source checkout to compare released binaries. Store each run in a
new directory, and keep the original directory for the byte comparison.
"""
import argparse
import filecmp
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import zlib

import pymupdf as fitz


def inspect(path, count):
    compressed = 0
    with fitz.open(path) as doc:
        assert len(doc) == count
        for ref in range(1, doc.xref_length()):
            if not doc.xref_is_stream(ref) or doc.xref_get_key(ref, "Filter")[1] != "/FlateDecode":
                continue
            reader = zlib.decompressobj()
            raw = reader.decompress(doc.xref_stream_raw(ref)) + reader.flush()
            assert reader.eof and not reader.unused_data and not reader.unconsumed_tail
            assert raw == doc.xref_stream(ref), (count, ref)
            compressed += 1
        assert compressed >= count
        # The station number distinguishes otherwise similar adjacent pages.
        for n in {0, count // 2, count - 1}:
            assert f"station {n+1}." in doc[n].get_text(), n
    return compressed


def run(program, root, count, rounds, before, reuse):
    path = root / f"stations-{count}.pdf"
    args = [program.resolve(), path, str(count), str(rounds)]
    if reuse:
        args.append("--reuse")
    load = os.getloadavg()[0]
    with subprocess.Popen(args, stdout=subprocess.PIPE, env={"PATH": ""}) as proc:
        result = proc.stdout.read()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError(f"probe returned {proc.returncode}")
    record = json.loads(result)
    record["load"] = [load, os.getloadavg()[0]]
    record["peakRSS"] = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
    if before and not filecmp.cmp(before / path.name, path, shallow=False):
        raise ValueError(f"{path.name} changed bytes")
    assert record["pages"] == count and record["n"] == rounds
    assert record["bytes"] == path.stat().st_size
    assert record.get("reuse", False) == reuse
    if "live" in record:
        assert len(record["live"]) == rounds + record["warmup"] - 1
        for start, peak, held, end, capacity in record["live"]:
            assert peak >= held >= capacity >= record["bytes"]
            assert start <= peak
            if reuse:
                assert held == end
            else:
                assert held - end >= capacity
    else:
        assert record["pagesWithInitial"] == count
        assert record["tables"] == (count + 3) // 4 and record["pictures"] == count // 4
        assert not record["issues"] and not record["exportIssues"]
        assert all(len(record[k]) == rounds for k in ("ms", "calls", "allocated"))
    record["streams"] = inspect(path, count)
    record["sha256"] = hashlib.sha256(path.read_bytes()).hexdigest()
    return record


def quantile(values, p):
    return sorted(values)[math.ceil(len(values) * p / 100) - 1]


def report(row):
    if "live" in row:
        samples = row["live"]
        print(row["pages"], row["n"], row["bytes"], row["capacity"], row["book"], row["first"],
              max(s[1] for s in samples), max(s[3] - s[0] for s in samples), row["end"] - row["book"],
              row["peakRSS"], row["load"], flush=True)
        return
    times = "/".join(format(quantile(row["ms"], p), ".4f") for p in (50, 95, 99))
    print(row["pages"], times, *(quantile(row[k], 50) for k in ("calls", "allocated")),
          row["peakRSS"], row["streams"], row["bytes"], row["load"], flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path)
    parser.add_argument("--before", type=Path)
    parser.add_argument("--reuse", action="store_true", help="reuse a single vector for all measured exports")
    parser.add_argument("--rounds", default=101, type=int)
    parser.add_argument("--pages", nargs="+", type=int, default=[100, 500, 1000, 5000])
    args = parser.parse_args()
    if args.program is None:
        for record in map(json.loads, args.out.read_text().splitlines()):
            report(record)
        return
    args.out.mkdir()
    with (args.out / "times.ndjson").open("x") as output:
        for n in args.pages:
            record = run(args.program, args.out, n, args.rounds, args.before, args.reuse)
            print(json.dumps(record, separators=(",", ":"), allow_nan=False), file=output, flush=True)
            report(record)


if __name__ == "__main__":
    main()
