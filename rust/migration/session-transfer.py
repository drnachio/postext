"""Replay a session-diff request directory using Rust and Python on another host."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("requests", type=Path, help="directory made by --write-requests")
    parser.add_argument("replay", type=Path, help="postext-session replay example")
    parser.add_argument("library", type=Path, help="postext-session shared library")
    args = parser.parse_args()
    directory = args.requests.resolve(strict=True)
    replay = args.replay.resolve(strict=True)
    library = args.library.resolve(strict=True)
    ffi = Path(__file__).resolve().with_name("session-ffi.py")
    pairs = [
        ("requests.bin", "rust.out", [replay]),
        ("cases.json", "python.json", [sys.executable, "-B", "-X", "utf8", ffi, library]),
    ]
    for source, target, _ in pairs:
        if not (directory / source).is_file():
            parser.error(f"missing {source}")
        if (directory / target).exists():
            parser.error(f"refusing to overwrite {target}")

    # In particular, keep the binary request stream out of the PowerShell
    # text pipeline. Publish replies only after both clients have succeeded.
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        for source, target, command in pairs:
            with (directory / source).open("rb") as src, (Path(tmp) / target).open("xb") as dest:
                subprocess.run(command, stdin=src, stdout=dest, check=True, env={**os.environ, "PATH": ""})
        for _, target, _ in pairs:
            with (Path(tmp) / target).open("rb") as src, (directory / target).open("xb") as dest:
                shutil.copyfileobj(src, dest)
                print(target, dest.tell(), "bytes")


if __name__ == "__main__":
    main()
