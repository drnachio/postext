"""Physical reference bounds for a quarter-turned display item."""


def bounds(item):
    box = item["rect"]
    w, h = box["width"], box["height"]
    x, y = box["x"], box["y"]
    if item.get("rotate") in (90, -90, 270):
        x, y, w, h = x + (w - h)/2, y + (h - w)/2, h, w
    return [x, y, w, h]
