"""Checks shared by the standalone placement comparisons."""
import hashlib
import json
import math


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def read(path):
    # A Unicode next-line character can occur inside an authored string.
    with path.open(encoding="utf-8") as source:
        raw = [json.loads(row) for row in source]
    result = {row["key"]: row for row in raw}
    check(len(raw) == len(result), path)
    return result


def digest(obj):
    data = json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(data.encode()).hexdigest()


def percentiles(values):
    check(len(values) == 101 and all(math.isfinite(x) and x >= 0 for x in values), "sample")
    return [sorted(values)[i] for i in [50, 95, 99]]
