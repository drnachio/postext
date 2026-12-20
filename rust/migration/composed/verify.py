"""Check both original hosts against the pinned controls, ignoring timings."""
import hashlib
import json
from pathlib import Path
import sys

BASE = Path(__file__).resolve().parents[1] / "baseline/composed"


def traces(path):
    for line in path.read_bytes().split(b"\n"):
        if line:
            yield line


def digest(data):
    return hashlib.sha256(data).hexdigest()


def verify(path, backend):
    baseline = json.loads((BASE / f"{backend}.json").read_bytes())
    actual = json.loads((path / "results.json").read_bytes())
    assert actual["backend"] == backend
    assert actual["corpus"] == baseline["corpus"], [
        k for k in actual["corpus"] if actual["corpus"][k] != baseline["corpus"].get(k)]
    assert actual["extra"] == baseline["extra"]
    got = [json.loads(row)["key"] for row in traces(path / "expected.ndjson")]
    assert got == list(baseline["corpus"])
    for row, key in zip(traces(path / "inputs.ndjson"), got, strict=True):
        assert digest(row) == baseline["corpus"][key]["inputHash"], key
    probe = b"[" + b",".join(traces(path / "probes.ndjson")) + b"]"
    assert digest(probe) == baseline["extra"]["hash"]


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for host in ["wasm", "native"]:
        verify(root / host, host)
    for name in ["inputs.ndjson", "expected.ndjson", "probes.ndjson", "context.json"]:
        assert (root / "native" / name).read_bytes() == (root / "wasm" / name).read_bytes(), name
    for row in (BASE / "traces.sha256").read_text().splitlines():
        expected, name = row.split()
        assert digest((root / "wasm" / name).read_bytes()) == expected, name
    print("Both original engines match the pinned corpus and agree on every trace.")
