"""Independent PDF observations for the two tagged inline-code pages."""
import io
import re
import subprocess
import xml.etree.ElementTree as ET

import numpy as np
from PIL import Image
import pymupdf as pdf


def require(condition, *details):
    if not condition:
        raise ValueError(details)


def integral_trial(path):
    """Test one reader's CID width rounding on a disposable copy.

    Only suitable for this exact fixture, with a single Open Sans subset
    and simple Tj commands. Preserve each advance by adding the opposite
    displacement to TJ after replacing its width with an integer.
    """
    doc = pdf.open(stream=path.read_bytes(), filetype="pdf")
    page = doc[0]
    font, = [row[0] for row in page.get_fonts() if "OpenSans" in row[3]]
    desc = doc.xref_get_key(font, "DescendantFonts")[1]
    cid = int(re.fullmatch(r"\[(\d+) 0 R\]", desc)[1])
    require(doc.xref_get_key(cid, "Subtype")[1] == "/CIDFontType2", cid)
    array = doc.xref_get_key(cid, "W")[1]
    widths = [float(v) for v in re.fullmatch(r"\[1\[([0-9. ]+)\]\]", array)[1].split()]
    rounded = [int(n + 0.5) for n in widths]
    delta = [a - b for a, b in zip(rounded, widths)]
    content = page.read_contents().decode("latin1")

    def rewrite(m):
        glyphs = re.findall(r".{4}", m[2])
        require("".join(glyphs) == m[2] and all(0 < int(g, 16) <= len(delta) for g in glyphs), glyphs)
        parts = [f"<{g}> {delta[int(g, 16) - 1]:.8f}" for g in glyphs]
        return m[1] + "[" + " ".join(parts) + "] TJ"

    pattern = r"(/OpenSans-\S+ [0-9.]+ Tf\s+[^<>]+?Tm\s+)<([A-Fa-f0-9]+)> Tj"
    corrected, total = re.subn(pattern, rewrite, content)
    require(total == 30 == content.count("/OpenSans-"), total)
    doc.xref_set_key(cid, "W", "[1[" + " ".join(str(n) for n in rounded) + "]]")
    stream, = page.get_contents()
    doc.update_stream(stream, corrected.encode("latin1"))
    return pdf.open(stream=doc.tobytes(), filetype="pdf")[0]


def paths(page):
    shapes = []
    for path in page.get_drawings():
        if path["fill"] == (1., 1., 1.):
            continue
        require([v[0] for v in path["items"]] == ["l", "c"] * 4, path)
        # MuPDF coalesces two consecutive paths with identical coordinates
        # into one "fs" entry. The original book used this shared contour.
        coords = [coord for item in path["items"] for p in item[1:] for coord in p]
        for op in path["type"]:
            require(op == "fs"[len(shapes) % 2], path["type"])
            shapes.append(coords)
    require(len(shapes) == 28 and all(len(s) == 48 for s in shapes), "expected 14 fills and strokes")
    return shapes


def glyphs(path):
    root = ET.fromstring(subprocess.check_output(["pdftocairo", "-svg", str(path), "-"]))
    href = "{http://www.w3.org/1999/xlink}href"
    return [(e.get(href), float(e.get("x")), float(e.get("y")))
            for e in root.iter("{http://www.w3.org/2000/svg}use") if "glyph" in e.get(href, "")]


def image(path, dpi):
    output = subprocess.check_output(["pdftocairo", "-r", str(dpi), "-png", "-singlefile", str(path), "-"])
    with Image.open(io.BytesIO(output)) as bitmap:
        return np.asarray(bitmap.convert("RGB"), dtype=np.int16)


def independent_reader(host, native):
    a, b = [glyphs(p) for p in (host, native)]
    require(len(a) == len(b) == 226 and [g[0] for g in a] == [g[0] for g in b], "glyph order")
    delta = [max(abs(l[i] - r[i]) for l, r in zip(a, b)) for i in (1, 2)]
    require(max(delta) < 0.000002, delta)
    result = {}
    for dpi in (72, 144, 288):
        x, y = [image(p, dpi) for p in (host, native)]
        require(x.shape == y.shape, dpi)
        result[dpi] = {"channels": int(np.count_nonzero(x != y)), "max": int(np.abs(x - y).max())}
    return {"glyphs": len(a), "maxDeltaPt": delta, "raster": result}
