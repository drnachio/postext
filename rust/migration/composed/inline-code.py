"""Check text and label geometry, then report edit and composition costs."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import runpy

shared = runpy.run_path(str(Path(__file__).with_name("part-pages.py")))
compare, timings = shared["compare"], shared["timings"]
PINS = [
    "3d6fdd545863b70870f4394af76079070baf06589589a593c3771e5145a1d3c0",
    "5bcc5b0da687d638f54a9d08d350707bda0a7015a548586186ad8a325e54a013",
]


def check(value, error):
    if not value:
        raise ValueError(error)


def records(path, verify=False):
    data = path.read_bytes()
    if verify:
        body = re.sub(rb',"times":\[[0-9eE.,+\-]*\]}\n', b',"times":[]}\n', data)
        lines = body.splitlines(keepends=True)
        check([hashlib.sha256(b"".join(v)).hexdigest() for v in (lines[:75], lines[75:])] == PINS, path)
    rows = [json.loads(row) for row in data.splitlines()]
    result = {r["key"]: r for r in rows}
    check(len(result) == len(rows) == 80, path)
    return result


def main():
    parser = ArgumentParser()
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="store_true")
    args = parser.parse_args()
    control = records(args.wasm, True)
    addon = records(args.addon, True)
    native = records(args.rust)
    check(list(control) == list(addon) == list(native), "control order")
    mismatches, complete, diagnostics = [], [], {}
    counts, matches = Counter(), Counter()
    for key, row in control.items():
        old, new = row["observed"], native[key]["observed"]
        check(old == addon[key]["observed"] and old.keys() == new.keys(), key)
        initial = len(mismatches)
        for k, sequence in old.items():
            counts[k] += len(sequence)
            if finding := compare(sequence, new[k], k):
                mismatches.append([key, *finding])
            else:
                matches[k] += 1
        if initial == len(mismatches):
            complete.append(key)
        if native[key]["issues"]:
            diagnostics[key] = native[key]["issues"]
    check(counts == Counter(words=144, ranges=144, ink=144, chips=150, faces=150), counts)
    costs = timings(control, addon, native)
    if any(row["times"] for row in control.values()) or any("cost" in row for row in native.values()):
        check(set(costs) == {k for k, row in control.items() if row["measure"]}, "missing timings")
    print("Fully matched", len(complete), "/", len(control), "cases with findings", len(diagnostics))
    print("Cases matching each field", {k: matches[k] for k in counts})
    report = dict(controls=counts, matching=matches, complete=complete, firstByField=mismatches,
                  nativeDiagnostics=diagnostics, costs=costs)
    if args.report:
        with args.report.open("x") as f:
            print(json.dumps(report, ensure_ascii=False, indent=2), file=f)
    if args.require:
        check(not mismatches, mismatches[:3])


if __name__ == "__main__":
    main()
