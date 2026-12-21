"""Verify the line-end correction against fields from the two original 1.x captures."""
from collections import Counter
import json
from pathlib import Path


def close(a, b):
    if type(a) is list and type(b) is list:
        return len(a) == len(b) and all(close(x, y) for x, y in zip(a, b))
    if type(a) in (float, int) and type(b) in (float, int):
        return abs(a - b) <= 1e-8
    return a == b


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def paint(row, original):
    """The same words and runs. Only the end span for a hanging gap can grow."""
    obs = row["observed"]
    cfg = row["config"]
    measure = cfg["page"]["width"]["value"] - 36
    align = cfg["bodyText"]["textAlign"]
    placed = []
    ratios = [list(s) for s in original.get("spacing", obs["spacing"])]
    for i, box in enumerate(obs["boxes"]):
        runs = [r for r in original["paint"] if r[0] == i]
        delta = 0
        space = None
        if ratios[i][0] is not None and ratios[i][0] < 0:
            check(align == "justify" and runs[-1][1].endswith("　"), row["key"], i)
            check(sum(r[1] == " " for r in runs) == 1, row["key"], i)
            ratio = ratios[i][0] + 12 / 2.4
            ratios[i] = [None, ratio, 0] if ratio > 3 else [ratio, None, 0]
            space = 2.4 if ratio > 3 else ratio * 2.4
        elif align in ("right", "center") and runs and runs[-1][1].endswith("　"):
            natural = sum(r[3] for r in runs)
            if close(natural - box[2], 12) and natural > measure:
                delta = (measure - box[2]) / (2 if align == "center" else 1)
        for _, text, x, w in runs:
            new = space if text == " " and space is not None else w
            placed.append([i, text, x + delta, new])
            delta += new - w
    check(close(placed, obs["paint"]), row["key"], "paint")
    check(close(ratios, obs["spacing"]), row["key"], "space ratios")


def positions(row):
    """Reconstruct the physical gap directly from the control font advances."""
    obs = row["observed"]
    stops, marks = [], []
    expected = [n for i, c in enumerate(row["markdown"]) if c == "　" for n in (i, i + 1)]
    check(obs["hits"] == expected, row["key"], "round trip", obs["hits"], expected)
    bold = "bold-" in row["key"]
    advances = {"red": 16.44 if bold else 14.64, "blue": 21.264 if bold else 19.884,
                "300": 17.28, "000": 17.28, "": 0}
    # Tightening changes the advance of every character, including the space.
    tracking = (obs["paint"][0][3] - 21.564) / 4
    check(close(tracking, 0) or close(tracking, -.06), row["key"], "tracking", tracking)
    for i, text, x, w in obs["paint"]:
        if "　" not in text:
            continue
        _, y, _, height, _ = obs["boxes"][i]
        for part in text.split("　")[:-1]:
            x += advances[part] + tracking * len(part)
            width = 12 + tracking
            stops.extend([[x, y + height / 2], [x + width, y + height / 2]])
            marks.append([[x, y, width, height]])
            x += width
    check(close(stops, obs["stops"]), row["key"], "stops", stops, obs["stops"])
    check(close(marks, obs["highlights"]), row["key"], "highlights", marks, obs["highlights"])


def encoded(key, value):
    return ('"' + key + '":' + json.dumps(value, ensure_ascii=False, separators=(",", ":"))).encode()


def prior_hanging(lines, joints):
    """Recover the original byte stream for the unchanged SHA-256 pin."""
    path = Path(__file__).parent.parent / "baseline/composed/hanging-fields.ndjson"
    saved = {k: v for k, v in map(json.loads, path.read_bytes().splitlines()) if k.startswith("space-wide-") == joints}
    changes = Counter()
    result = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        original = saved.pop(key, {})
        if "paint" in original:
            paint(row, original)
        if "stops" in original:
            positions(row)
        for field, before in original.items():
            current = row["observed"][field]
            if before == current:
                continue
            changes[field] += 1
            actual = encoded(field, current)
            check(line.count(actual) == 1, key, field)
            line = line.replace(actual, encoded(field, before))
        result.append(line)
    check(not saved, list(saved))
    expected = Counter(paint=5, spacing=5) if joints else Counter(
        paint=33, spacing=11, stops=160, highlights=160, hits=37)
    check(changes == expected, changes)
    return b"".join(result)
