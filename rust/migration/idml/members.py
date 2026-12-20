"""Independent CRC, full and streaming ZIP member costs in milliseconds."""
import argparse
import json
import subprocess
import sys
import zipfile
from pathlib import Path
from archive import verify
from measure import PROGRAM, digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("controls", type=Path)
    parser.add_argument("--program", type=Path, default=PROGRAM.with_name("zip_member"))
    parser.add_argument("--iterations", type=int, default=101)
    args = parser.parse_args()
    verify(args.controls)
    path = args.controls / "wasm/shop.zip"
    cases = {}
    with zipfile.ZipFile(path) as archive:
        for name in ("Shop/Book.indd", "Shop/older/Links/lamp.png", "Shop/Book.IDML",
                     "Shop/Fonts/Aref.otf", "Shop/Document fonts/Amiri.ttc"):
            size = len(archive.read(name))
            samples = {}
            for mode in ("crc", "full", "stream"):
                rows = subprocess.check_output(
                    [args.program, path, name, mode, str(args.iterations)], text=True,
                    env={"PATH": ""}).splitlines()
                if len(rows) != args.iterations or any(int(r.split()[0]) != size for r in rows):
                    raise ValueError(f"{mode} on {name}")
                samples[mode] = [float(r.split()[1]) for r in rows]
            print(name, size, *(f"{k} {sorted(v)[len(v)//2]:.7f}" for k, v in samples.items()), file=sys.stderr)
            cases[name] = {"size": size, "samples": samples}
    print(json.dumps({"programBytes": args.program.stat().st_size, "input": digest(path),
                      "iterations": args.iterations, "cases": cases}, separators=(",", ":")))


if __name__ == "__main__":
    main()
