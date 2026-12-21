"""Independently verify shaped code stops and recover the original #2545 pin."""
from itertools import accumulate
import json
from pathlib import Path


# hmtx advances of e, c, h, o in the committed Open Sans faces (2048 upem).
# This word has no kerning pairs or contextual substitutions in these faces.
REGULAR = [1150, 981, 1256, 1232]
FACES = {"strong": [1210, 1053, 1346, 1268], "quoted": [1020, 928, 1180, 1153]}
FIELDS = {"stops", "inner", "highlights", "slices", "hits"}


def check(condition, *message):
    if not condition:
        raise ValueError(message)


def verify(row, old, compare):
    key, observation = row["key"], row["observed"]
    mode, kind, _ = key.split("-")
    axis = 2 if mode == "vertical" else 1
    [(_, start, width)] = observation["labels"]
    style = row["config"]["codeStyle"]["inline"]
    size = style["fontSize"]["value"]
    inset = style["borderWidth"]["value"] + style["paddingX"]["value"] * size
    xs = [start + inset + n * size / 2048 for n in accumulate(FACES.get(kind, REGULAR), initial=0)]
    check(abs(xs[-1] + inset - start - width) < 1e-8, key, width, xs)

    # Keep page and cross-axis coordinates from the old host.
    for field, points in [("stops", [xs[0], xs[-1]]), ("inner", xs[1:-1])]:
        for point, x in zip(old[field], points, strict=True):
            point[axis] = x
    for field, a, b in [("highlights", 0, 4), ("slices", 1, 3)]:
        [rect] = old[field]
        rect[axis] = xs[a]
        rect[axis + 2] = xs[b] - xs[a]
    first = len(row["markdown"].split("echo", 1)[0].encode("utf-16-le")) // 2
    old["hits"] = list(range(first, first + 5))
    old["padding"] = [[first + i * 4, *p[1:]] for i, p in enumerate(old["stops"])] * 2
    for field, expected in old.items():
        error = compare(observation[field], expected, field)
        check(not error, key, error)


def prior_labels(lines, compare):
    path = Path(__file__).parent.parent / "baseline/composed/label-stops.ndjson"
    prior = {}
    for keys, values in map(json.loads, path.open()):
        check(set(values) == FIELDS and not prior.keys() & set(keys), keys)
        for key in keys:
            prior[key] = json.dumps(values, separators=(",", ":")).encode()
    check(len(prior) == 174, len(prior))
    original = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        obs = row["observed"]
        if not obs["boxes"]:
            check(obs["padding"] == [], key)
            original.append(line.replace(b',"padding":[]}', b'}'))
            continue
        suffix = prior.pop(key)
        check(set(obs) == FIELDS | {"words", "ranges", "labels", "boxes", "padding"}, key)
        verify(row, json.loads(suffix), compare)
        prefix, _ = line.split(b',"stops":')
        original.append(prefix + b',' + suffix[1:] + b',"times":[]}\n')
    check(not prior, prior.keys())
    return b"".join(original)
