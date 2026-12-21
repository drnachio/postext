"""Report nearest rank times and work counts for the line_findings example."""
import json
from math import ceil
from sys import stdin


def report(row):
    n = row["rounds"]
    if n < 100:
        raise ValueError("use at least 100 rounds for p99")
    pages = row["pages"]
    if len(row["work"]) != n or any(v != [1, 1, 1, pages - 1] for v in row["work"]):
        raise ValueError(f"{pages} pages did not recompose locally")
    result = {"pages": pages, "counts": row["counts"], "work": row["work"][0], "rounds": n}
    for metric in ("times", "requests", "bytes"):
        values = {}
        for op, samples in row[metric].items():
            if op == "compose":
                [values[op]] = samples
            else:
                if len(samples) != n:
                    raise ValueError(f"missing {metric} for {op}")
                seq = sorted(samples)
                values[op] = [seq[ceil(n * p / 100) - 1] for p in (50, 95, 99)]
        result[metric] = values
    return result


if __name__ == "__main__":
    rows = [report(json.loads(line)) for line in stdin]
    if [r["pages"] for r in rows] != [100, 500, 1000, 5000]:
        raise ValueError("expected all four test sizes in order")
    print(json.dumps(rows, indent=2))
