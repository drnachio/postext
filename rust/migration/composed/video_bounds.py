"""Physical bounds and normalized video control records for the two writers."""
from anchor_checks import check


def bounds(item):
    box = item["rect"]
    w, h = box["width"], box["height"]
    x, y = box["x"], box["y"]
    if item.get("rotate") in (90, -90, 270):
        x, y, w, h = x + (w - h)/2, y + (h - w)/2, h, w
    return [x, y, w, h]


def records(items):
    for item in items:
        kind = item["kind"]
        if kind == "image":
            yield [kind, item["fileId"]]
            continue
        fill = item.get("fill", "").lower()
        if kind == "rect":
            yield ["rect", fill, bounds(item), item.get("radius", 0)]
            continue
        check(kind == "path", kind)
        stroke = item.get("stroke")
        if stroke:
            stroke = [stroke["color"].lower(), stroke["widthPx"], stroke["join"]]
        for sub in item["subpaths"]:
            if [p["op"] for p in sub] == ["M", "L", "L", "L", "Z"]:
                xs, ys = ([p[axis] for p in sub[:-1]] for axis in ("x", "y"))
                yield ["rect", fill, [min(xs), min(ys), max(xs)-min(xs), max(ys)-min(ys)], 0]
            else:
                yield ["path", fill, sub, stroke]


def fixed(value):
    # Same 1e-5 layout pixel unit as the independent plate corpus.
    if isinstance(value, float):
        return round(value * 100000)
    if type(value) is int:
        return value * 100000
    if isinstance(value, dict):
        return {k: fixed(v) for k, v in value.items()}
    if isinstance(value, list):
        return [fixed(v) for v in value]
    return value
