"""Check the design probe's allocation and timing samples from the pinned input."""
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
    args = parser.parse_args()
    verify(args.out, args.out.name)
    context = json.loads((args.out / "context.json").read_bytes())
    inputs = map(json.loads, traces(args.out / "inputs.ndjson"))
    example = next(doc for doc in inputs if doc["key"] == "school-es")
    request = json.dumps(dict(context=context, config=example["config"])).encode() + b"\n"
    raw = subprocess.check_output([args.binary, "--time"], input=request)
    data = json.loads(raw)
    for name, row in data["samples"].items():
        assert len(row) == 101
        print(name, *(sorted(row)[i] for i in [50, 95, 99]),
              *(sorted(data[k][name])[50] for k in ["requests", "bytes"]))
    assert all(n == 0 for n in data["requests"]["hit"] + data["requests"]["visit"])
    with args.samples.open("xb") as file:
        file.write(raw)


if __name__ == "__main__":
    main()
