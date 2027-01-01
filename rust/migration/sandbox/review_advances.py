#!/usr/bin/env python3
"""Verify the widths of three Japanese index lines and the unchanged surrounding books."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path

spec = spec_from_file_location("sandbox_review_balance", Path(__file__).with_name("review_balance.py"))
balance = module_from_spec(spec)
spec.loader.exec_module(balance)
require = balance.require
HISTORY = balance.HISTORY.with_name("sandbox-highlights.json")
GUIDE = "postext-guide.ja"
# Zero-based page and block, printed reference, original line width.
LINES = {
    f"{GUIDE}/18/paginate": (1, 16, "29", 318.2049999999999),
    f"{GUIDE}/18/html-paged": (0, 8, "29", 152.73839999999998),
    f"{GUIDE}/book/html-paged": (88, 8, "21", 152.73839999999998),
}


def inspect(old, new, tally):
    key = old["key"]
    require(key in LINES, f"Unexpected recording {key}")
    page, block, number, width = LINES[key]
    line = old["tree"]["pages"][page]["columns"][1]["blocks"][block]["lines"][0]
    segments = line["segments"]
    require(line["text"] == f"Knuth–Plass法, {number}", f"{key} changed index entry")
    require([s["text"] for s in segments] == ["Knuth", "–", "Plass法", ",", " ", number],
            f"{key} changed segments")
    require(line["bbox"]["width"] == width, f"{key} changed original width")
    # Derive the new width solely from the previously reviewed recording.
    advance = 0.0
    for segment in segments:
        advance += segment["width"]
    line["bbox"]["width"] = advance
    require(line["bbox"]["width"] > width and old == new, f"{key} unexpected change")
    tally["widths"] += 1
    tally["segments"] += len(segments)


def audit(work, before, run, prior, current):
    keys, tally = balance.compare(work, before, run, prior, current, HISTORY, {GUIDE}, inspect)
    require(keys == set(LINES), f"Unexpected index recordings {keys ^ set(LINES)}")
    return dict(builds=sorted(keys), checks=dict(tally))


def summary(directory, report):
    result = balance.summary(directory, report)
    result["previousSHA256"] = balance.review.read(HISTORY)["currentSHA256"]
    return result


if __name__ == "__main__":
    balance.main(__doc__, summary, audit)
