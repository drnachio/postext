"""Compare old/new InDesign output in four fresh processes per target."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
from statistics import median

from exchange import check


def collect(folder, engine, expected):
    timing = json.loads((folder / "report.json").read_text())
    check((timing["engine"], timing["warmups"], timing["samples"]) == (engine, 5, 101), folder)
    files = {(r["span"], r["file"]): r for r in timing["results"]}
    check(len(files) == len(timing["results"]) == 28, folder)
    hashes, records = {}, {}
    for (span, name), row in files.items():
        data = (folder / span / name).read_bytes()
        check(len(data) == row["bytes"], span, name)
        sha = sha256(data).hexdigest()
        hashes[span + "/" + name] = sha
        if name == "book.idml":
            check(sha == expected[span]["sha256"], folder, span)
            records[span] = row
    return hashes, records


def measure(args):
    targets = {"rust": [], "bare": []}
    signatures = {}
    controls = {k: json.loads(path.read_text())["direct"] for k, path in (("A", args.before), ("B", args.after))}
    for engine, runs in targets.items():
        for label in ("A1", "B1", "B2", "A2"):
            version = label[0]
            hashes, samples = collect(args.root / engine / label, engine, controls[version])
            check(signatures.setdefault(version, hashes) == hashes, engine, label, "target or repeat")
            runs.append(dict(label=label, samples=samples))
        for span in ("page", "column"):
            for name in "AB":
                rows = [r["samples"][span] for r in runs if r["label"].startswith(name)]
                print(engine, span, name, [round(median(r[k] for r in rows), 6) for k in ("p50", "p95", "p99")])
    changes = [k for k in signatures["A"] if signatures["A"][k] != signatures["B"][k]]
    check(sorted(changes) == ["column/book.idml", "page/book.idml"], changes)
    if args.output:
        with args.output.open("x") as f:
            json.dump(dict(warmups=5, samples=101, unit="ms", runs=targets, hashes=signatures), f, indent=2, allow_nan=False)
            f.write("\n")


if __name__ == "__main__":
    parser = ArgumentParser()
    for arg in ("root", "before", "after"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--output", type=Path)
    measure(parser.parse_args())
