"""Verify corrections on the original detached-space sweep, without repinning it."""
from collections import defaultdict
import json
import math
from pathlib import Path
import re
import runpy

HERE = Path(__file__).parent
shared = runpy.run_path(str(HERE / "hanging-geometry.py"))
close, encoded = shared["close"], shared["encoded"]


def require(ok, key, detail):
    if not ok:
        raise ValueError((key, detail))



def cell_projection(row, original):
    """Derive the missing/reclassified cell from line text and independent EB advances."""
    key, obs, src = row["key"], row["observed"], row["markdown"]
    offset, ranges = 0, []
    for _, word in obs["words"]:
        while src[offset:offset + 1] == " ":
            offset += 1
        limit = offset + len(word.rstrip(" "))
        require(src[offset:limit] == word.rstrip(" "), key, "line text")
        ranges.append([offset, limit])
        offset = limit
    require(ranges == obs["ranges"] and offset == len(src), key, "source ranges")

    i = next(i for i, (_, text) in enumerate(obs["words"]) if "　" in text)
    text = obs["words"][i][1].rstrip(" ")
    runs = re.findall(r"[^ 　]+　?|[ 　]", text)
    advances = {"echo": 21.564, "o": 5.94, "　": 12, "red　": 26.64,
                "blue　": 31.884, "blue": 19.884, "ink": 14.904}
    width = row["config"]["page"]["width"]["value"] - 36
    align = row["config"]["bodyText"]["textAlign"]
    count = runs.count(" ")
    fixed = sum(advances[s] for s in runs if s != " ")
    natural = fixed + count * 2.4
    hang = 12 if natural > width and text.endswith("　") else 0
    require(close(obs["boxes"][i][2], natural - hang), key, "natural width")
    ratios = list(original.get("spacing", obs["spacing"]))
    space, ratios[i] = 2.4, [None, None, 0]
    if align == "justify" and count:
        ratio = (width + hang - fixed) / (count * space)
        if ratio > 3:
            ratios[i][1] = ratio
        else:
            ratios[i][0] = ratio
            space *= ratio
    require(close(ratios, obs["spacing"]), key, "justification")
    x = 18 + (width + hang - natural if align == "right" else 0)
    old = original.get("paint", obs["paint"])
    paint = [r for r in old if r[0] < i]
    for s in runs:
        w = space if s == " " else advances[s]
        paint.append([i, s, x, w])
        x += w
    paint.extend(r for r in old if r[0] > i)
    require(close(paint, obs["paint"]), key, "full cell")

    stops, marks = [], []
    for line, word, x, w in paint:
        if word.endswith("　"):
            _, y, _, h, _ = obs["boxes"][line]
            stops.extend([[x + w - 12, y + h/2], [x + w, y + h/2]])
            marks.append([[x + w - 12, y, 12, h]])
    require(close(stops, obs["stops"]), key, "caret edges")
    require(close(marks, obs["highlights"]), key, "selections")


def prior_cells(lines):
    saved = defaultdict(dict)
    for record in (HERE.parent / "baseline/composed/detached-fields.ndjson").read_text().splitlines():
        keys, field, before = json.loads(record)
        for key in keys:
            saved[key][field] = before
    restored = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        original = saved.pop(key, None)
        if original:
            cell_projection(row, original)
            for field, before in original.items():
                current = row["observed"][field]
                actual = encoded(field, current)
                require(current != before and line.count(actual) == 1, key, field)
                line = line.replace(actual, encoded(field, before))
        restored.append(line)
    require(not saved, "missing detached cells", list(saved))
    return restored

def prior_edge_hits(lines):
    """Only restore the null hits one representable step beyond the exact edge."""
    expected = {"base-85-justify-greedy": [3]}
    for width in (64, 69, 76, 80, 85, 96):
        for algo in ("best", "greedy"):
            expected[f"end-{width}-right-{algo}"] = [0, 1]
    result = []
    for line in prior_cells(lines):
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
