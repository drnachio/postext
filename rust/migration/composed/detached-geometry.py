"""Verify corrections on the original detached-space sweep, without repinning it."""
import json
import math


def require(ok, key, detail):
    if not ok:
        raise ValueError((key, detail))


def prior_edge_hits(lines):
    """Only restore the null hits one representable step beyond the exact edge."""
    expected = {"base-85-justify-greedy": [3]}
    for width in (64, 69, 76, 80, 85, 96):
        for algo in ("best", "greedy"):
            expected[f"end-{width}-right-{algo}"] = [0, 1]
    result = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        if key in expected:
            obs = row["observed"]
            hits = obs["hits"]
            source = row["markdown"]
            right = row["config"]["page"]["width"]["value"] - 18
            previous = hits.copy()
            for at in expected.pop(key):
                require(obs["stops"][at][0] == math.nextafter(right, math.inf), key, "roundoff")
                end = len(source) if key.startswith("end-") else source.rindex("　") + 1
                require(hits[at] == end, key, "insertion address")
                previous[at] = None

            def field(values):
                return b'"hits":' + json.dumps(values, separators=(",", ":")).encode()

            require(line.count(field(hits)) == 1, key, "hit list")
            line = line.replace(field(hits), field(previous))
        result.append(line)
    require(not expected, "missing roundoff cases", expected)
    return b"".join(result)
