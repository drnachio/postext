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


def select_cases(reference, inputs, only):
    """Filter verified traces in place order, including all requested keys."""
    if not only:
        return reference, inputs.read_bytes()
    keys = set(only)
    out, source = [], []
    for ref, row in zip(reference, traces(inputs), strict=True):
        assert json.loads(row)["key"] == ref["key"]
        if ref["key"] in keys:
            out.append(ref)
            source.append(row)
    if {r["key"] for r in out} != keys:
        raise ValueError(f"Unknown control(s) {sorted(keys - {r['key'] for r in out})}")
    print("Selected", len(out), "of", len(reference), "controls")
    return out, b"".join(row + b"\n" for row in source)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def verify(path, backend):
    corrected = False
    for row in (BASE / "traces.sha256").read_text().splitlines():
        expected, name = row.split()
        if digest((path / name).read_bytes()) == expected:
            continue
        if name != "expected.ndjson":
            raise ValueError(f"{name} differs from the original capture")
        # Accept the single audited receiver change only after rebuilding
        # and verifying the entire original hash. No other row can change.
        from short_columns import compare as check_columns
        check_columns("named", path, expected)
        corrected = True
    baseline = json.loads((BASE / f"{backend}.json").read_bytes())
    actual = json.loads((path / "results.json").read_bytes())
    assert actual["backend"] == backend
    if corrected:
        from short_columns import original_summary
        actual["corpus"] = original_summary(actual["corpus"], baseline["corpus"])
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
    print("Both hosts agree on every trace and pass the pinned corpus checks.")
