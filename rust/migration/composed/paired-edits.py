"""Pool native probe observations after checking every repeated composition."""
from argparse import ArgumentParser
import json
import math
from pathlib import Path


def read(path):
    rows = [json.loads(row) for row in path.read_bytes().splitlines()]
    result = {r["key"]: r for r in rows}
    if not rows or len(rows) != len(result):
        raise ValueError(path)
    return result


def percentiles(values):
    data = sorted(values)
    return [data[math.ceil(q * len(data)) - 1] for q in (.50, .95, .99)]


def pool(paths):
    data = [read(p) for p in paths]
    output = {}
    for trial in data[1:]:
        if list(trial) != list(data[0]):
            raise ValueError("the control order changed between trials")
    for key, original in data[0].items():
        if any(rows[key]["observed"] != original["observed"] for rows in data):
            raise ValueError((key, "layout changed between trials"))
        if "cost" not in original:
            continue
        pools = [rows[key]["cost"] for rows in data]
        out = {}
        for group in ("times", "requests", "bytes"):
            out[group] = {}
            for operation in pools[0][group]:
                if any(len(p[group][operation]) != 101 for p in pools):
                    raise ValueError((key, group, operation))
                out[group][operation] = percentiles(x for p in pools for x in p[group][operation])
        out["editP50"] = [percentiles(p["times"]["edit"])[0] for p in pools]
        output[key] = out
    if not output:
        raise ValueError("missing --measure")
    return output


def main():
    parser = ArgumentParser()
    parser.add_argument("--before", type=Path, nargs=5, required=True)
    parser.add_argument("--after", type=Path, nargs=5, required=True)
    args = parser.parse_args()
    before = pool(args.before)
    after = pool(args.after)
    if list(before) != list(after):
        raise ValueError("timed controls changed")
    result = {k: {"before": v, "after": after[k]} for k, v in before.items()}
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
