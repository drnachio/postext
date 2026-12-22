"""Pin the current Postext diagnostic contract independently of layout."""
import argparse
from hashlib import sha256
from itertools import zip_longest
import json
from math import ceil
from pathlib import Path


def read(source):
    with open(source) as handle:
        for line in handle:
            yield json.loads(line)


def metrics(samples):
    ordered = sorted(samples)
    return [ordered[ceil(q * len(ordered)) - 1] for q in (0.50, 0.95, 0.99)]


def inspect(suite, native=False, reference=None):
    results = {}
    digests = {}
    sample = {}
    for row, expected in zip_longest(read(suite), read(reference) if reference else []):
        assert row and (expected or not reference), "different record count"
        if expected:
            for field in ("key", "verdicts", "findings", "messages"):
                if expected.get(field) != row.get(field):
                    raise AssertionError((expected["key"], field, expected.get(field), row.get(field)))
        key = row["key"]
        group = "design" if isinstance(key, str) else key[0]
        if group not in results:
            digests[group] = sha256()
            results[group] = dict(documents=0, flagged=0, findings=0, texts=0, verdicts=0)
        aggregate = results[group]
        aggregate["documents"] += 1
        aggregate["flagged"] += int(bool(row["findings"]))
        aggregate["findings"] += len(row["findings"])
        aggregate["texts"] += sum(w["count"] for w in row["findings"])
        aggregate["verdicts"] += len(row.get("verdicts") or [])
        fields = ["key", "verdicts", "findings", "messages"]
        if not native:
            fields += ["config", "metadata", "texts"]
        digests[group].update(json.dumps([row.get(f) for f in fields], sort_keys=True).encode() + b"\n")
        if row.get("ms"):
            assert len(row["ms"]) == 301 and key == "design/metadata"
            sample = dict(count=301, milliseconds=metrics(row["ms"]))
            if native:
                sample.update(requests=metrics(row["requests"]), bytes=metrics(row["bytes"]))
    for label, digest in digests.items():
        results[label]["sha256"] = digest.hexdigest()
    return results, sample


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wasm")
    parser.add_argument("addon")
    parser.add_argument("--rust")
    parser.add_argument("--baseline", type=Path)
    args = parser.parse_args()
    control, wasm = inspect(args.wasm)
    addon, node = inspect(args.addon, reference=args.wasm)
    assert control == addon
    if args.baseline:
        original = json.loads(args.baseline.read_text())["control"]
        assert control, "no controls"
        for name, result in control.items():
            assert original[name] == result, (name, original[name], result)
    report = dict(control=control, wasm=wasm, addon=node)
    if args.rust:
        result, sample = inspect(args.rust, native=True, reference=args.wasm)
        report.update(native=result, rust=sample)
    print(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    run()
