"""Summarize collected samples without writing or refreshing any references."""
from collections import defaultdict
import json
import math
from pathlib import Path
import sys

def quantiles(xs):
    if not xs or not all(0 <= x and math.isfinite(x) for x in xs):
        raise ValueError("invalid timing data")
    values = sorted(xs)
    return "/".join("%.6g" % values[math.ceil(q * len(xs)) - 1] for q in (0.50, 0.95, 0.99))

def report(folder):
    seen = defaultdict(dict)
    for path in sorted(folder.glob("*.json")):
        row = json.loads(path.read_text())
        if "backend" not in row:
            continue
        backend = row["backend"]
        case = (row["preset"] if "preset" in row else
                "boundary" if "bundleBytes" in row else str(row["pages"]))
        print(f"{path.name}: {case} {backend}")
        for key in ["hash", "pages", "fontSHA256", "sourceBytes", "fingerprint", "editedHash", "glyphs", "issues"]:
            if key in row and row[key] != seen[case].setdefault(key, row[key]):
                raise ValueError(f"{path.name}: {key} differs for {case}")
        for name, xs in row.get("samples", {}).items():
            print(f"  {name:>12} n={len(xs)}", quantiles(xs) if len(xs) >= 100 else xs)
        for name in ("init", "open", "timings", "peakKiB", "residentAfterLayout", "transferBytes", "htmlBytes", "rss"):
            if name in row:
                print(f"  {name:>12}", row[name])
    if not seen:
        raise ValueError("no measurements")

report(Path(sys.argv[1] if len(sys.argv) > 1 else "rust/migration/baseline"))
