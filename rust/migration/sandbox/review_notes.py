#!/usr/bin/env python3
"""Check the larger chapter note bounds and QR groups against earlier native pages."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path


spec = spec_from_file_location("sandbox_review_balance", Path(__file__).with_name("review_balance.py"))
balance = module_from_spec(spec)
spec.loader.exec_module(balance)
review, require, changes = balance.review, balance.require, balance.changes
HISTORY = balance.HISTORY.with_name("sandbox-formula-ink.json")
FOLDERS = {"senales.en", "senales.es", "openstax-fisica.en", "openstax-fisica.es"}


def reviewed():
    for name, chapter in review.NOTE_BOUNDS:
        yield f"{name}/{chapter}/html-scroll"
        yield f"{name}/book/html-scroll"
    for name, chapters, html in (("senales.en", [3, 8, 9], [3, 4, 9]), ("senales.es", [3], [3, 5])):
        for mode in ("paginate", "unpaginated"):
            for chapter in chapters:
                yield f"{name}/{chapter}/{mode}"
        for chapter in [*html, "book"]:
            yield f"{name}/{chapter}/html-paged"


def envelopes(key, before, after, tally):
    """The union includes the upper groups. The only change is its top."""
    require(changes(before, after) == {"footnoteAreas"}, f"{key} changed page content")
    item = (before["index"], "footnoteAreas", None, None, None)
    for a, b in zip(before["footnoteAreas"], after["footnoteAreas"], strict=True):
        if a != b:
            require(changes(a, b) == {"bbox"} and review.note_envelope(key, item, a["bbox"], b["bbox"]),
                    f"{key} changed notes or separator")
            tally["envelopes"] += 1


def addresses(tree):
    return [f"{p['index']}.{c['index']}.{i} {block['type']}"
            for p in tree["pages"] for c in p["columns"] for i, block in enumerate(c["blocks"])]


def ordinary(column):
    return [b for b in column["blocks"] if not b.get("footnoteNote")]


def page(key, old, new, tally):
    require(changes(old, new) <= {"columns", "footnoteAreas"}, f"{key} changed sheet or float")
    areas = {f["columnIndex"]: f for f in new["footnoteAreas"]}
    for a, b in zip(old["columns"], new["columns"], strict=True):
        require(changes(a, b) <= {"blocks", "bbox", "availableHeight"} and ordinary(a) == ordinary(b),
                f"{key} changed main text")
        require(changes(a["bbox"], b["bbox"]) <= {"height"}, f"{key} moved column")
        notes = [v for v in b["blocks"] if v.get("footnoteNote")]
        if not notes:
            require(b["index"] not in areas, f"{key} left empty note area")
            continue
        band = areas[b["index"]]
        require([v["footnoteNote"] for v in notes] == band["noteIds"], f"{key} wrong note order")
        top = max([b["bbox"]["y"]] + [balance.foot(v["bbox"]) for v in ordinary(b)])
        require(top <= band["bbox"]["y"] + 1e-6 and balance.foot(band["bbox"]) <= balance.foot(b["bbox"]) + 1e-6,
                f"{key} notes outside column or over body text")
        y = band["rule"]["y"] + band["rule"]["lineWidthPx"] / 2
        for note in notes:
            require(note["bbox"]["y"] + 1e-6 >= y, f"{key} overlapping notes")
            y = balance.foot(note["bbox"])
        require(y <= balance.foot(band["bbox"]) + 1e-6, f"{key} note outside its area")
    tally["notePages"] += 1


def lines(key, tree, tally, previous):
    """Compare every note line, including source addresses and QR modules.

    A row may join a previous fragment of its own note. Its top and column
    can change, and the block start becomes that of the joined note.
    """
    for sheet in tree["pages"]:
        for column in sheet["columns"]:
            for block in column["blocks"]:
                if not block.get("footnoteNote"):
                    continue
                meta = {k: v for k, v in block.items()
                        if k not in ("bbox", "pageIndex", "columnIndex", "id", "sourceStart", "lines")}
                for n, line in enumerate(block["lines"]):
                    row = dict(line)
                    rect = dict(row.pop("bbox"))
                    x, y = rect.pop("x"), rect.pop("y")
                    row["bbox"] = rect
                    row["baseline"] = round(row["baseline"] - y, 7)
                    row["x"] = round(x - block["bbox"]["x"], 7)
                    if measure := row.get("measure"):
                        row["measure"] = dict(measure, x=round(measure["x"] - block["bbox"]["x"], 7))
                    if qr := row.get("qr"):
                        row["qr"] = dict(qr, dx=round(qr["dx"], 7))
                        require(n == 0 and qr["dx"] >= 0 and qr["dy"] >= 0 and
                                qr["dx"] + qr["side"] <= block["bbox"]["width"] + 1e-6,
                                f"{key} QR outside its line")
                        if qr["dy"] + qr["side"] > block["bbox"]["height"] + 1e-6:
                            require(previous, f"{key} QR crosses column break")
                            tally["oldOverflows"] += 1
                        if not previous:
                            tally["symbols"] += 1
                    yield meta, row


def inspect(old, new, tally):
    key = old["key"]
    require(key in set(reviewed()) and changes(old, new) <= {"blocks", "tree"}, f"{key} changed inputs")
    a, b = old["tree"], new["tree"]
    require(changes(a, b) == {"pages"}, f"{key} changed settings, convergence or diagnostics")
    physics = key.startswith("openstax-fisica.")
    if physics:
        require(old["blocks"] == new["blocks"], f"{key} changed block order")
    else:
        for record in (old, new):
            require(addresses(record["tree"]) == record["blocks"], f"{key} stale block index")
        for x, y in zip(lines(key, a, tally, True), lines(key, b, tally, False), strict=True):
            require(x == y, f"{key} changed note, source or QR data")
            tally["noteLines"] += 1
    for p, q in zip(a["pages"], b["pages"], strict=True):
        if p != q:
            (envelopes if physics else page)(key, p, q, tally)


def audit(work, before, run, prior, current):
    keys, tally = balance.compare(work, before, run, prior, current, HISTORY, FOLDERS, inspect)
    require(keys == set(reviewed()), f"Unexpected changes in {keys ^ set(reviewed())}")
    require(tally == dict(envelopes=6, notePages=22, noteLines=325, symbols=65, oldOverflows=18),
            f"Unexpected note changes {tally}")
    return dict(builds=sorted(keys), checks=dict(tally))


def summary(directory, report):
    result = balance.summary(directory, report)
    result["previousSHA256"] = review.read(HISTORY)["currentSHA256"]
    return result


if __name__ == "__main__":
    balance.main(__doc__, summary, audit)
