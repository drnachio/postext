"""Reproduce the two bad registration controls without modifying a source face."""
from argparse import ArgumentParser
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from named import manifest
from verify import digest


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("named", type=Path)
    parser.add_argument("cache", type=Path)
    args = parser.parse_args()
    here = Path(__file__).parent
    spec = json.loads(manifest(args.named))
    first = next(face for face in spec["faces"] if face["origin"] == "cache")
    data = bytearray((args.cache / first["file"]).read_bytes())
    assert digest(data) == first["sha256"]
    data[-1] ^= 1
    assert len(data) == first["bytes"] and digest(data) != first["sha256"]
    with TemporaryDirectory() as work:
        root = Path(work)
        cache = root / "cache"
        changed = cache / first["file"]
        changed.parent.mkdir(parents=True)
        for label in ("absent", "altered"):
            if label == "altered":
                changed.write_bytes(data)
            out = root / "capture"
            commands = {
                "host": ["node", here / "named.mjs", args.original, cache, out],
                "native driver": [
                    sys.executable, "-B", here / "layout.py", args.original, root / "never-start",
                    "--named", args.named, "--face-dir", cache, "--capture", out,
                ]
            }
            for name, cmd in commands.items():
                p = subprocess.run(cmd, capture_output=True, env={**os.environ, "POSTEXT_ENGINE": "wasm"})
                error = p.stderr.decode(errors="replace").replace("\\", "/")
                if p.returncode == 0 or first["file"] not in error or out.exists():
                    raise RuntimeError(f"{label} registration was not rejected by {name}\n{error}")
                print(name, "rejected", label, first["file"])


if __name__ == "__main__":
    main()
