"""Replay #2579 even when an older binary stops at an empty code word."""
from argparse import ArgumentParser
import json
from pathlib import Path
import subprocess
import sys


def replay(executable, lines, flags):
    at = 0
    while at < len(lines):
        proc = subprocess.run([executable, *flags], input=b"".join(lines[at:]), env={"PATH": ""},
                              capture_output=True)
        for reply in proc.stdout.splitlines(keepends=True):
            if at >= len(lines) or json.loads(reply)["key"] != json.loads(lines[at])["key"]:
                raise ValueError(f"out of order at row {at}")
            sys.stdout.buffer.write(reply)
            at += 1
        if proc.returncode == 0:
            if at != len(lines):
                raise ValueError(f"short output at row {at}")
            break
        error = proc.stderr.decode().strip()
        if at == len(lines):
            raise RuntimeError(error)
        key = json.loads(lines[at])["key"]
        allowed = {
            'Error: Layout("empty inline example")': {"literal-zws-38", "literal-zws-320", "literal-soft-38", "literal-soft-320"},
            "Error: InvalidPosition": {"preview-reduced-edit"},
        }
        if key not in allowed.get(error, set()):
            raise RuntimeError((key, error))
        # Keep rejected documents in both the denominator and the differences.
        sys.stdout.buffer.write((json.dumps(dict(key=key, error=error)) + "\n").encode())
        at += 1


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("control", type=Path)
    parser.add_argument("--fallback", action="store_true", help="also allow other registered faces")
    parser.add_argument("--measure", action="store_true")
    parser.add_argument("--object-cells", action="store_true", help="compare physical placement in CJK paragraphs")
    args = parser.parse_args()
    options = [] if args.fallback else ["--declared"]
    if args.object_cells:
        options.append("--placement")
    if args.measure:
        options.append("--measure")
    replay(args.binary.resolve(), args.control.read_bytes().splitlines(keepends=True), options)
