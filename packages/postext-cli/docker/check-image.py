"""Verify every layer of a single-platform 'docker image save' archive."""

import hashlib
import json
import sys
import tarfile
from pathlib import Path, PurePosixPath

INSTALLED = PurePosixPath("usr/local/bin/postext")


def digest(stream):
    h = hashlib.sha256()
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        h.update(block)
    return h.hexdigest()


def check(archive, executable):
    with executable.open("rb") as binary:
        expected = digest(binary)
    size = executable.stat().st_size
    found = 0
    with tarfile.open(archive) as image:
        (manifest,) = json.load(image.extractfile("manifest.json"))
        for layer in manifest["Layers"]:
            with tarfile.open(fileobj=image.extractfile(layer), mode="r|*") as files:
                for entry in files:
                    path = PurePosixPath(entry.name)
                    if path == INSTALLED:
                        if not entry.isfile() or entry.mode & 0o777 != 0o755:
                            raise ValueError(f"{path} must be a regular executable (0755)")
                        if digest(files.extractfile(entry)) != expected:
                            raise ValueError(f"{path} differs from {executable}")
                        found += 1
                    elif path.name.startswith("postext-linux-") or (
                        entry.isfile()
                        and entry.size == size
                        and digest(files.extractfile(entry)) == expected
                    ):
                        raise ValueError(f"extra executable {path} in {layer}")
    if found != 1:
        raise ValueError(f"expected exactly one {INSTALLED} across all layers, found {found}")
    print(f"{executable.name}: one executable, {size} bytes, SHA-256 {expected}")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]))
