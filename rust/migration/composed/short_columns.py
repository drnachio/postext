"""Audit the #2517 change without replacing a 1.x fixture.

For the generated sweep the archive is the entire old projection. For
a book it holds only the affected rows. Reconstruct the original stream
in memory and verify its original SHA-256 before accepting a new cut.
"""
from pathlib import Path
import json
import zlib

from verify import BASE, digest


def cuts():
    changed = {
        "2-middle": (13, 31, 40), "2-repeat": (10, 8, 9, 2),
        "2-short": (10, 19), "2-orphans": (10, 19),
        "3-article": (57, 2), "3-middle": (20, 48, 16),
        "3-repeat": (14, 13, 2), "4-repeat": (18, 11),
        "4-orphans": (18, 11),
    }
    # Four rows per column. Leave at least two lines for the receiver.
    # An even full-story distribution previously needed no correction.
    for n in range(2, 5):
        for size in range(4 * n + 1, 22):
            if size % n:
                placed = min(size - 2, 4 * n)
                changed[f"{n}-series-{size}"] = (placed, size - placed)
    for n, take in ((3, 14), (4, 18)):
        for name in ("spacing", "styles", "marked", "with-pad", "half-line"):
            changed[f"{n}-{name}"] = (take, 29 - take)
        for name in ("short", "one-line"):
            changed[f"{n}-{name}"] = (5 * n, 29 - 5 * n)
    return changed


def without(obj, *fields):
    return {k: v for k, v in obj.items() if k not in fields}


def lines(frame):
    return [l for block in frame["content"] for l in block["lines"]]


def frames(doc):
    return [f for p in doc["pages"] for f in p["frames"]]


def check_story(name, old, new, sizes):
    # A print break moves the line but leaves the word, both source
    # positions, glyph measure, leading and hyphen flag intact.
    def signature(doc):
        return [(l[:3], l[3]["width"], l[3]["height"], l[5]) for f in frames(doc) for l in lines(f)]

    if signature(old) != signature(new) or tuple(len(lines(f)) for f in frames(new)) != sizes:
        raise ValueError(f"{name}: line content, source, metrics or cut changed")
    if old["config"] != new["config"] or new["warnings"] or len(old["pages"]) != len(new["pages"]):
        raise ValueError(f"{name}: configuration, warning or page count changed")
    for p, q in zip(old["pages"], new["pages"], strict=True):
        if (without(p, "frames", "log") != without(q, "frames", "log")
                or (p.get("log") != q.get("log") and (name != "4-repeat" or q.get("log")))):
            raise ValueError(f"{name}: unexpected page change")
        for a, b in zip(p["frames"], q["frames"], strict=True):
            def metadata(f):
                return without(f, "content", "center", "sourceStart", "sourceEnd", "rect", "scale", "overflowPx")
            r = b["rect"]
            if (metadata(a) != metadata(b) or b["scale"] != 1 or b["overflowPx"] != 0
                    or without(a["rect"], "height") != without(r, "height")
                    or a["rect"]["height"] not in (0, r["height"])):
                raise ValueError(f"{name}: unexpected frame or scaling")
            for line in lines(b):
                y = line[3]["y"] - r["y"]
                if y < -.01 or y + line[3]["height"] > r["height"] + .01:
                    raise ValueError(f"{name}: line outside its frame")


def verify_sweep(before, after):
    expected = cuts()
    changed = {}
    recovered = 0
    for a, b in zip(before, after, strict=True):
        if a == b:
            continue
        old, new = json.loads(a), json.loads(b)
        key = new["key"]
        if old["key"] != key or key not in expected or key in changed:
            raise ValueError(f"unexplained change to {key}")
        check_story(key, old["layout"], new["layout"], expected[key])
        changed[key] = expected[key]
        recovered += not lines(frames(old["layout"])[0])
    if changed != expected or recovered != 9:
        raise ValueError("the forty reviewed changes must restore nine blank frames")
    print("Verified 40 column corrections, 9 restored frames and 71 byte-identical controls.")


