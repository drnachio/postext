"""Pin every public symbol and compare independent encoders module for module."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median

from anchor_checks import read, digest, check, percentiles


def run(args):
    inputs, wasm, node = map(read, [args.inputs, args.wasm, args.node])
    check(inputs.keys() == wasm.keys() == node.keys() and len(inputs) == 344, "coverage")
    direct = read(args.rust) if args.rust else {}
    if args.rust:
        check(direct.keys() == inputs.keys(), "native coverage")
    versions, rows, modules = Counter(), [], 0
    for key, req in inputs.items():
        a, b = wasm[key], node[key]
        check(a["host"] == "wasm" and b["host"] == "native" and a["matrix"] == b["matrix"], key)
        symbol = a["matrix"]
        size = symbol["size"] if symbol else 0
        check("size" not in req or size == req["size"], key)
        if symbol:
            check(len(symbol["rows"]) == size and all(len(r) == size and set(r) <= set("01")
                                                     for r in symbol["rows"]), key)
            versions[(size-17)//4] += 1
            modules += size * size
        row = dict(key=key, request=digest(req), symbol=digest(symbol), side=size, first=[a["cold"], b["cold"]],
                   wasm=a["ms"], node=b["ms"])
        if direct:
            hit = direct[key]
            check(hit["matrix"] == symbol, key)
            check(all(len(hit[k]) == 101 for k in ("ms", "requests", "bytes")), (key, "sample count"))
            row.update(rust={k: percentiles(hit[k]) for k in ("ms", "requests", "bytes")})
        rows.append(row)
    check(set(versions) == set(range(1, 41)) and min(versions.values()) >= 8, "all versions")
    check(sum(r["side"] == 0 for r in rows) == 4, "overflow")
    if args.before:
        with args.before.open() as f:
            old = json.load(f)
        for previous, current in zip(old["rows"], rows, strict=True):
            for k in ("key", "request", "symbol", "side"):
                check(previous[k] == current[k], (current["key"], k))
    print("symbols", sum(versions.values()), "modules", modules)
    print("first", [median(r["first"][i] for r in rows) for i in [0, 1]])
    print("cached", [[median(r[k][i] for r in rows) for i in [0, 1, 2]] for k in ("wasm", "node")])
    if direct:
        print("rust", [median(r["rust"]["ms"][i] for r in rows) for i in [0, 1, 2]])
    if args.output:
        with args.output.open("x") as f:
            print(json.dumps(dict(samples=101, percentiles=[50, 95, 99], symbols=sum(versions.values()),
                                  modules=modules, rows=rows), separators=(",", ":"), allow_nan=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node"):
        p.add_argument(name, type=Path)
    p.add_argument("--rust", type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--output", type=Path)
    run(p.parse_args())
