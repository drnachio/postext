"""Inspect the actual comic books written by the optional capture test."""
from collections import Counter
import argparse
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET

import numpy as np
from PIL import Image
import pymupdf as pdf

from audit import check

WEST = "West beach"
EAST = "East cliff"
BOOKS = {
    "cut": [WEST, EAST],
    "rough": [WEST, "Cloudy.", "Hush.", EAST, "Calm.", "At last.", "WHAM!"],
    "spread": ["A coast.", WEST, "Beside the sea.", EAST, "Where?"],
}


def structure(doc):
    # Traverse /K in order. Object numbers do not specify reading order.
    seen = set()

    def walk(num):
        check(num not in seen, num, "cyclic or repeated structure element")
        seen.add(num)
        kind = doc.xref_get_key(num, "S")[1]
        kids = doc.xref_get_key(num, "K")[1]
        if kind in ("/Figure", "/Span"):
            text = doc.xref_get_key(num, "Alt" if kind == "/Figure" else "ActualText")
            check(text[0] == "string" and "/MCID" in kids, num, "missing semantic content")
            yield text[1]
        else:
            check(kind in ("null", "/Document", "/Div", "/P"), num, kind)
            for item in re.findall(r"(\d+) 0 R", kids):
                yield from walk(int(item))

    root = doc.xref_get_key(doc.pdf_catalog(), "StructTreeRoot")
    check(root[0] == "xref", "missing structure tree")
    return list(walk(int(root[1].split()[0])))


def sample(plane, frame):
    x, y, w, h = frame
    for s, t, rgb in [
        (0.10, 0.50, [23, 149, 47]),
        (0.36, 0.50, [217, 64, 16]),
        (0.50, 0.08, [37, 68, 218]),
        (0.50, 0.92, [217, 64, 16]),
    ]:
        actual = plane[int(y + h * t), int(x + w * s)].tolist()
        check(actual == rgb, "panel interior, mirror or slanted divider", actual, rgb)


def difference(a, b):
    # The PDF rasterizer takes the ceiling, the native renderer rounds.
    # Measure all shared pixels without interpolating or shifting either.
    h, w, _ = a.shape
    check(abs(h - b.shape[0]) <= 1 and abs(w - b.shape[1]) <= 1, "changed extent")
    delta = abs(a[:b.shape[0], :b.shape[1]].astype(int) - b[:h, :w])
    return dict(extent=list(b.shape[:2]), mean=float(delta.mean()), maximum=int(delta.max()),
                different=int(np.count_nonzero(delta)), channels=int(delta.size))


def inspect(path):
    results = {}
    counts = Counter()
    for name, script in BOOKS.items():
        directory = path / name
        semantic = []
        pages = {}
        for file in sorted(directory.glob("*.json")):
            page = int(file.stem)
            data = json.loads(file.read_text())
            source = ET.parse(file.with_suffix(".svg"))
            semantic.extend(el.attrib["aria-label"] for el in source.iter() if "aria-label" in el.attrib)
            if name == "rough":
                check(any("stroke-dasharray" in el.attrib for el in source.iter()), "SVG whisper")
            with Image.open(file.with_suffix(".png")) as native, Image.open(file.with_suffix(".svg.png")) as svg:
                left = np.asarray(native.convert("RGB"))
                right = np.asarray(svg.convert("RGB"))
            if name == "cut":
                sample(left, data["frame"])
                sample(right, data["frame"])
                counts["interiors"] += 8
            results[file.relative_to(path).as_posix()] = report = dict(pixels=list(left.shape[:2]))
            report["svg"] = difference(left, right)
            pages[page] = (report, left, data)
            counts["illustrated"] += 1
        check(Counter(semantic) == Counter(script), name, "SVG labels", semantic)
        check(len(pages) == (2 if name == "spread" else 1), name, "missing side")
        counts["labels"] += len(semantic)
        for profile in ("basic", "ua1", "ua2"):
            with pdf.open(directory / (profile + ".pdf")) as doc:
                check(structure(doc) == script, name, profile, "tagged reading order", structure(doc))
                counts["pdf"] += 1
                counts["tagged"] += len(script)
                for number, (report, native, data) in pages.items():
                    page = doc[number]
                    text = " ".join(page.get_text().split())
                    check(text == " ".join(data["text"]), name, profile, "physical text and halo", text)
                    counts["utterances"] += len(data["text"])
                    if name == "rough":
                        check(b"] 0 d" in page.read_contents(), profile, "PDF whisper")
                    pixels = page.get_pixmap(dpi=96)
                    plane = np.frombuffer(pixels.samples, dtype=np.uint8).reshape((pixels.height, pixels.width, 3))
                    if name == "cut":
                        sample(plane, data["frame"])
                        counts["interiors"] += 4
                    report[profile] = difference(native, plane)
    return dict(counts=dict(counts), pages=results)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    evidence = inspect(args.directory)
    print(evidence["counts"])
    if args.output:
        with args.output.open("x") as stream:
            print(json.dumps(evidence, indent=2), file=stream)
