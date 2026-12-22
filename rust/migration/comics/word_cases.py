"""Check direct and no-import WASM word hints against pinned host boundaries."""
import argparse
import json
from pathlib import Path
import subprocess
from time import perf_counter_ns

from audit import check, digest, read


def compare(sources, controls, paths):
    check(sources.keys() == controls.keys(), "word keys")
    expected = {key: v["control"] for key, v in controls.items()}
    for path in paths:
        direct = read(path)
        check(direct.keys() == controls.keys(), "word keys", path)
        for key, value in direct.items():
            check(value["control"] == expected[key], path, key)
    return dict(inputs=digest(sources), results=digest(expected), strings=len(sources),
                segments=sum(map(len, expected.values())), words=sum(w for row in expected.values() for _, w in row))


def cold(binary, sources, controls):
    # The first engine call in a fresh process. OS file caches remain warm.
    target = max(sources.values(), key=lambda row: len(row["text"]))
    raw = json.dumps(target, ensure_ascii=False).encode() + b"\n"
    expected = controls[target["key"]]["control"]
    samples = []
    for _ in range(101):
        t = perf_counter_ns()
        out = subprocess.run([binary.resolve(), "--smoke", "--segments"], input=raw,
                             capture_output=True, check=True, env={"PATH": ""})
        total = (perf_counter_ns() - t) / 1e6
        row = json.loads(out.stdout)
        check(row["control"] == expected, row["key"])
        samples.append([row["first"], row["firstRequests"], row["firstBytes"], total])
    return dict(key=target["key"], characters=len(target["text"]), samples=len(samples),
                quantiles=[50, 95, 99], **{
                    name: [sorted(values)[p] for p in (50, 95, 99)]
                    for name, values in zip(("ms", "requests", "bytes", "processMs"), zip(*samples))
                })


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    p.add_argument("native", type=Path)
    p.add_argument("wasm", type=Path)
    p.add_argument("--binary", type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    inputs = read(args.folder / "words-inputs.jsonl")
    controls = read(args.folder / "words-results.jsonl")
    proof = compare(inputs, controls, [args.native, args.wasm])
    if args.before:
        check(proof == json.loads(args.before.read_text())["proof"], "changed word controls")
    result = {"proof": proof}
    if args.binary:
        result["cold"] = cold(args.binary, inputs, controls)
    print(result)
    if args.output:
        with args.output.open("x") as stream:
            print(json.dumps(result, indent=2), file=stream)
