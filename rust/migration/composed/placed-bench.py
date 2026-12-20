"""Replay the school page edit without unpacking a project on disk."""
from argparse import ArgumentParser
import json
from pathlib import Path
import subprocess
from verify import verify, traces


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("samples", type=Path)
    parser.add_argument("--read", action="store_true", help="check the samples already written")
    args = parser.parse_args()
    verify(args.out, args.out.name)
    source = next(line for line in traces(args.out / "inputs.ndjson") if json.loads(line)["key"] == "school-es")
    if args.read:
        raw = args.samples.read_bytes()
    else:
        raw = subprocess.check_output([args.binary, "--time"], input=source+b"\n")
    data = json.loads(raw)
    assert data["last"] == {"pages": 20, "bytes": 34530, "changed": 34583, "lines": 440, "converged": True}
    assert data["query"] == [9, 135827, 171260]
    assert len(data["work"]) == 101 and all(row[3:] == [1, 19, 1] for row in data["work"])
    print("first/second edit work", data["work"][:2])
    for name, row in {**data["timings"], "first": data["first"]}.items():
        assert len(row) == 101 and min(row) >= 0
        print(name, *(sorted(row)[i] for i in [50, 95, 99]),
              *(sorted(data[k][name])[50] for k in ["allocations", "bytes"] if name in data[k]))
    if not args.read:
        with args.samples.open("xb") as file:
            file.write(raw)


if __name__ == "__main__":
    main()
