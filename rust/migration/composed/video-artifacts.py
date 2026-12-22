"""Inspect video artwork in actual publications. Use the paired 1.x host as the oracle."""
import argparse
from base64 import b64decode
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET
from zipfile import ZipFile

from PIL import Image
import pymupdf

from anchor_checks import read, check, digest
from video_bounds import bounds
import poster_xml

XLINK = "{http://www.w3.org/1999/xlink}href"
REL = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"
STILL = Path(__file__).resolve().parents[3] / "packages/postext-idml/corpus/pictures/lamp.png"
MOVIE = Path(__file__).resolve().parents[3] / "cookbook/pendulum-lab-video-players/assets/pendulum-small.mp4"
NAMES = {"svg", "png", "pdf", "html", "html-flow", "epub", "epub-fixed", "docx",
         "facsimile", "idml", "jats", "scorm"}


def close(a, b):
    return len(a) == len(b) and all(abs(x-y) < 1e-5 for x, y in zip(a, b))


def modules(key, w):
    q = w["video"]["qr"]
    p = w["items"][-2]["rect"]
    for row, line in enumerate(q["rows"]):
        for col, b in enumerate(line):
            x, y = [(t + q["quietZone"] + .5) * q["moduleSize"] for t in (col, row)]
            if key == "cw-empty":
                x, y = p["width"] - y, x
            yield p["x"] + x, p["y"] + y, b == "1"


def pixels(w, dpi, reader):
    total = 0
    for x, y, black in modules(w["key"], w):
        rgb = reader(int(x*dpi/72), int(y*dpi/72))
        check(tuple(rgb) == ((0, 0, 0) if black else (255, 255, 255)), (w["key"], dpi, x, y, rgb))
        total += 1
    return total


def package(file, movie):
    with ZipFile(file) as z:
        check(z.testzip() is None, file)
        parts = {name: z.read(name) for name in z.namelist()}
    check(all(movie not in data for data in parts.values()), (file, "movie in package"))
    return parts


def elements(tree, name):
    return tree.findall(f".//{{*}}{name}")


def one(seq):
    items = list(seq)
    check(len(items) == 1, ("expected one entry", len(items)))
    return items[0]


def drawing(data, w, standalone=False):
    root = ET.fromstring(data)
    if standalone:
        a = one(elements(root, "a"))
        check(a.attrib.get(XLINK) == w["video"]["link"] and a.attrib["aria-label"] == "Velero", w["key"])
    check(b"Velero" in data and b'fill="#295aa3"' in data, (w["key"], "name or play control"))
    photos = elements(root, "image")
    if w["items"][0]["kind"] == "image":
        uri = one(photos).attrib[XLINK]
        check(uri.startswith("data:image/png;base64,") and b64decode(uri.split(",", 1)[1]) == STILL.read_bytes(),
              (w["key"], "still"))
    else:
        check(not photos and b'fill="#1f1f1f"' in data, (w["key"], "fallback"))
    # Standalone Word source layout can choose a different width. Resolve
    # run positions relative to the upper-left finder and compare in modules.
    runs = [r for r in elements(root, "rect") if r.attrib.get("fill") == "#000000"]
    check(len(runs) == len(w["runs"]), (w["key"], len(runs)))
    x, y, m = [float(runs[0].attrib[k]) for k in ("x", "y", "height")]
    qr = w["video"]["qr"]
    for run, ref in zip(runs, w["runs"], strict=True):
        a, b, c, d = [float(run.attrib[k]) for k in ("x", "y", "width", "height")]
        u, v, s, t = [ref[k]/qr["moduleSize"] for k in ("x", "y", "w", "h")]
        check(close([(a-x)/m, (b-y)/m, c/m, d/m], [u-qr["quietZone"], v-qr["quietZone"], s, t]),
              (w["key"], "module runs"))
    return len(runs)


