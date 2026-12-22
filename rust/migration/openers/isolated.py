"""Run one original-host process per project so font observations cannot leak."""
import argparse
import json
from pathlib import Path
import subprocess
import sys


def verify(root):
    source = Path(__file__).with_name("one.mjs")
    inputs = (root / "mixed-inputs.jsonl").read_text().splitlines()
    results = (root / "mixed-results.jsonl").read_text().splitlines()
    if not inputs:
        raise ValueError("empty controls")
    for a, b in zip(inputs, results, strict=True):
        row, expected = json.loads(a), json.loads(b)
        if expected["key"] != row["key"] or len(expected["control"]) != 2:
            raise ValueError(row["key"])
        for i, control in enumerate(expected["control"]):
            data = dict(row=row, changed=bool(i), expected=control)
            subprocess.run(["node", str(source)], input=json.dumps(data).encode(),
                           check=True, timeout=300)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", type=Path, help="path to a single host's mixed controls")
    args = parser.parse_args()
    if args.verify:
        return verify(args.verify)
    source = Path(__file__).with_name("survey.mjs")
    paths = [s for s in sys.stdin.buffer.read().split(b"\0") if s]
    if not paths or len(paths) != len(set(paths)):
        raise ValueError("expected unique NUL-delimited paths")
    for path in paths:
        entry = subprocess.run(["node", str(source)], input=path, stdout=subprocess.PIPE,
                               check=True, timeout=300)
        record = json.loads(entry.stdout)
        if record["key"].encode() != path or "error" in record:
            raise ValueError((path, record.get("error")))
        sys.stdout.buffer.write(entry.stdout)
        sys.stdout.buffer.flush()


if __name__ == "__main__":
    main()
