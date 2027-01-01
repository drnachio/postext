#!/usr/bin/env python3
"""Verify the additions to embedded formula SVG against the earlier page trees."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import re
import xml.etree.ElementTree as ET

spec = spec_from_file_location("sandbox_review_balance", Path(__file__).with_name("review_balance.py"))
balance = module_from_spec(spec)
spec.loader.exec_module(balance)
require = balance.require
HISTORY = balance.HISTORY.with_name("sandbox-advances.json")
CHAPTERS = {"openstax-fisica.en": 2, "openstax-fisica.es": 3, "postext-guide.de": 6, "postext-guide.el": 6}
TEXT = re.compile(r"<text [^<>]*>[^<>]*</text>")


def drawing(key, old, new, tally):
    svg = new["svg"]
    require(TEXT.sub("", svg) == old["svg"], f"{key} changed existing SVG bytes")
    previous = old["fallbackText"]
    require(previous and balance.changes(old, new) == {"svg"}, f"{key} changed formula data")
    paths = 0
    letters = []
    for element in ET.fromstring(svg).iter():
        kind = element.tag.rsplit("}", 1)[-1]
        if kind == "path":
            paths += 1
        if kind != "text":
            continue
        attrs = dict(element.attrib)
        matrix = re.fullmatch(r"matrix\(1 0 0 1 (\S+) (\S+)\)", attrs.pop("transform"))
        size = attrs.pop("font-size")
        require(matrix and size.endswith("px") and attrs.pop("font-family") == "serif",
                f"{key} unexpected type or transform")
        letters.append(dict(text=element.text, x=float(matrix[1]), y=float(matrix[2]),
                            em=float(size[:-2]), fill=attrs.pop("fill"), beforePath=paths))
        require(not attrs and not len(element), f"{key} unexpected text attributes or content")
        tally["letter " + element.text] += 1
    require(letters == previous and paths == len(old["paths"]), f"{key} wrong order, text, position or ink")
    tally["drawings"] += 1
    tally["letters"] += len(letters)


def inspect(old, new, tally):
    key = old["key"]

    def compare(a, b, where):
        if a == b:
            return
        if isinstance(a, list) and isinstance(b, list):
            for entry, current in zip(a, b, strict=True):
                compare(entry, current, where + "[]")
        elif isinstance(a, dict) and isinstance(b, dict) and a.keys() == b.keys():
            if where == ".tree.pages[].columns[].blocks[].mathRender":
                drawing(key, a, b, tally)
                tally["display"] += 1
            elif where == ".tree.pages[].columns[].blocks[].lines[].segments[].mathRender":
                drawing(key, a, b, tally)
                tally["inline"] += 1
            else:
                for field in a:
                    compare(a[field], b[field], where + "." + field)
        else:
            raise ValueError(f"{key} unexpected change at {where}")

    compare(old, new, "")


def audit(work, before, run, prior, current):
    keys, tally = balance.compare(work, before, run, prior, current, HISTORY, set(CHAPTERS), inspect)
    expected = {f"{name}/{chapter}/{mode}" for name, chapter in CHAPTERS.items()
                for mode in ("paginate", "unpaginated", "html-paged", "html-scroll")}
    expected.update(f"{name}/book/{mode}" for name in CHAPTERS for mode in ("html-paged", "html-scroll"))
    require(keys == expected, f"Unexpected changes in {keys ^ expected}")
    return dict(builds=sorted(keys), checks=dict(tally))


def summary(directory, report):
    result = balance.summary(directory, report)
    result["previousSHA256"] = balance.review.read(HISTORY)["currentSHA256"]
    return result


if __name__ == "__main__":
    balance.main(__doc__, summary, audit)