def word(parts, w):
    doc = ET.fromstring(parts["word/document.xml"])
    prop = one(e for e in elements(doc, "docPr") if e.attrib.get("descr") == "Velero")
    rid = one(elements(prop, "hlinkClick")).attrib[REL]
    rels = ET.fromstring(parts["word/_rels/document.xml.rels"])
    link = one(e for e in rels if e.attrib["Id"] == rid)
    check(link.attrib.get("TargetMode") == "External" and link.attrib["Target"] == w["video"]["link"], w["key"])
    png = one(v for n, v in parts.items() if n.startswith("word/media/") and n.endswith(".png"))
    svg = one(v for n, v in parts.items() if n.endswith(".svg"))
    root = ET.fromstring(svg)
    with Image.open(BytesIO(png)) as image:
        bitmap = image.convert("RGB")
        expected = (31, 31, 31) if w["items"][0]["kind"] == "rect" else (245, 240, 225)
        check(bitmap.width > 500 and bitmap.height > 300 and bitmap.getpixel((1, 1)) == expected and
              bitmap.getpixel((bitmap.width//2, bitmap.height//2)) == (255, 255, 255), (w["key"], "Word preview"))
        # These components are local to the Word frame, before any anchor rotation.
        first = next(r for r in elements(root, "rect") if r.attrib.get("fill") == "#000000")
        x, y, m = [float(first.attrib[k]) for k in ("x", "y", "height")]
        sx = bitmap.width / float(root.attrib["width"])
        sy = bitmap.height / float(root.attrib["height"])
        for j, line in enumerate(w["video"]["qr"]["rows"]):
            for i, b in enumerate(line):
                rgb = bitmap.getpixel((int((x+(i+.5)*m)*sx), int((y+(j+.5)*m)*sy)))
                check(rgb == ((0, 0, 0) if b == "1" else (255, 255, 255)), (w["key"], "Word code", i, j))
    return svg


def indesign(parts, w):
    root = ET.fromstring(parts["designmap.xml"])
    source = one(elements(root, "HyperlinkPageItemSource"))
    link = one(elements(root, "Hyperlink"))
    dst = one(elements(root, "HyperlinkURLDestination"))
    check(link.attrib["Source"] == source.attrib["Self"] and one(elements(link, "Destination")).text ==
          dst.attrib["Self"] and dst.attrib["DestinationURL"] == w["video"]["link"], w["key"])
    frame = one(rect for k, v in parts.items() if k.startswith("Spreads/")
                for rect in elements(ET.fromstring(v), "Rectangle") if rect.attrib["Self"] == source.attrib["SourcePageItem"])
    check(one(elements(frame, "ObjectExportOption")).attrib["CustomAltText"] == "Velero", w["key"])
    return b64decode(one(elements(frame, "Contents")).text)


def reader_links(data, w, fixed):
    name = w["key"]
    link = w["video"]["link"].encode()
    a = one(a for a in re.findall(rb"<a [^>]+>", data) if b'href="' + link + b'"' in a)
    if fixed:
        check(b'aria-label="Velero"' in a, (name, "fixed alt"))
        values = [float(x) for x in re.findall(rb"(?:left|top|width|height):([0-9.]+)%", a)]
        expected = [n*100/d for n, d in zip(bounds(w["items"][0]), (176, 224, 176, 224))]
        check(close(values, expected), (name, "fixed target", values, expected))
    else:
        check(b'alt="Velero"' in data, (name, "flow alt"))


def audit(base, w, req, movie, *, combined):
    key = w["key"]
    files = {f.parent.name: f for f in base.glob("*/book")}
    check(files.keys() == NAMES and all(movie not in f.read_bytes() for f in files.values()), key)
    counts = Counter(files=len(files))
    with Image.open(files["png"]) as bitmap:
        counts["pngModules"] += pixels(w, 150, lambda x, y: bitmap.getpixel((x, y))[:3])
    box = bounds(w["items"][0])
    for file in [files["pdf"], base/"ua1.pdf", base/"ua2.pdf"]:
        with pymupdf.open(stream=file.read_bytes(), filetype="pdf") as doc:
            page = doc[w["page"]]
            link = one(page.get_links())
            r = link["from"]
            check(link.get("uri") == w["video"]["link"] and close([r.x0, r.y0, r.width, r.height], box),
                  (key, file, link))
            pix = page.get_pixmap(matrix=pymupdf.Matrix(4, 4))
            counts["pdfModules"] += pixels(w, 288, pix.pixel)
            counts["pdfLinks"] += 1
    counts["runs"] += drawing(files["svg"].read_bytes(), w, True)
    for name in ("html", "html-flow"):
        html = files[name].read_bytes()
        reader_links(html, w, name == "html")
        if name == "html":
            art = one(re.findall(rb"<svg .*?</svg>", html, re.DOTALL)[w["page"]:w["page"]+1])
        else:
            art = b64decode(one(re.findall(rb'data:image/svg\+xml;base64,([^"]+)', html)))
        counts["runs"] += drawing(art, w)
    for name in ("epub", "epub-fixed", "scorm"):
        parts = package(files[name], movie)
        text = b"\n".join(v for n, v in parts.items() if n.endswith(".xhtml"))
        reader_links(text, w, name == "epub-fixed")
        art = one(v for n, v in parts.items() if n.endswith(".svg") and b"Velero" in v)
        counts["runs"] += drawing(art, w)
    for name in ("docx", "facsimile", "idml"):
        parts = package(files[name], movie)
        if name == "idml" and w["items"][0]["kind"] == "image" and not combined:
            counts["runs"] += poster_xml.inspect(parts, w, STILL.read_bytes())
            counts["editable"] += 1
            continue
        art = (indesign if name == "idml" else word)(parts, w)
        if name != "idml":
            counts["wordModules"] += w["video"]["qr"]["size"]**2
        counts["runs"] += drawing(art, w)
    # JATS preserves the authored URL, including its original time spelling.
    media = one(elements(ET.parse(files["jats"]), "media"))
    check(media.attrib[XLINK] == req["resource"]["video"]["url"] and
          one(elements(media, "alt-text")).text == "Velero", (key, "article media"))
    return counts


def main(args):
    inputs, oracle = read(args.inputs), read(args.reference)
    runs = ("compact-empty-local", "compact-poster-local", "expanded-empty-watch", "expanded-poster-watch", "cw-empty")
    counts = Counter()
    rows = []
    movie = MOVIE.read_bytes()
    for key in runs:
        result = audit(args.directory/key, oracle[key], inputs[key], movie, combined=args.combined_poster)
        rows.append(dict(key=key, source=digest(inputs[key]), totals=result))
        counts.update(result)
    check(counts["editable"] == (0 if args.combined_poster else 2), "editable frames")
    print(counts)
    if args.output:
        with args.output.open("x") as f:
            print(json.dumps(dict(totals=counts, rows=rows), indent=2), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "reference", "directory"):
        p.add_argument(name, type=Path)
    p.add_argument("--combined-poster", action="store_true", help="inspect prior SVG-only IDML from #2594")
    p.add_argument("--output", type=Path)
    main(p.parse_args())
