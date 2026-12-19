"""Measure the 1.x Python command client before adding in-process sessions.

Run with PYTHONPATH=packages/postext-python/src and an explicit POSTEXT_BIN.
The command must be the same offline reference used by sdk-host.rs.
"""
import json
import os
import platform
import sys
import time
from pathlib import Path

import postext

root = Path(__file__).resolve().parents[2]
source = (root / "docs/examples/open-bundle/lantern.postext").read_bytes()
client = postext.Postext(binary=os.environ["POSTEXT_BIN"], offline=True)
samples = []
for _ in range(101):
    start = time.perf_counter_ns()
    content = client.html_bytes(source)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if not content.startswith((b"<!", b"<html")):
        raise RuntimeError("expected an HTML document")
    samples.append([elapsed, len(content)])
json.dump(dict(version=postext.__version__, python=platform.python_version(), platform=platform.platform(),
               columns=["ms", "bytes"], samples=samples), sys.stdout, separators=(",", ":"))
print()
