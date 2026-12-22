"""Pin paragraph geometry and literal lines through a reversible edit."""
import argparse
from collections import Counter
import json
from pathlib import Path

from anchor_checks import check, digest, percentiles, read


def both_offsets(w, markdown):
    data = markdown.encode("utf-16-le")
    offsets = {k.lower() + "Byte": len(data[:w["source" + k] * 2].decode("utf-16-le").encode())
               for k in ("Start", "End")}
    line = markdown.encode()[offsets["startByte"]:offsets["endByte"]].decode()
    check(line.startswith("::") and "\n" not in line, (w, line))
    return dict(w, **offsets)


def compare(args):
    inputs, wasm, node, rust = map(read, (args.inputs, args.wasm, args.node, args.rust))
    check(len(inputs) == 98 and inputs.keys() == wasm.keys() == node.keys() == rust.keys(), "requests")
    prior = {r["key"]: r for r in json.loads(args.before.read_text())["rows"]} if args.before else {}
    if args.before:
        check(prior.keys() == inputs.keys(), "baseline coverage")
    counts, host, actual, other = (Counter() for _ in range(4))
    rows = []
    for key, req in inputs.items():
        w, n, r = wasm[key], node[key], rust[key]
        check(w["host"] == "wasm" and n["host"] == "native" and w["count"] == n["count"] == 101, key)
        check(w["controls"] == n["controls"] and len(w["controls"]) == 2, key)
        if prior:
            check(prior[key]["inputs"] == digest(req), (key, "request changed"))
        states = []
        for i, (a, b) in enumerate(zip(w["controls"], r["controls"], strict=True)):
            check(not b["overlaps"], (key, i, "collision"))
            for name in ("lines", "figures", "pages", "passes", "converged"):
                check(a[name] == b[name], (key, i, name))
            check(a["passes"] == 1 and a["converged"], (key, i, "convergence"))
            expected = [both_offsets(v, req[("markdown", "changed")[i]]) for v in a["review"]]
            host.update(v["kind"] for v in expected)
            actual.update(v["kind"] for v in b["review"])
            other.update(b["diagnostics"])
            match = b["review"] == expected
            counts.update(states=1, matched=int(match), clean=int(not expected))
            if args.require:
                check(match, (key, i, expected, b["review"]))
            state = dict(host=digest(a), layout=digest({k: v for k, v in b.items() if k != "review"}),
                         expected=expected, observed=b["review"])
            if prior:
                old = prior[key]["controls"][i]
                for name in ("host", "layout", "expected"):
                    check(old[name] == state[name], (key, i, name, "changed"))
                if not args.require or old["observed"] == old["expected"]:
                    check(old["observed"] == state["observed"], (key, i, "review regression"))
            states.append(state)
        timing = {} if args.smoke else {
            k: {op: percentiles(r[k][op]) for op in ("compose", "edit", "review")}
            for k in ("ms", "requests", "bytes")}
        rows.append(dict(key=key, inputs=digest(req), controls=states, wasm=w["ms"], node=n["ms"], **timing))
    print(counts, host, actual, other)
    if args.output:
        check(not args.smoke, "a smoke test has no publishable timings")
        output = dict(summary=counts, host=host, native=actual, other=other,
                      samples=101, percentiles=[50, 95, 99], rows=rows)
        with args.output.open("x") as f:
            print(json.dumps(output, ensure_ascii=False, separators=(",", ":"), allow_nan=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "rust"):
        p.add_argument(name, type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--output", type=Path)
    p.add_argument("--require", action="store_true")
    p.add_argument("--smoke", action="store_true")
    compare(p.parse_args())
