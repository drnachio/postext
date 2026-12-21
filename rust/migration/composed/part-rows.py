"""Verify the placed part rows, preserving the original host measurements."""
from argparse import ArgumentParser
import hashlib
import json
from pathlib import Path
import runpy

compare = runpy.run_path(str(Path(__file__).with_name("part-pages.py")))["compare"]
PINS = [
    "8f539f9423d7eac9399748202e3f28f45051f9d0540222b229f5e3aa2df8be46",
    "177e0176c4b49d1d816574bd7599c76c9dea2841df20f800df9cf08a6d5f4744",
]


def check(value, *details):
    if not value:
        raise ValueError(details)


def main():
    parser = ArgumentParser()
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="store_true")
    args = parser.parse_args()
    control = args.wasm.read_bytes()
    check(control == args.addon.read_bytes(), "host difference")
    lines = control.splitlines(keepends=True)
    check([hashlib.sha256(b"".join(v)).hexdigest() for v in (lines[:97], lines[97:])] == PINS, "reference change")
    cases = []
    differences = []
    counts = dict(parts=0, design=0, folio=0)
    diagnostics = {}
    for reference, observed in zip(lines, args.rust.read_bytes().splitlines(), strict=True):
        row, run = json.loads(reference), json.loads(observed)
        name = row["key"]
        check(name == run["key"] and name not in cases, name)
        cases.append(name)
        if run["issues"]:
            diagnostics[name] = run["issues"]
        old, new = row["observed"], run["observed"]
        check(old.keys() == new.keys() == counts.keys(), name)
        for key in counts:
            counts[key] += len(old[key])
            if delta := compare(old[key], new[key], key):
                differences.append([name, *delta])
    check(len(cases) == 125 and counts == dict(parts=110, design=181, folio=424), counts)
    complete = len(cases) - len({d[0] for d in differences})
    print("Fully matched", complete, "/", len(cases), counts)
    print("Native diagnostics", diagnostics)
    print("First differences", differences[:3])
    if args.report:
        with args.report.open("x") as f:
            report = dict(pins=PINS, controls=counts, complete=complete, firstByField=differences,
                          nativeDiagnostics=diagnostics, cases=cases)
            print(json.dumps(report, ensure_ascii=False, indent=2), file=f)
    if args.require:
        check(not differences, differences[:3])
        check(diagnostics == {key: ["unclosedContainer"] * 2 for key in ["frame-open-part", "flow-open-part"]}, diagnostics)


if __name__ == "__main__":
    main()
