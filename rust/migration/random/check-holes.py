#!/usr/bin/env python3
"""Exercise text around holes on both faces of a leaf with the installed Rust CLI.

    python3 -B check-holes.py POSTEXT [--seed 1] [--count 60] [--controls]

Each invocation has 15 seconds. Report distance in millimetres as returned by
preflight, including positive proximity warnings. A zero includes a gap rounded
to zero. These deliberately difficult pages can also have other preflight errors.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from documents import case


SEEDS = (1, 31, 123, 997, 2468, 8191, 45901, 2000003)
DIRECTIONS = ("ltr", "rtl", "vertical-rl")


def check(command, directory, seed, index, mode, wrap):
    sample = case("holes", seed, index)
    config = sample["config"]
    if mode == "rtl":
        config.update(direction="rtl", locale="ar")
    elif mode == "vertical-rl":
        config["layout"]["writingMode"] = mode
    if not wrap:
        for shape in config["dieCuts"]["shapes"]:
            shape["wrap"] = False
    project = dict(id="cut", name=sample["key"], version=2, configVersion=29,
                   chapters=[{"file": "test.md", "title": "Example"}],
                   locale=config.get("locale", "en"), config=config, resources=sample["resources"])
    (directory / "preset.json").write_text(json.dumps(project), encoding="utf-8")
    (directory / "test.md").write_bytes(sample["markdown"].encode())
    run = subprocess.run([command, "check", directory, "--preflight", "--offline", "--json"],
                         env={**os.environ, "POSTEXT_THREADS": "1"}, capture_output=True, timeout=15)
    if run.returncode not in (0, 3):
        raise ValueError(f"CLI exited {run.returncode} {run.stderr[:300]!r}")
    result = json.loads(run.stdout)
    if (result["engine"] != "native" or result["exitCode"] != run.returncode
            or result["pages"] < 1 or result["pages"] != result["layout"]["pages"]
            or result["preflight"]["issues"] < 0):
        raise ValueError("Incomplete native preflight")
    issues = [i for i in result["warnings"] if i["kind"] == "preflight.dieCutText"]
    return result["pages"], issues


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", type=Path)
    parser.add_argument("--seed", action="append", type=int)
    parser.add_argument("--count", type=int, default=60)
    parser.add_argument("--controls", action="store_true", help="repeat with wrapping disabled")
    args = parser.parse_args()
    if args.count <= 0:
        parser.error("--count must be positive")
    command = args.command.resolve(strict=True)
    failed = []
    summary = {}
    with tempfile.TemporaryDirectory() as work:
        for wrap in ((True, False) if args.controls else (True,)):
            for mode in DIRECTIONS:
                name = mode if wrap else mode + "-control"
                counts = summary[name] = Counter()
                for seed in args.seed or SEEDS:
                    for index in range(args.count):
                        key = f"{name} {seed}/{index}"
                        try:
                            pages, issues = check(command, Path(work), seed, index, mode, wrap)
                            hits = [i for i in issues if i["data"]["distanceMm"] <= 0]
                        except (subprocess.TimeoutExpired, ValueError, KeyError) as error:
                            failed.append(key)
                            print(key, error, file=sys.stderr)
                            continue
                        counts.update(chapters=1, pages=pages, contact=bool(hits), near=bool(issues and not hits))
                        if wrap and hits:
                            failed.append(key)
                            print(key, hits[0], file=sys.stderr)
    print(json.dumps(dict(summary=summary, failed=failed), sort_keys=True))
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
