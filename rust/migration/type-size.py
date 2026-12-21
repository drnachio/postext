"""Inspect PDF type at different layout densities without display-list access.

Use the output directories from type-size.mjs and the native type_size example.
The proof has one page, one occurrence of the same words per physical size,
with the same upright Lora face on all hosts. Each density has its own PDF.
"""
import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
import pymupdf as fitz


SPEC = json.loads(Path(__file__).with_name("type-size.json").read_bytes())


def check(test, *args):
    if not test:
        raise ValueError(args)


def observations(doc):
    check(len(doc) == 1, doc.name, "page count")
    page = doc[0]
    check(list(page.rect) == [0, 0, 320, 700], doc.name, "paper")
    check(page.get_text().split() == SPEC["sample"].split() * len(SPEC["sizes"]), doc.name, "words")
    chars = []
    sizes = []
    coords = []
    for span in page.get_texttrace():
        for code, gid, (x, y), _ in span["chars"]:
            chars.append((code, gid))
            sizes.append(span["size"])
            coords.append((x, y))
    width = len(SPEC["sample"])
    check("".join(chr(c) for c, _ in chars) == SPEC["sample"] * len(SPEC["sizes"]), doc.name, "glyph text")
    check(all(gid > 0 for _, gid in chars), doc.name, "missing glyph")
    check(all(sizes[i] == sizes[i - i % width] for i in range(len(sizes))), doc.name, "mixed sizes")
    return chars, np.array(sizes[::width]), np.array(coords)


def pixels(page, reference, dpi):
    def rgb(p):
        pix = p.get_pixmap(dpi=dpi)
        return np.frombuffer(pix.samples, np.uint8).reshape((pix.height, pix.width, 3)).astype(np.int16)
    diff = np.abs(rgb(page) - rgb(reference)).max(axis=2)
    return dict(pixels=int(np.count_nonzero(diff)), maximum=int(diff.max()),
                mean=round(float(diff.mean()), 8))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect(src, reference, dpi):
    path = src / f"{dpi}.pdf"
    control = reference / path.name
    with fitz.open(path) as a, fitz.open(control) as b:
        x, sizes, points = observations(a)
        y, expected, positions = observations(b)
        check(x == y, path, "glyph ids")
        check(np.array_equal(expected, SPEC["sizes"]), control, "physical reference", expected)
        error = float(np.abs(points - positions).max())
        check(error < .001, path, "origin discrepancy in pt", error)
        return dict(dpi=dpi, reference=digest(control), candidate=digest(path),
                    glyphs=len(x), sizes=len(sizes), bytes=path.stat().st_size,
                    maxOriginPt=round(error, 8),
                    emErrors=[[pt, float(got)] for pt, got in zip(expected.tolist(), sizes) if pt != got],
                    pixels={str(res): pixels(a[0], b[0], res) for res in (72, 144)})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--physical", action="store_true", help="require the requested em at every density")
    parser.add_argument("--exact-pixels", action="store_true")
    args = parser.parse_args()
    results = [inspect(args.candidate, args.reference, dpi) for dpi in SPEC["dpi"]]
    report = dict(sizes=sum(v["sizes"] for v in results), glyphs=sum(v["glyphs"] for v in results),
                  wrong=sum(len(v["emErrors"]) for v in results),
                  maxOriginPt=max(v["maxOriginPt"] for v in results),
                  changed={str(r):sum(v["pixels"][str(r)]["pixels"] for v in results) for r in [72, 144]},
                  results=results)
    print(json.dumps(report, indent=2))
    if args.physical:
        check(report["wrong"] == 0, "effective em", report["wrong"])
    if args.exact_pixels:
        check(not any(report["changed"].values()), "page rasters", report["changed"])


if __name__ == "__main__":
    main()
