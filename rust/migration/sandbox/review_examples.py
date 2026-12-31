#!/usr/bin/env python3
"""Check the side figures, kept boxes and literal code in the installed Sandbox replay.

    python3 review_examples.py WORK RUN REPORT.json [--against APPROVED.json]

REPORT is the complete output of review.py on RUN, including unmodified
1.x verdicts. The supplemental digest covers every edition.
"""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import re


BIO = "bioquimica-feduchi."
PHYSICS = "openstax-fisica."
ROSETTA, GALILEO = "en-1-figure-01-01-rosetta", "en-2-figure-02-01-galileo"
HERON, JOGGER, DOGS = ("es-2-cnx-uphysics-02-" + s for s in ("02-heron", "03-jogger", "04-dogs"))
FIGURES = {
    "en/2/paginate": {ROSETTA}, "en/2/unpaginated": {ROSETTA},
    "en/3/html-paged": {GALILEO}, "en/book/html-paged": {GALILEO},
    "es/3/paginate": {HERON, JOGGER, DOGS}, "es/3/unpaginated": {HERON, JOGGER, DOGS},
    "es/3/html-paged": {HERON, DOGS}, "es/book/html-paged": {HERON, DOGS},
}
BOXES = {"es/0/paginate": 1, **{f"{lang}/{unit}/html-paged": 2 for lang in ("en", "es") for unit in ("0", "book")}}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def citations(row, expected):
    key, positions = row["key"], {}
    for i, page in enumerate(row["tree"]["pages"]):
        floats = page.get("floats", [])
        for figure in floats:
            obj = figure.get("resourceBlock")
            if not obj:
                continue
            name = obj["resource"]["id"]
            if name not in expected:
                continue
            require(name not in positions, f"{key} repeated {name}")
            source = " ".join(line["text"] for col in page["columns"] for block in col["blocks"]
                              if block.get("contentIndex") == figure["contentIndex"] for line in block["lines"])
            number = obj["number"]
            require(re.search(r"\bfig\.\s+" + re.escape(number) + r"(?!\d|\.\d)", source, re.I),
                    f"{key} {name} has no reference to {number} on page {i}")
            a = figure["bbox"]
            for other in floats:
                b = other["bbox"]
                if other is figure or a["x"] >= b["x"] + b["width"] or b["x"] >= a["x"] + a["width"]:
                    continue
                require(a["y"] + a["height"] <= b["y"] or b["y"] + b["height"] <= a["y"],
                        f"{key} {name} overlaps another object")
            positions[name] = [number, i]
    require(set(positions) == expected, f"{key} missing figure")
    return positions


def overflows(row, count):
    tree, found = row["tree"], []
    for warning in tree.get("warnings", []):
        if warning["kind"] != "calloutOverflow":
            continue
        page = tree["pages"][warning["pageIndex"]]
        area = page["contentArea"]
        box, = (b["bbox"] for b in page["floats"] if b["type"] == "callout"
                and b["sourceStart"] == warning["sourceStart"] and b["sourceEnd"] == warning["sourceEnd"])
        excess = box["y"] + box["height"] - (area["y"] + area["height"])
        require(excess > 0 and abs(excess - warning["overflowPx"]) < 1e-6,
                f"{row['key']} excess disagrees with the painted box")
        found.append([warning["pageIndex"], warning["sourceStart"], round(excess, 3)])
    require(len(found) == count, f"{row['key']} expected {count} overflow warnings")
    return found


def code_sample(row):
    """The source, literal text and three code runs must agree in the guide."""
    key = row["key"]
    # The table can continue onto a second page. Only the fragment
    # containing the syntax example owns this cell.
    fragments = (f["resourceBlock"] for p in row["tree"]["pages"] for f in p.get("floats", [])
                 if f.get("resourceBlock", {}).get("resource", {}).get("id") == "document-format")
    (table, cell), = ((t, c) for t in fragments for c in t["table"]["cells"] if (c["row"], c["col"]) == (11, 0))
    line, = cell["lines"]
    runs = [s for s in line["segments"] if s["kind"] == "chip"]
    expected = ["$…$", "$$…$$", "```abc"]
    ticks = "````" if key.startswith("postext-guide.zh-Hans/") else "`"
    source = table["resource"]["table"]["model"]["rows"][11][0]["content"]
    require(source == f"`$…$` / `$$…$$` / {ticks} ```abc {ticks}", f"{key} changed source")
    require(line["text"] == " / ".join(expected), f"{key} changed text")
    require([s["text"] for s in runs] == expected, f"{key} incomplete code")
    require(["".join(r["text"] for r in s["chip"]["runs"]) for s in runs] == expected,
            f"{key} code runs disagree with the cell")


def check_guides(work, report):
    counts = {}
    for lang in ("ar", "ca", "de", "el", "en", "es", "fr", "it", "ja", "pt-BR", "ru", "zh-Hans"):
        name = "postext-guide." + lang
        modes = ["html-paged"] if lang in ("zh-Hans", "ja") else ["html-paged", "html-scroll"]
        pending = {name + "/5/paginate", name + "/5/unpaginated"}
        pending.update(f"{name}/{unit}/{mode}" for unit in ("5", "book") for mode in modes)
        counts[lang] = len(pending)
        sha = hashlib.sha256()
        with gzip.open(work / (name + ".jsonl.gz")) as rows:
            for line in rows:
                sha.update(line)
                if line.startswith(b'{"key":') and (key := line.split(b'"', 4)[3].decode()) in pending:
                    code_sample(json.loads(line))
                    pending.remove(key)
        require(not pending, f"Missing {pending}")
        require(sha.hexdigest() == report["editions"][name]["nativeSHA256"], f"Wrong recording for {name}")
    return counts


def verify(work, report):
    encoded = json.dumps(report, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    result = dict(currentSHA256=hashlib.sha256(encoded).hexdigest(),
                  raw=report["raw"], excludingVersion=report["excludingVersion"], text=report["text"])
    for prefix, cases, check, field in ((PHYSICS, FIGURES, citations, "figures"), (BIO, BOXES, overflows, "boxes")):
        results = {}
        for lang in ("en", "es"):
            name = prefix + lang
            sha = hashlib.sha256()
            with gzip.open(work / (name + ".jsonl.gz")) as rows:
                for line in rows:
                    sha.update(line)
                    if not line.startswith(b'{"key":'):
                        continue
                    key = line.split(b'"', 4)[3].decode().removeprefix(prefix)
                    if key in cases:
                        require(key not in results, f"Duplicate {key}")
                        results[key] = check(json.loads(line), cases[key])
            require(sha.hexdigest() == report["editions"][name]["nativeSHA256"], f"Wrong recording for {name}")
        require(results.keys() == cases.keys(), f"Missing builds for {prefix}")
        result[field] = results
    result["codeSamples"] = check_guides(work, report)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("run")
    parser.add_argument("report", type=Path)
    parser.add_argument("--against", type=Path)
    options = parser.parse_args()
    evidence = verify(options.work / "out" / options.run, json.loads(options.report.read_bytes()))
    if options.against:
        require(json.loads(options.against.read_bytes()) == evidence, "The replay differs from the example review")
    print(json.dumps(evidence, indent=2, ensure_ascii=False, sort_keys=True))
