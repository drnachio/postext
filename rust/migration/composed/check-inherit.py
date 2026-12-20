"""Check effective declarations and inheritance findings without measuring layout."""
from argparse import ArgumentParser
import json
import math
from pathlib import Path
import subprocess
from verify import BASE, digest, traces


def compare(location, expected, actual):
    # JSON object property order is immaterial. Booleans and numbers are distinct.
    if isinstance(expected, dict) and isinstance(actual, dict):
        return [v for k in sorted(expected.keys() | actual.keys())
                for v in (compare(location + "/" + k, expected[k], actual[k])
                          if k in expected and k in actual else [location + "/" + k])]
    if isinstance(expected, list) and isinstance(actual, list) and len(expected) == len(actual):
        return [v for i, (x, y) in enumerate(zip(expected, actual, strict=True))
                for v in compare(f"{location}/{i}", x, y)]
    if isinstance(expected, bool) != isinstance(actual, bool) or expected != actual:
        return [location]
    return []


def summary(row, field, operation):
    values = row[field][operation]
    assert len(values) == 101 and all(math.isfinite(v) and v >= 0 for v in values)
    values = sorted(values)
    return "/".join(f"{values[i]:.5f}" for i in [50, 95, 99]) if field == "times" else values[50]


def main():
    parser = ArgumentParser()
    parser.add_argument("controls", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--measure", type=Path)
    parser.add_argument("--capture", type=Path)
    opt = parser.parse_args()
    for name in ("inherit", "inherit-styles"):
        for line in (BASE / f"{name}.sha256").read_text().splitlines():
            expected, path = line.split()
            assert digest((opt.controls / path).read_bytes()) == expected, path
    command = [opt.binary.resolve()]
    if opt.measure:
        command.append("--measure")
    with (opt.controls / "inputs.ndjson").open("rb") as source:
        data = subprocess.run(command, env={"PATH": ""}, stdin=source, stdout=subprocess.PIPE, check=True).stdout
    if opt.capture:
        with opt.capture.open("xb") as file:
            file.write(data)
    failed = []
    timings = []
    declarations = issues = cases = 0
    for a, b in zip(traces(opt.controls / "styles.ndjson"), data.rstrip(b"\n").split(b"\n"), strict=True):
        left, right = json.loads(a), json.loads(b)
        key = left["key"]
        assert key == right["key"]
        cases += 1
        declarations += len(left["styles"])
        issues += len(left["issues"])
        differences = compare("/styles", left["styles"], right["styles"])
        differences.extend(compare("/issues", left["issues"], right["issues"]))
        if differences:
            failed.append(key)
            print(key, len(differences), "differences", differences[:4])
        if right["times"]:
            for operation in ("open", "resolve", "retained"):
                print(key, operation, *(summary(right, field, operation) for field in ("times", "allocations", "bytes")))
            timings.append({k: right[k] for k in ("key", "times", "allocations", "bytes")})
    if opt.measure:
        assert [r["key"] for r in timings] == ["frame-chain", "nested-list", "frame-long"]
        with opt.measure.open("x", encoding="utf-8") as file:
            for row in timings:
                print(json.dumps(row, separators=(",", ":"), allow_nan=False), file=file)
    print(cases - len(failed), "/", cases, "matches across", declarations, "declarations and", issues, "issues")
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
