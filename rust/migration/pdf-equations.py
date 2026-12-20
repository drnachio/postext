"""Independent observations of the pdf-host.mjs --equations controls.
Run alongside pdf-paint and pdf-diff. The PDF adapters can choose different
content operators for the same path. Compare actual page geometry in pt.
"""
from collections import Counter
import json
from pathlib import Path
import re
import sys

import fitz


def tags(doc):
    records = []
    for n in range(1, doc.xref_length()):
        # Free object numbers occur in the pdf-lib object streams.
        try:
            obj = doc.xref_object(n)
        except RuntimeError as err:
            if "cannot find object in xref" not in str(err):
                raise
            continue
        if not re.search(r"/S\s*/Formula\b", obj):
            continue
        alt = re.search(r"/Alt\s*<([a-fA-F0-9]+)>", obj)
        ids = re.findall(r"/MCID\s+(\d+)", obj)
        if not alt or not ids:
            raise ValueError(f"Formula lacks an alternative or marked content: {n}")
        records.append((int(ids[0]), bytes.fromhex(alt[1]).decode("utf-16")))
    # Each control is a single page. Content order matters, local object
    # numbers and the ids assigned to surrounding paragraphs do not.
    return [text for _, text in sorted(records)]


def ink(page):
    # The fixtures have a background and a running rule ending at 11 pt.
    # All other vector objects belong to an equation on this page.
    codes, points = [], []
    for drawing in page.get_drawings():
        if drawing["rect"].y0 < 12:
            continue
        codes.append(("path", drawing["type"], drawing["even_odd"],
                      drawing["fill"], drawing["fill_opacity"]))
        for kind, *args in drawing["items"]:
            codes.append(kind)
            for arg in args:
                if isinstance(arg, int):
                    codes.append(arg)
                else:
                    points.extend(arg)
    return codes, points


def compare(src, dst):
    cases = list(map(json.loads, (src / "cases.ndjson").open()))
    if not cases:
        raise ValueError("empty controls")
    counts = Counter()
    worst = 0
    failed = 0
    for case in cases:
        name = case["id"] + ".pdf"
        with fitz.open(src / name) as a, fitz.open(dst / name) as b:
            if len(a) != 1 or len(b) != 1:
                raise ValueError(f"expected a one-page fixture: {name}")
            fields = []
            x, y = tags(a), tags(b)
            if x != y:
                fields.append("Formula alternatives in content order")
            if a[0].get_text() != b[0].get_text():
                fields.append("extracted text")
            if "fallback" in name and "é" not in b[0].get_text():
                fields.append("fallback character")
            codes, left = ink(a[0])
            actual, right = ink(b[0])
            counts["alternatives"] += len(x)
            counts["paths"] += sum(isinstance(c, tuple) for c in codes)
            counts["cubics"] += codes.count("c")
            counts["coordinates"] += len(left)
            if codes != actual or len(left) != len(right):
                fields.append("commands or colours")
            elif left:
                delta = max(abs(p - q) for p, q in zip(left, right, strict=True))
                worst = max(worst, delta)
                if delta > 0.0001:
                    fields.append("geometry")
            if fields:
                print(json.dumps({"id": name, "fields": fields}))
                failed += 1
    print(json.dumps(dict(cases=len(cases), differing=failed, max_delta_pt=worst,
                          **counts)), file=sys.stderr)
    return bool(failed)


if __name__ == "__main__":
    sys.exit(compare(Path(sys.argv[1]), Path(sys.argv[2])))
