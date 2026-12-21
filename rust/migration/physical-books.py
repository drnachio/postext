"""Recheck PDF paint against 1.x independently of the retained native examples.

The first input is the unmodified host publication. The two native
directories must come from the same contents_publication arguments.
Run initial-check.py or contents-check.py separately for reading order.
"""
import argparse
import json
from pathlib import Path
import runpy

import numpy as np
import pymupdf as fitz


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def paint(page, dpi):
    pix = page.get_pixmap(dpi=dpi, alpha=False)
    return np.frombuffer(pix.samples, dtype=np.uint8).reshape((pix.height, pix.width, 3))


def difference(left, right, dpi):
    check(left.shape == right.shape, left.shape, right.shape)
    delta = np.max(np.abs(left.astype(np.int16) - right), axis=2)
    y, x = np.nonzero(delta)
    boxes = []
    if len(x):
        # Split disjoint rows for human inspection, in physical points.
        cuts = np.flatnonzero(np.diff(y) > 1) + 1
        for ys, xs in zip(np.split(y, cuts), np.split(x, cuts), strict=True):
            boxes.append([len(xs), *(round(float(a) * 72 / dpi, 4)
                         for a in (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1))])
    return dict(pixels=len(x), peak=int(delta.max()), regions=boxes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--initials", action="store_true")
    parser.add_argument("--exact-pixels", action="store_true")
    args = parser.parse_args()
    roots = (args.reference, args.before, args.after)
    before, after = roots[1:]
    info = [json.loads(Path(str(root) + ".json").read_bytes())["results"] for root in (before, after)]
    for left, right in zip(*info, strict=True):
        for k in ("profile", "pages", "links", "initials"):
            check(left.get(k) == right.get(k), k)
    output = {"unchanged": [], "profiles": {}}
    for path in sorted(before.iterdir()):
        if path.suffix in (".epub", ".html"):
            check(path.read_bytes() == (after / path.name).read_bytes(), path.name)
            output["unchanged"].append(path.name)
    check(len(output["unchanged"]) == 4, "reading editions")
    if args.initials:
        reader = runpy.run_path(str(Path(__file__).with_name("initial-check.py")))
        actual = reader["inspect"](after, None)
        reader["require"](actual)
        reader["native_structure"](actual)
        output["art"] = reader["same_art"](after, before)
    changed = False
    for name in ("ua1-book.pdf", "ua2-book.pdf"):
        with fitz.open(roots[0] / name) as host, fitz.open(before / name) as old, fitz.open(after / name) as new:
            check(len(host) == len(old) == len(new) == (2 if args.initials else 4), name, "page count")
            records = output["profiles"][name] = []
            for page, triple in enumerate(zip(host, old, new, strict=True)):
                for dpi in (72, 144, 288):
                    ref, a, b = [paint(p, dpi) for p in triple]
                    left, right = difference(ref, a, dpi), difference(ref, b, dpi)
                    records.append(dict(page=page, dpi=dpi, before=left["pixels"], after=right))
                    check(right["pixels"] <= left["pixels"], name, page, dpi, "more differences")
                    changed |= bool(right["pixels"])
    print(json.dumps(output, indent=2))
    if args.exact_pixels and changed:
        raise SystemExit("Full-page pixels differ")


if __name__ == "__main__":
    main()
