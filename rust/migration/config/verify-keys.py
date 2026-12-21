"""Compare ordered authored-key warnings, typed paths, layout and warm costs."""
import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "baseline/config/keys.ndjson"
PREVIOUS = HERE.parent / "results/config/keys-before.ndjson"


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


def capture(path, expected):
    samples = {}
    actual = rows(path)
    for row in actual:
        if "ms" in row:
            samples[row["name"]] = row.pop("ms")
    if actual != expected:
        raise ValueError(f"{path} differs from the original public checker")
    return samples


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--styles", action="store_true", help="compare additional style controls")
    args = parser.parse_args()
    expected = rows(BASE.with_name("styles.ndjson") if args.styles else BASE)
    wasm, addon = (capture(p, expected) for p in (args.wasm, args.native))
    rust = rows(args.rust)
    if args.require:
        previous = PREVIOUS.with_name("styles-before.ndjson") if args.styles else PREVIOUS
        for old, new in zip(rows(previous), rust, strict=True):
            for phase in ("initial", "edited"):
                assert old[phase]["pages"] == new[phase]["pages"], (new["name"], phase)
            assert old["local"] == new["local"] or not new.get("cost"), new["name"]
    matched = findings = 0
    for host, row in zip(expected, rust, strict=True):
        name = host["name"]
        assert row["name"] == name
        assert row["initial"]["warnings"] == row["edited"]["warnings"]
        good = row["initial"]["warnings"] == host["messages"]
        if args.require:
            assert good, (name, row["initial"]["warnings"], host["messages"])
            assert row["fields"] == host["fields"], name
        matched += good
        findings += len(host["fields"])
        if "cost" in row:
            cost = row["cost"]
            if name in wasm:
                cost["hostCheck"] = {"wasm": wasm[name], "addon": addon[name]}
            print(name, row["local"], *(f"{stage} " + "/".join(f"{sorted(v)[i]:.6f}" for i in [50, 95, 99])
                                       for stage, v in {**cost.get("hostCheck", {}), **cost["times"]}.items()))
    print(f"{matched}/{len(expected)} exact, {findings} expected findings")
    if args.out:
        with args.out.open("x", encoding="utf-8") as file:
            for row in rust:
                print(json.dumps(row, ensure_ascii=False, separators=(",", ":"), allow_nan=False), file=file)


if __name__ == "__main__":
    main()
