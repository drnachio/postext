"""Capture sequential 1.x WASM, 1.x Node native and direct Rust frame builds.

Keep each release's reference files read-only. A missing page is a failure
even if composing that shorter document takes less time. Recheck recorded
samples without running an engine by omitting the binaries and host inputs.
"""
from argparse import ArgumentParser
import json
import math
import os
from pathlib import Path
import subprocess
import sys
from layout import TIMED, verify_corrected_cut, verify_corrected_initials, verify_corrected_sinks, verify_wrapped_tabs
from receivers import compare as check_receivers
from short_columns import compare as check_columns
from verify import BASE, digest, traces

HERE = Path(__file__).resolve().parent
SUITES = ("modular", "cards", "cells", "foldflow", "pagemarks", "terminal", "refit", "inherit",
          "sideways", "contents", "links", "pictures", "catalog", "labels", "tall", "peers", "obstructed", "ribbons", "ribbonfit", "autosize", "initials", "sinks", "symbols",
          "threadwrap", "splitwrap", "journal", "storyend", "snakes", "aligned")
REPAIRS = {
    "aligned": ("--corrected-tabs", verify_wrapped_tabs),
    "snakes": ("--corrected-columns", lambda target, expected: check_columns("snakes", target, expected)),
    "threadwrap": ("--corrected-receivers", lambda target, _: check_receivers("threadwrap", target, True)),
    "splitwrap": ("--corrected-receivers", lambda target, _: check_receivers("splitwrap", target, True)),
    "links": ("--corrected-cut", verify_corrected_cut),
    "initials": ("--corrected-initials", verify_corrected_initials),
    "sinks": ("--corrected-sinks", verify_corrected_sinks),
}


def read(path):
    return [json.loads(row) for row in traces(path)]


def samples(row, field="ms", stage="compose"):
    values = row[field] if field == "ms" else row[field][stage]
    if len(values) != 101 or not all(type(v) in (float, int) and math.isfinite(v) and v >= 0 for v in values):
        raise ValueError(f"{row['key']} has invalid {field} measurements")
    if field in ("allocations", "bytes") and any(type(v) is not int for v in values):
        raise ValueError(f"{row['key']} has noninteger {field}")
    ordered = sorted(values)
    return tuple(ordered[i] for i in (50, 95, 99))


def write(rows, path):
    with path.open("x", encoding="utf-8") as file:
        for row in rows:
            print(json.dumps(row, separators=(",", ":"), allow_nan=False), file=file)


def measure(name, directory, args):
    for backend in ("wasm", "native"):
        dst = directory / backend
        with (directory / (backend + ".log")).open("xb") as log:
            subprocess.run(
                ["node", HERE / "bound.mjs", args.hosts / backend, dst, "--" + name],
                env=dict(os.environ, POSTEXT_ENGINE=backend, POSTEXT_THREADS="1"),
                stdout=log, check=True,
            )
        # Both inputs and results must match the pinned original. Never
        # promote an experiment's output to a new reference.
        for line in (BASE / (name + ".sha256")).read_text().splitlines():
            expected, file = line.split()
            if name in REPAIRS and file == "expected.ndjson":
                # Each repair must reverse exactly to the original bytes.
                REPAIRS[name][1](dst, expected)
            elif digest((dst / file).read_bytes()) != expected:
                raise ValueError(f"{backend} {file} differs from {name}.sha256")
        write(read(dst / "times.ndjson"), directory / (backend + ".ndjson"))
    if name in ("labels", "catalog", "tall", "peers", "pictures"):
        with (directory / "after-objects.log").open("xb") as log:
            subprocess.run([
                sys.executable, "-B", HERE / "objects.py", args.hosts / "wasm", directory / "wasm",
                args.after.resolve(), "--" + name, "--strict", "--report", directory / "after-objects.json",
            ], stdout=log, check=True)
    baselines = {}
    sweep = []
    order = [("before", args.before), ("after", args.after)]
    for i in range(args.rounds):
        for tag, binary in order:
            prefix = tag if i == 0 else f"{tag}-{i}"
            full = directory / (prefix + "-layout.ndjson")
            diff = directory / (prefix + "-report.json")
            with (directory / (prefix + ".log")).open("xb") as log:
                proc = subprocess.run([
                    sys.executable, "-B", HERE / "layout.py", directory / "wasm", binary.resolve(),
                    "--" + name, "--measure", "--capture", full, "--report", diff,
                    *([REPAIRS[name][0]] if name in REPAIRS else []),
                    *(["--declared-fonts"] if tag == "after" and args.declared_fonts else []),
                ], stdout=log)
            if proc.returncode not in (0, 1) or not diff.exists():
                raise ValueError(f"{prefix} failed before generating a comparison")
            report = json.loads(diff.read_bytes())
            if proc.returncode != int(bool(report["differences"])):
                raise ValueError(f"{prefix} exit status disagrees with reported differences")
            total = len(read(directory / "wasm/inputs.ndjson"))
            if not i:
                print(tag, len(report["matched"]), "/", total, "matching,", len(report["differences"]), "differences")
            if tag == "after" and (len(report["matched"]) != total or proc.returncode):
                raise ValueError(f"{name} candidate failed. Inspect {diff}")
            rows = read(full)
            signature = [(r["key"], r.pop("layout")) for r in rows]
            if signature != baselines.setdefault(tag, signature):
                raise ValueError(f"{prefix} changed layout across repetitions")
            timed = [r for r in rows if r["times"]]
            if not i:
                write(timed, directory / (tag + ".ndjson"))
                if name == "autosize":
                    with (directory / f"edit-{tag}.ndjson").open("xb") as output:
                        subprocess.run([binary.resolve(), "--aliases", HERE / "bound-families.json", "--height-edits"],
                                       input=(directory / "wasm/inputs.ndjson").read_bytes(),
                                       env={"PATH": ""}, stdout=output, check=True)
            if args.rounds > 1:
                sweep.extend(dict(trial=i, version=tag, **r) for r in timed)
        order.reverse()
    if sweep:
        write(sweep, directory / "sweep.ndjson")


