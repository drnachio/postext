"""Run the original Python HTML workload in-process, with a fresh document per iteration."""
import json
import os
import platform
import sys
import time
from pathlib import Path

from postext.session import Library

root = Path(__file__).resolve().parents[2]
source = (root / "docs/examples/open-bundle/lantern.postext").read_bytes()
path = Path(sys.argv[1]).resolve()
os.environ["PATH"] = ""
start = time.perf_counter_ns()
client = Library(path)
init = (time.perf_counter_ns() - start) / 1e6
samples = []
for _ in range(101):
    start = time.perf_counter_ns()
    with client.session() as session:
        session.open(source)
        if session.compose()["pages"] != 2:
            raise RuntimeError("expected two pages")
        content = session.export("html")
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if not content.startswith((b"<!", b"<html")):
        raise RuntimeError("expected an HTML document")
    samples.append([elapsed, len(content)])
json.dump(dict(protocol=1, python=platform.python_version(), platform=platform.platform(),
               binaryBytes=path.stat().st_size, init=init, columns=["ms", "bytes"], samples=samples),
          sys.stdout, separators=(",", ":"))
print()
