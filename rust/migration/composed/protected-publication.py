"""Verify the painted crop across the two states of picture_growth.rs."""
from pathlib import Path
import argparse
import re
import xml.etree.ElementTree as ET

import pymupdf as pdf
from PIL import Image

from anchor_checks import check

WHITE = (255, 255, 255)
LEFT = (231, 51, 29)
CENTER = (23, 149, 47)
RIGHT = (37, 68, 218)
LABEL = "Protected green panel"


def sample(path, pixel, grown):
    # Both margins, the remaining colored ends, and three points in
    # the protected area. The wider view includes more of both ends.
    a, b = (CENTER, CENTER) if grown else (LEFT, RIGHT)
    for x, rgb in zip((30, 105, 185, 481, 777, 850, 919), (WHITE, LEFT, a, CENTER, b, RIGHT, WHITE), strict=True):
        check(pixel(x, 1080) == rgb, (path, x, pixel(x, 1080), rgb))


def inspect(path):
    for name in ("plain", "grown"):
        folder = path / name
        grown = name == "grown"
        for file in ("picture.png", "picture.svg.png"):
            with Image.open(folder / file) as surface:
                image = surface.convert("RGB")
                sample(folder / file, lambda x, y: image.getpixel((x, y)), grown)
        art = list(ET.parse(folder / "picture.svg").iter("{http://www.w3.org/2000/svg}image"))
        check(len(art) == 1, (name, "image count"))
        check(float(art[0].attrib["width"]) > 1700 if grown else float(art[0].attrib["width"]) < 800,
              (name, "original image destination"))
        for profile in ("ua1", "ua2"):
            file = folder / (profile + ".pdf")
            with pdf.open(file) as doc:
                check(len(doc) == 2, (file, "page count"))
                first = doc[0]
                surface = first.get_pixmap(dpi=144)
                sample(file, surface.pixel, grown)
                image, = first.get_images()
                check(image[2:4] == (900, 300), (file, "resampled original"))
                figure, = [i for i in range(1, doc.xref_length()) if doc.xref_get_key(i, "S")[1] == "/Figure"]
                check(doc.xref_get_key(figure, "Alt") == ("string", LABEL), (file, "alternative"))
                kids = doc.xref_get_key(figure, "K")[1]
                check("/MCID" in kids, (file, "figure ownership"))
                caption, = map(int, re.findall(r"(\d+) 0 R", re.sub(r"<<.*?>>", "", kids)))
                check(doc.xref_get_key(caption, "S")[1] == "/Caption", (file, "caption"))
                check("/MCID" in doc.xref_get_key(caption, "K")[1], (file, "caption ownership"))
        print(name, "28 pixel checks, two tagged figures with captions")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    inspect(parser.parse_args().folder)
