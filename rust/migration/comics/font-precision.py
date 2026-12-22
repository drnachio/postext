"""Verify the original decimal-font failure, retaining strict layout references."""
import argparse
from pathlib import Path
import json
from audit import check, digest, read, summarize


def run(host, folder):
    files = folder / host
    inputs = read(files / "precision-inputs.jsonl")
    probes = read(files / "precision-results.jsonl")
    check(len(inputs) == 24 and list(inputs) == list(probes), host, "incomplete font probes")
    records = {}
    for key, req in inputs.items():
        result = probes[key]
        check(result["host"] == host and result["count"] == 101, host, key)
        c = result["control"]
        check(c["expected"] == c["advance"] * req["size"] / c["upem"], key)
        check((c["observed"] != c["expected"]) == c["unmeasured"], key, c)
        records[key] = {"request": req, "control": c}
    times = {}
    for name in ("fractional", "integral"):
        times[name] = summarize([p["ms"] for key, p in probes.items()
                                 if (inputs[key]["size"] < 8) == (name == "fractional")], "width")
    return records, times


def widths(path, legacy):
    ref, wasm = run("wasm", path)
    other, node = run("native", path)
    check(ref == other, "different host widths")
    missing = [k for k, r in ref.items() if r["control"]["unmeasured"]]
    check(missing == [k for k, r in ref.items() if legacy and r["request"]["size"] < 8], missing)
    return dict(records=ref, ms=dict(wasm=wasm, node=node), unmeasured=missing)


def plates(path):
    inputs = read(path / "illustrated-inputs.jsonl")
    results = read(path / "illustrated-results.jsonl")
    check(len(inputs) == 562 and list(inputs) == list(results), "incomplete sheets")
    return dict(input=digest(list(inputs.values())),
                reference=digest([(req, results[k]["control"]) for k, req in inputs.items()]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("precision", type=Path)
    parser.add_argument("original", type=Path, help="directory with the original 1.x illustrated inputs and results")
    parser.add_argument("--before", type=Path)
    parser.add_argument("--fixed", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    report = widths(args.precision, True)
    report["plates"] = plates(args.original)
    if args.before:
        saved = json.loads(args.before.read_text())
        for field in ("records", "unmeasured", "plates"):
            check(report[field] == saved[field], field, "original changed")
    if args.fixed:
        check(args.before, "--fixed requires the pre-fix report")
        fixed = widths(args.fixed, False)
        for key, row in report["records"].items():
            new = fixed["records"][key]
            check(row["request"] == new["request"], key, "changed input")
            for field in ("upem", "advance", "expected"):
                check(row["control"][field] == new["control"][field], key, field)
        report = fixed
    print(len(report["records"]), "probes,", len(report["unmeasured"]), "unmeasured", report["ms"])
    if args.output:
        with args.output.open("x") as f:
            json.dump(report, f, ensure_ascii=False, indent=2)
            f.write("\n")


if __name__ == "__main__":
    main()