MAGAZINE = "idml-magazine-pages-0"
ITALIC = "italic 400 39.583333333333336px Georgia"
# These are the reviewed chapter changes. Every other byte must still
# reproduce the full original capture, including template and parser data.
MOVES = {
    "bound": ("56725831fc66a1a440345b827547f4c4861996e7fee6c39b647a62cbc5b5cf4f",
              (140, 48, 11), (140, 57, 2)),
    "named": ("e188f56f58387d1dc53b30bfe23b4fb479e2510bf2ae658a557f067a4d9f1c15",
              (134, 56, 50, 10), (140, 58, 52)),
}


def row_index(rows):
    idx, = [i for i, row in enumerate(rows) if row and json.loads(row)["key"] == MAGAZINE]
    return idx


def verify_chapter(name, data, after, expected):
    sha, before_cuts, after_cuts = MOVES[name]
    rows = list(after)
    idx = row_index(rows)
    before = json.loads(data)
    if before["key"] != MAGAZINE:
        raise ValueError("wrong column archive")
    old, new = before["layout"], json.loads(rows[idx])["layout"]
    sep = b',"layout":{"pages":'
    prefix, _, body = rows[idx].rpartition(sep)
    if digest(b'{"pages":' + body[:-1]) != sha:
        raise ValueError(f"{name}: current column layout differs from the reviewed correction")
    rows[idx] = prefix + sep + data.removesuffix(b"\n").rpartition(sep)[2]
    if digest(b"\n".join(rows)) != expected:
        raise ValueError(f"{name}: another chapter or the original magazine changed")

    def article(doc, sizes):
        chain = [f for f in frames(doc) if f.get("continuedFrom") or f.get("continuesTo")]
        if tuple(len(lines(f)) for f in chain) != sizes:
            raise ValueError("a receiver has an unexpected number of lines")
        return [(l[:3], l[3]["width"], l[3]["height"], l[5]) for f in chain for l in lines(f)]

    # Removing a repeated page can also change the text under the
    # centre of an overlapping frame. Keep the independent ink intact.
    def other(doc):
        return [without(f, "center") for f in frames(doc)
                if not f.get("continuedFrom") and not f.get("continuesTo") and f["id"] != "cp3:t1~1"]

    if (without(old, "pages") != without(new, "pages") or other(old) != other(new)
            or article(old, before_cuts) != article(new, after_cuts)):
        raise ValueError(f"{name}: unexpected change outside the reviewed cuts")
    print(f"Verified the original {name} pin and {sum(after_cuts)} article lines across the corrected receivers.")


def coverage(target, expected):
    """The extra page in the named trace had an eight-character continuation."""
    rows = (target / "coverage.ndjson").read_bytes().split(b"\n")
    idx = row_index(rows)
    row = json.loads(rows[idx])
    row["unmeasured"] = sorted([*row["unmeasured"], ITALIC])
    italic, = [r for r in row["requests"] if r["family"] == "Georgia" and r["style"] == "italic"]
    italic["runs"] += 1
    italic["scalars"] += 8
    rows[idx] = json.dumps(row, separators=(",", ":"), ensure_ascii=False).encode()
    if digest(b"\n".join(rows)) != expected:
        raise ValueError("font coverage changed outside the extra sheet")


def original_summary(current, baseline):
    data = current.copy()
    row = data[MAGAZINE].copy()
    old = baseline[MAGAZINE]
    if (row["layoutHash"], row["pages"], row["frames"]) != (MOVES["named"][0], 4, 12):
        raise ValueError("unexpected magazine dimensions")
    row["missing"] = sorted([*row["missing"], ITALIC])
    for key in ("layoutHash", "pages", "frames"):
        row[key] = old[key]
    data[MAGAZINE] = row
    return data


def compare(name, target, expected):
    trace = (Path(target) / "expected.ndjson").read_bytes()
    after = trace.split(b"\n")
    data = zlib.decompress((BASE / (name + "-columns.zlib")).read_bytes())
    if name == "snakes":
        if digest(data) != expected:
            raise ValueError("the archived column sweep differs from its pin")
        return verify_sweep(data.split(b"\n"), after)
    return verify_chapter(name, data, after, expected)
