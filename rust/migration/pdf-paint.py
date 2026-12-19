"""Independent PDF navigation, attachment, form and pixel observations.

Install PyMuPDF and numpy for this test only. Run after pdf-diff.py using
the same two directories. Every nonidentical raster is reported. Pass
--exact-pixels to fail on it as well as on structural differences.
"""
from collections import Counter
import json
from pathlib import Path
import sys

import fitz
import numpy as np


def coords(values):
    return [round(v, 3) for v in values] if values is not None else None


def inspect(doc):
    values = dict(bookmarks=doc.get_toc(), labels=doc.get_page_labels(),
                  boxes=[], fields=[], links=[], targets=[])
    for i, p in enumerate(doc):
        values["boxes"].append([coords(box) for box in (
            p.mediabox, p.cropbox, p.trimbox, p.bleedbox, p.artbox)])
        for w in p.widgets():
            values["fields"].append([
                i, w.field_name, w.field_label, w.field_flags, w.field_type_string,
                w.field_value, coords(w.rect), round(w.text_fontsize, 3),
                w.text_maxlen, w.choice_values])
        for link in p.get_links():
            values["links"].append([i, coords(link["from"])])
            values["targets"].append([i, link["kind"], link.get("uri"),
                                      link.get("page"), coords(link.get("to"))])
    return values


def rgb(page):
    pix = page.get_pixmap(matrix=fitz.Matrix(2, 2), alpha=False)
    return np.frombuffer(pix.samples, dtype=np.uint8).reshape((pix.height, pix.width, 3)).astype(np.float32)


def compare(left, right, name, differences):
    def record(field, before, after):
        differences[field] += 1
        print(json.dumps(dict(id=name, field=field, expected=before, native=after), ensure_ascii=False))

    a, b = inspect(left), inspect(right)
    for k in a:
        if a[k] != b[k]:
            record(k, a[k], b[k])
    for key in sorted(set(left.embfile_names()) | set(right.embfile_names())):
        x = left.embfile_get(key) if key in left.embfile_names() else None
        y = right.embfile_get(key) if key in right.embfile_names() else None
        if x != y:
            record("attachment:" + key, len(x) if x is not None else None, len(y) if y is not None else None)
    for i, (p, q) in enumerate(zip(left, right)):
        x, y = rgb(p), rgb(q)
        if x.shape != y.shape:
            record("size", x.shape, y.shape)
            continue
        d = np.abs(x - y)
        if d.any():
            differences["pixels"] += 1
            print(json.dumps(dict(id=name, field="pixels", page=i,
                                  changed=int(np.any(d, axis=2).sum()), area=d.shape[0]*d.shape[1],
                                  max=int(d.max()), rmse=float(np.sqrt(np.mean(d*d)))/255)))


if __name__ == "__main__":
    a, b = map(Path, sys.argv[1:3])
    cases = list(map(json.loads, (a / "cases.ndjson").open()))
    if not cases:
        raise SystemExit("Empty control")
    differences = Counter()
    for c in cases:
        name = c["id"] + ".pdf"
        with fitz.open(a / name) as left, fitz.open(b / name) as right:
            compare(left, right, name, differences)
    print(json.dumps(dict(cases=len(cases), differences=differences)), file=sys.stderr)
    if "--exact-pixels" not in sys.argv[3:]:
        differences.pop("pixels", None)
    sys.exit(bool(differences))
