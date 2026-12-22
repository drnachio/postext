"""Report one native inline edit sample per input and page count."""
import argparse
import json
import re
from math import ceil
from pathlib import Path


def summarize(root, key, pages, before):
    path = root / f"{key}-{pages}.json"
    row = json.loads(path.read_text())
    n = row["rounds"]
    if n < 100 or row["key"] != key or row["pages"] != pages:
        raise ValueError(f"{path} contains the wrong observations")
    [work] = row["work"]
    expected = dict(preview=None if before else True, reflow="publication" if before else "paragraph",
                    parse=pages * 2 - 1 if before else 1, measured=1, composed=1,
                    reused=pages - 1, shared=pages - 1, damage=1)
    if work != expected:
        raise ValueError(f"{path} has unexpected work {work}")
    result = dict(key=key, pages=pages, rounds=n, work=work)
    # On macOS /usr/bin/time -l reports whole-process peak resident bytes.
    log = path.with_suffix(".log")
    if log.exists():
        peak = re.search(r"(\d+)\s+maximum resident set size", log.read_text())
        if peak:
            result["peakResidentBytesMacOS"] = int(peak.group(1))
    for metric in ("ms", "requests", "bytes"):
        values = {}
        for op in ("compose", "preview", "edit"):
            seq = sorted(row[metric][op])
            if op == "compose":
                [values[op]] = seq
            else:
                if len(seq) != n:
                    raise ValueError(f"{path} missing {metric} for {op}")
                values[op] = [seq[ceil(n * p / 100) - 1] for p in (50, 95, 99)]
        result[metric] = values
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--before", action="store_true")
    args = parser.parse_args()
    print(json.dumps([summarize(args.folder, key, n, args.before) for n in (100, 500, 1000, 5000)
                      for key in ("field", "swatch", "link")], indent=2))
