#!/usr/bin/env python3
"""Verify the three guide paragraphs against the 1.x recordings and the earlier Rust pages."""
import gzip
import hashlib
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path


spec = spec_from_file_location("sandbox_review_balance", Path(__file__).with_name("review_balance.py"))
balance = module_from_spec(spec)
spec.loader.exec_module(balance)
review, require, changes = balance.review, balance.require, balance.changes
HISTORY = balance.HISTORY.with_name("sandbox-notes.json")
JA, ZH = "postext-guide.ja", "postext-guide.zh-Hans"
# Prefix, former and current line counts, former and current tracking in pixels.
COMIC = ("話者名の後ろに波括弧", 6, 5, 0.37, None)
IDML = ("IDML（あい・でぃー", 5, 5, 0.0925, 0.185)
HEADERS = ("书眉与页码并非人工", 5, 4, 0.19, None)
CASES = {
    f"{JA}/11/html-paged": [COMIC],
    f"{JA}/19/html-paged": [IDML],
    f"{JA}/book/html-paged": [COMIC, IDML],
    f"{ZH}/9/html-paged": [HEADERS],
    f"{ZH}/book/html-paged": [HEADERS],
}


def blocks(tree):
    for page in tree["pages"]:
        for column in page["columns"]:
            yield from column["blocks"]


def text(block):
    return "".join(line["text"] for line in block.get("lines", [])).replace(" ", "")


def paragraph(block, matches, new):
    prefix, old_count, count, old_tracking, tracking = matches
    require(len(block["lines"]) == (count if new else old_count), f"{prefix} unexpected line count")
    require(block.get("letterSpacing") == (tracking if new else old_tracking), f"{prefix} unexpected tracking")


def records(file, expected):
    digest = hashlib.sha256()
    with gzip.open(file) as stream:
        for data in stream:
            digest.update(data)
            if any(data.startswith(b'{"key":"' + key.encode() + b'"') for key in CASES):
                row = json.loads(data)
                yield row["key"], row["tree"]
    require(digest.hexdigest() == expected, f"{file} differs from its report")


def reference(directory, report):
    """Check lines against their own source paragraph, even if a book has other page differences."""
    seen = set()
    for edition in (JA, ZH):
        source = directory.parents[1] / "cases" / edition / "ref.jsonl.gz"
        candidate = directory / (edition + ".jsonl.gz")
        fingerprints = report["editions"][edition]
        original = records(source, fingerprints["referenceSHA256"])
        current = records(candidate, fingerprints["nativeSHA256"])
        for (key, old), (name, new) in zip(original, current, strict=True):
            require(key == name and name not in seen, f"{key} changed order")
            seen.add(key)
            require(old["contentWarnings"] == new["contentWarnings"], f"{key} changed diagnostics")
            for case in CASES[key]:
                a, b = ([item for item in blocks(tree) if text(item).startswith(case[0])] for tree in (old, new))
                require(len(a) == len(b) == 1, f"{key} missing or repeated paragraph")
                paragraph(b[0], case, True)
                # The older diagnostic names a balancing lever on the two
                # Japanese blocks. Verify the actual line measurements.
                if key.startswith(JA):
                    lever = "afterDisplay" if case == COMIC else "looseParagraph"
                    require(a[0]["balancing"]["levers"] == [lever] and "balancing" not in b[0],
                            f"{key} unexpected balancing metadata")
                allowed = {"id", "contentIndex", "lines"}
                if key.startswith(JA):
                    allowed.add("balancing")
                require(changes(a[0], b[0]) <= allowed,
                        f"{key} changed paragraph geometry")
                for left, right in zip(a[0]["lines"], b[0]["lines"], strict=True):
                    require(changes(left, right) <= {"segments"}, f"{key} changed line or source position")
    require(seen == CASES.keys(), "Incomplete guide comparison")


def moved(a, b, delta, key):
    if a == b:
        return
    if isinstance(a, list):
        for x, y in zip(a, b, strict=True):
            moved(x, y, delta, key)
        return
    require(isinstance(a, dict) and a.keys() == b.keys(), f"{key} changed more than position")
    for field in changes(a, b):
        if field in {"y", "baseline", "baselineY", "bulletY"}:
            require(abs(b[field] - a[field] - delta) < 1e-6, f"{key} unexpected {field} displacement")
        else:
            moved(a[field], b[field], delta, key)


def inspect(old, new, tally):
    key = old["key"]
    require(key in CASES and changes(old, new) == {"tree"}, f"{key} unexpected build or inputs")
    a, b = old["tree"], new["tree"]
    require(changes(a, b) == {"pages", "contentWarnings"}, f"{key} changed settings")
    warnings = a["contentWarnings"].copy()
    for warning in b["contentWarnings"]:
        warnings.remove(warning)
    require(len(warnings) == len(CASES[key]) and all(w["kind"] == "cjkLooseLine" for w in warnings),
            f"{key} unexpected warnings")
    tally["looseLinesRemoved"] += len(warnings)
    found = []
    for p, q in zip(a["pages"], b["pages"], strict=True):
        require(changes(p, q) <= {"columns"}, f"{key} changed page")
        for c, d in zip(p["columns"], q["columns"], strict=True):
            require(changes(c, d) <= {"blocks", "availableHeight"}, f"{key} changed column")
            if c.get("availableHeight") != d.get("availableHeight"):
                require(key.startswith(ZH) and d["availableHeight"] - c["availableHeight"] == 32,
                        f"{key} unexpected remaining space")
                tally["extraLine"] += 1
            for x, y in zip(c["blocks"], d["blocks"], strict=True):
                if x == y:
                    continue
                require(text(x) == text(y), f"{key} changed letters")
                if x.get("letterSpacing") == y.get("letterSpacing"):
                    delta = 32 if key.startswith(JA) else -32
                    require(abs(y["bbox"]["y"] - x["bbox"]["y"] - delta) < 1e-6, f"{key} unexpected movement")
                    moved(x, y, delta, key)
                    tally["down" if delta > 0 else "up"] += 1
                    continue
                require(changes(x, y) <= {"bbox", "lines", "letterSpacing"}, f"{key} changed paragraph")
                case, = (case for case in CASES[key] if text(y).startswith(case[0]))
                paragraph(x, case, False)
                paragraph(y, case, True)
                found.append(case)
                tally["paragraphs"] += 1
    require(found == CASES[key], f"{key} unexpected paragraph changes")


def audit(work, before, run, prior, current):
    keys, tally = balance.compare(work, before, run, prior, current, HISTORY, {JA, ZH}, inspect)
    require(keys == CASES.keys(), f"Unexpected changes in {keys ^ CASES.keys()}")
    require(tally == dict(paragraphs=6, looseLinesRemoved=6, down=8, up=6, extraLine=2), f"Unexpected changes {tally}")
    return dict(builds=sorted(keys), checks=dict(tally))


def summary(directory, report):
    reference(directory, report)
    result = balance.summary(directory, report)
    result["previousSHA256"] = review.read(HISTORY)["currentSHA256"]
    return result


if __name__ == "__main__":
    balance.main(__doc__, summary, audit)
