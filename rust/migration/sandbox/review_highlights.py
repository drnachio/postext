#!/usr/bin/env python3
"""Check that the only new marks are the open edges of continued highlights."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import math

spec = spec_from_file_location("sandbox_review_balance", Path(__file__).with_name("review_balance.py"))
balance = module_from_spec(spec)
spec.loader.exec_module(balance)
require = balance.require
HISTORY = balance.HISTORY.with_name("sandbox-balance.json")
PRINT = {"postext-guide." + lang + "/8/" + mode
         for lang in ("ca", "de", "el", "fr", "it", "ru")
         for mode in ("paginate", "unpaginated")}
HTML = {"postext-guide." + lang + "/" + part + "/" + mode
        for lang, mode in (("el", "html-paged"), ("pt-BR", "html-paged"),
                           ("ru", "html-paged"), ("ru", "html-scroll"))
        for part in ("8", "book")}
BUILDS = PRINT | HTML


def marks(record):
    for page in record["tree"]["pages"]:
        for column in page.get("columns", []):
            for block in column["blocks"]:
                for line in block.get("lines", []):
                    yield from line.get("highlights", [])


def inspect(old, new, tally):
    key = old["key"]
    require(key in BUILDS, f"Unexpected recording {key}")
    radius, padding = (5.9375, 4.75) if key in PRINT else (2.85, 2.28)
    found = set()
    for before, after in zip(marks(old), marks(new), strict=True):
        if after == before:
            continue
        require(before["radiusLeft"] == before["radiusRight"] == radius and before["color"] == "#f3e4b2", f"{key} original ends")
        expected = dict(before)
        if after["radiusLeft"] == 0:
            end = "left"
            require(before["x"] == -padding, f"{key} continued word started away from the edge")
            expected.update(radiusLeft=0, x=0)
        else:
            end = "right"
            expected.update(radiusRight=0)
        require(end not in found, f"{key} unexpected second change to the {end} edge")
        found.add(end)
        require(math.isclose(after["width"], before["width"] - padding, abs_tol=1e-10, rel_tol=0),
                f"{key} incorrect padding")
        expected["width"] = after["width"]
        require(expected == after, f"{key} additional highlight changes")
        tally[end] += 1
        # Both recordings are temporary decoded values. Restore this one
        # verified field group before requiring literal equality everywhere.
        before.update(after)
    require(found and old == new, f"{key} additional change outside the continued highlight")


def audit(work, before, run, prior, current):
    books = {k.split("/")[0] for k in BUILDS}
    keys, tally = balance.compare(work, before, run, prior, current, HISTORY, books, inspect)
    require(keys == BUILDS, f"Unexpected highlight builds {keys ^ BUILDS}")
    require(tally == {"left": 12, "right": 12}, "Expected twelve continuations on each side")
    return dict(builds=sorted(keys), checks=dict(tally))


def summary(directory, report):
    result = balance.summary(directory, report)
    result["previousSHA256"] = balance.review.read(HISTORY)["currentSHA256"]
    return result


if __name__ == "__main__":
    balance.main(__doc__, summary, audit)
