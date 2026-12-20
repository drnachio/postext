"""Independent observations for the native task_labels example.

Run with PyMuPDF, NumPy, Pillow and Poppler. Report raster differences
even where Unicode, ink color, stroke coverage and tick state agree.
"""
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

import fitz
import numpy as np
from PIL import Image


def png(path):
    with Image.open(path) as image:
        return np.asarray(image.convert("RGB"), np.int32)


def states(text):
    return "".join(ch for ch in text if ch in "☐☑")


def observe(stem, page):
    path = stem.with_suffix(".pdf")
    assert states(page.get_text()) == "☐☑"
    for mode in ("-raw", "-layout"):
        text = subprocess.check_output(["pdftotext", "-enc", "UTF-8", mode, path, "-"]).decode()
        order = states(text)
        assert sorted(order) == list("☐☑")
        if mode == "-raw":
            assert order == "☐☑"
        yield dict(document=stem.name, mode=mode, order=order)

    data = page.get_pixmap(dpi=150, alpha=False)
    images = {
        "native": png(stem.with_suffix(".png")),
        "MuPDF": np.frombuffer(data.samples, np.uint8).reshape((data.height, data.width, 3)).astype(np.int32),
        "Poppler": png(BytesIO(subprocess.check_output(
            ["pdftoppm", "-singlefile", "-r", "150", "-png", path]))),
    }
    # SVG and PDF consume the same native coordinates at the configured DPI.
    # An incorrectly mirrored tick or a blank inner square fails independently.
    svg = ET.parse(stem.with_suffix(".svg"))
    labels = [node for node in svg.iter() if node.get("aria-label") in ("☐", "☑")]
    assert [n.get("aria-label") for n in labels] == ["☐", "☑"]
    for i, label in enumerate(labels):
        a, b, c, d, x, y = map(float, re.fullmatch(r"matrix\((.+)\)", label.get("transform"))[1].split())
        assert (a, b, c, d) == (0.192, 0, 0, 0.192)
        assert len(label) == 1 + i and label[0].get("stroke-width") == "10"
        if i:
            assert label[1].get("d") == "M22 52L42 72L78 28"
        ref = None
        for name, image in images.items():
            crop = image[int(y)-1:int(y)+22, int(x)-1:int(x)+22]
            assert crop.shape == (23, 23, 3)
            darkest = crop.min(axis=(0, 1))
            assert abs(darkest - [35, 72, 150]).max() <= 2, (name, darkest)
            ink = crop[:, :, 0] < 140
            # The frame is present on every side. The interior covers the
            # expected check points and leaves the opposite corners clear.
            for edge in (ink[:4], ink[-4:], ink[:, :4], ink[:, -4:]):
                assert edge.sum() >= 16
            assert bool(ink[6:16, 6:16].any()) == bool(i)
            if i:
                for u, v in [(22, 52), (42, 72), (78, 28)]:
                    cx, cy = int(x % 1 + u*a) + 1, int(y % 1 + v*d) + 1
                    assert ink[cy-1:cy+2, cx-1:cx+2].any(), (name, u, v)
                assert not ink[6:9, 6:9].any()
                assert not ink[13:16, 14:17].any()
            if ref is None:
                ref = crop
            diff = abs(crop - ref)
            yield dict(document=stem.name, label=label.get("aria-label"), renderer=name,
                       ink=darkest.tolist(), pixels=int(ink.sum()),
                       maxChannel=int(diff.max()), meanChannel=round(float(diff.mean()), 4))


if __name__ == "__main__":
    for key in ("horizontal", "rtl", "vertical"):
        stem = Path(sys.argv[1]) / key
        with fitz.open(stem.with_suffix(".pdf")) as pdf:
            for row in observe(stem, pdf[0]):
                print(json.dumps(row, ensure_ascii=False))