def check_heights(rows):
    expected = ("ltr-auto-167", "ltr-bottom-167", "ltr-below-fit", "rtl-beside-fit")
    if tuple(r["key"] for r in rows) != expected:
        raise ValueError("unexpected fitted edit cases")
    for row in rows:
        work = row["work"]
        if len(work) != 101 or not all(len(w) == 4 and all(type(n) is int and n >= 0 for n in w) for w in work):
            raise ValueError("invalid work counters")
        times = []
        for stage in ("edit", "caret", "hit"):
            for field in ("times", "allocations", "bytes"):
                values = samples(row, field, stage)
                if field == "times":
                    times.append("/".join(f"{n:.6f}" for n in values))
        print(row["key"], *times)


def check_sweep(name, directory, rounds):
    runs = read(directory / "sweep.ndjson")
    keys = TIMED[name]
    if len(runs) != 2 * len(keys) * rounds:
        raise ValueError("incomplete alternating sweep")
    data = {}
    for i, row in enumerate(runs):
        block, at = divmod(i, len(keys))
        trial, slot = divmod(block, 2)
        version = ("before", "after")[(trial + slot) % 2]
        if (row["trial"], row["version"], row["key"]) != (trial, version, keys[at]):
            raise ValueError("unexpected version, trial or input order")
        for field in ("times", "allocations", "bytes"):
            samples(row, field)
            data.setdefault((keys[at], version, field), []).extend(row[field]["compose"])

    def report(key, tag):
        def quantile(field, pct):
            items = sorted(data[key, tag, field])
            return items[math.ceil(pct * len(items) / 100) - 1]
        times = "/".join(f"{quantile('times', p):.5f}" for p in (50, 95, 99))
        return f"{times} {quantile('allocations', 50)}/{quantile('bytes', 50)}"

    print("Alternating releases,", rounds * 101, "samples per release, ms p50/p95/p99 and requests/bytes")
    for key in keys:
        print(key, report(key, "before"), report(key, "after"))


def check(name, directory):
    paths = [directory / (tag + ".ndjson") for tag in ("wasm", "native", "before", "after")]
    rows = [read(path) for path in paths]
    for path, data in zip(paths, rows, strict=True):
        if tuple(r["key"] for r in data) != TIMED[name]:
            raise ValueError(f"unrecognized cases or order in {path}")
    table = []
    for a, b, old, new in zip(*rows, strict=True):
        times = (samples(a), samples(b), samples(old, "times"), samples(new, "times"))
        table.append((a["key"], *("/".join(f"{n:.4f}" for n in group) for group in times),
                      *(f"{samples(r, 'allocations')[0]}/{samples(r, 'bytes')[0]}" for r in (old, new))))
    print(name, "ms p50/p95/p99 and median requests/bytes")
    print("case  WASM  Node  before  after  allocations before  allocations after")
    for row in table:
        print(*row)
    if name == "autosize":
        for tag in ("before", "after"):
            print(tag, "edit, caret, hit in ms p50/p95/p99")
            check_heights(read(directory / f"edit-{tag}.ndjson"))


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=SUITES)
    parser.add_argument("directory", type=Path, help="new destination or saved sample directory")
    parser.add_argument("--hosts", type=Path, help="original wasm and native input directories")
    parser.add_argument("--before", type=Path, help="older composed_layout release example")
    parser.add_argument("--after", type=Path, help="candidate composed_layout release example")
    parser.add_argument("--declared-fonts", action="store_true", help="limit the candidate to its publication cascade")
    parser.add_argument("--rounds", type=int, default=1, help="alternate the order of the two Rust executables")
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    binaries = (args.before, args.after, args.hosts)
    if any(binaries):
        if not all(binaries):
            parser.error("--hosts, --before and --after must be used together")
        args.directory.mkdir(parents=True)
        measure(args.suite, args.directory, args)
    check(args.suite, args.directory)
    if args.rounds > 1:
        check_sweep(args.suite, args.directory, args.rounds)


if __name__ == "__main__":
    main()
