"""Compare ZIP selection and rebuilt binary assets with the pinned 1.x controls."""
import argparse
import json
import platform
from pathlib import Path
from measure import BASELINE, PROGRAM, compare, digest, read, run


def asset(path):
    return {"length": path.stat().st_size, "sha256": digest(path)}


def verify(directory):
    for kind in ("wasm", "native"):
        baseline = read(BASELINE / f"archive-{kind}.json")
        root = directory / kind
        if asset(root / "shop.zip") != baseline["input"]:
            raise ValueError(f"{kind}: changed input archive")
        for section, pinned in baseline["sections"].items():
            if asset(root / f"{section}.json") != pinned:
                raise ValueError(f"{kind}: changed {section} control")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("controls", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--program", type=Path, default=PROGRAM.with_name("idml_archive"))
    parser.add_argument("--iterations", type=int, default=101)
    args = parser.parse_args()
    verify(args.controls)
    source = args.controls / "wasm"
    folder = args.output
    row = run(args.program, source / "shop.zip", folder, args.iterations)
    row["programBytes"] = args.program.stat().st_size
    row["machine"] = platform.machine()
    record = read(folder / "archive.json")
    for group in ("links", "cold"):
        record[group] = [asset(folder / name) if name else None for name in record[group]]
    for item in record["faces"]:
        item["bytes"] = asset(folder / item["bytes"])
    problems = []
    for kind in ("wasm", "native"):
        problems.extend(compare(read(args.controls / kind / "archive.json"), record, kind))
    row["differences"] = problems
    row["compared"] = {key: len(record[key]) for key in ("files", "links", "faces", "cold", "metadata")}
    print(json.dumps(row, separators=(",", ":")))
    if problems:
        raise SystemExit("\n".join(problems[:16]))


if __name__ == "__main__":
    main()
