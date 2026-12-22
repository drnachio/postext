"""Audit complete sheets, with a second isolated replay for the two power deltas."""
import argparse
from decimal import Decimal, localcontext
import json
from pathlib import Path
from audit import check, digest, read, fields
from collections import Counter


def both(path):
    js = json.loads((path / "wasm" / "fit.json").read_text())
    other = json.loads((path / "native" / "fit.json").read_text())
    check(js == other, "different JS probes", path)
    return js


def rounded_power(x, y):
    x, y = Decimal(x), Decimal(y)
    with localcontext() as ctx:
        ctx.prec = 65
        result = float(x ** y)
        ctx.prec = 110
        check(float(x ** y) == result, "ambiguous power", x, y)
    return result


def operations(records):
    result = []
    for r in records["proofs"]:
        base = r["candidates"][0]
        check(all(p == base for p in r["candidates"]), "ambiguous support point")
        n, power = r["n"], base["powered"]
        check(r["b0"] * rounded_power(4, r["i"] / 90) == r["best"]["b"], "height")
        check(base["dx"] / base["denominator"] == r["best"]["a"], "width")
        # Work forwards from the original values and stop at the first
        # operation that differs. Test its effect in the second JS run.
        for x, y, old in [(base["qy"], n, power), (1 - power, 1 / n, base["denominator"])]:
            rounded = rounded_power(x, y)
            if rounded != old:
                result.append(dict(key=r["key"], itemId=r["itemId"], x=x, y=y, old=old, rounded=rounded))
                break
    check(len(result) == len(records["proofs"]) == 2, "expected two distinct operations")
    return result


def scalars(original, rust, path=()):
    if original == rust:
        return
    if isinstance(original, list) and isinstance(rust, list):
        for i, (x, y) in enumerate(zip(original, rust, strict=True)):
            yield from scalars(x, y, path + (str(i),))
    elif isinstance(original, dict) and isinstance(rust, dict) and original.keys() == rust.keys():
        for key in original:
            yield from scalars(original[key], rust[key], path + (key,))
    else:
        check(type(original) is float and type(rust) is float, "different structure", path)
        yield {"path": ".".join(path), "original": original, "rust": rust}


def verify(args, proofs, changes):
    root = args.sheets
    inputs = read(root / "wasm/illustrated-inputs.jsonl")
    old = read(root / "wasm/illustrated-results.jsonl")
    native = read(args.direct)
    module = read(args.bare)
    peer = read(root / "native/illustrated-results.jsonl")
    check(len(inputs) == 562 and inputs == read(root / "native/illustrated-inputs.jsonl"), "sheet corpus")
    check(inputs.keys() == old.keys() == peer.keys() == native.keys() == module.keys(), "sheet coverage")
    before = digest([(req, old[k]["control"]) for k, req in inputs.items()])
    known = json.loads((Path(__file__).parent / "../results/comics-precision-layout.json").read_text())
    check(before == known["fixed"], "changed corrected reference")
    other = both(args.replay)
    receipts = {r["key"]: r for r in other["observed"]}
    totals = Counter()
    deltas = {}
    for key, req in inputs.items():
        original, direct = old[key]["control"], native[key]["control"]
        check(original == peer[key]["control"], key, "1.x hosts differ")
        check(direct == module[key]["control"], key, "Rust targets differ")
        totals.update(fields("illustrated", direct, req))
        if original == direct:
            continue
        check(key in receipts, key, "unexplained sheet change")
        replay = receipts[key]
        target = next(b for p in direct["pages"] for b in p["comic"]["balloons"] if b["id"] == replay["itemId"])
        check(target["bbox"] == replay["box"] and target.get("tailTip") == replay.get("tip"), key, "power replay")
        deltas[key] = dict(original=digest(original), direct=digest(direct), replay=replay,
                           edits=list(scalars(original, direct)))
    check(deltas.keys() == receipts.keys(), "expected both deltas")
    after = digest([(req, native[k]["control"]) for k, req in inputs.items()])
    # Keep both complete result sets. A tolerance here could hide a
    # change to a later panel even after the two original boxes match.
    check(after == "29328eb1d223f3523b442591767302ca13d49b5db9cf67c654673e26fb473b78",
          "changed native sheet results", after)
    values = [abs(e["original"] - e["rust"]) for r in deltas.values() for e in r["edits"]]
    result = dict(before=before, after=after, exact=len(inputs) - len(deltas),
                  differingValues=len(values), maxDelta=max(values), totals=totals, probes=proofs,
                  operations=changes, differences=deltas)
    print(result["exact"], len(values), max(values), after)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe", type=Path)
    parser.add_argument("--operations", type=Path)
    parser.add_argument("--replay", type=Path)
    parser.add_argument("--sheets", type=Path)
    parser.add_argument("--direct", type=Path)
    parser.add_argument("--bare", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    probes = both(args.probe)
    changes = operations(probes)
    if args.operations:
        with args.operations.open("x") as f:
            json.dump(changes, f, indent=2)
            f.write("\n")
    else:
        report = verify(args, probes, changes)
        if args.output:
            with args.output.open("x") as f:
                json.dump(report, f, indent=2, ensure_ascii=False)
                f.write("\n")
