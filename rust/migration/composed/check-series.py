"""Check internal consistency and work counts without rerunning the clock."""
from argparse import ArgumentParser
import json
import math
from pathlib import Path
from verify import BASE

RESULTS = BASE.parents[1] / "results/composed"


def load(path):
    rows = list(map(json.loads, path.read_bytes().splitlines()))
    assert [r["pages"] for r in rows] == [100, 500, 1000, 5000]
    return rows


def numbers(row, name):
    values = row[name]
    assert len(values) == 101 and all(math.isfinite(x) and x >= 0 for x in values)
    return [sorted(values)[i] for i in [50, 95, 99]]


def check(old, new):
    request = json.loads((BASE / "wasm.json").read_bytes())["corpus"]["school-es"]["inputHash"]
    for a, b in zip(load(old), load(new), strict=True):
        n = b["pages"]
        assert a["requestSHA256"] == b["requestSHA256"] == request
        assert a["sourceBytes"] == b["sourceBytes"] and a["page"] == b["page"] == n // 2 - 1
        assert b["findings"] == 3 * (n - 1)
        for row in (a, b):
            assert row["peakIncludingVerification"] >= row["residentAfterLayout"] > 0
            initial = row["initial"]
            assert 0 < initial["first"] <= initial["milliseconds"]["compose"][0]
            names = ["local", "growth"] + (["reflow"] if row is b else [])
            assert [v["case"] for v in row["edits"]] == names
            for case in row["edits"]:
                kind = case["case"]
                expected = ["Publication", 23*n, 3*n+1, 12*n-1]
                if row is b:
                    expected = ["Region", 1, 1, 11] if kind == "reflow" else ["Paragraph", 1, 1, 0]
                    for name in ["one", "all", "allBytes", "allAllocations"]:
                        numbers(case, name)
                assert case["work"] == [[*expected, 1, n-1]] * 101
                print(n, "before" if row is a else "after", kind, *numbers(case, "timings"),
                      "ms", numbers(case, "allocations")[0], "requests", numbers(case, "bytes")[0], "bytes")


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("--before", type=Path, default=BASE / "edits.ndjson")
    cli.add_argument("--after", type=Path, default=RESULTS / "edits.ndjson")
    args = cli.parse_args()
    check(args.before, args.after)
