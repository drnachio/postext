"""Read the actual fixed publication, SVG names and tagged PDF structures."""
from collections import Counter
import json
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET
import zipfile

import pymupdf as fitz


def check(ok, *message):
    if not ok:
        raise ValueError(*message)


colours = ["#e8b04a", "#7fb2d9", "#1188aacc", "#1582c5", "#cc1133aa", "#aabbcc", "?",
           "#8c3904", "#117799cc", "#1582c5", "#092132", "#005599"]
targets = {"https://example.org/here": "here", "https://example.org/sea": "#1582c5"}


def clean(text):
    return not any(ch in text for ch in "\u2064\ue1a0")


def words(body):
    return " ".join("".join(body.itertext()).split())


def fixed(path):
    if path.suffix == ".epub":
        with zipfile.ZipFile(path) as book:
            files = [ET.fromstring(book.read(n)) for n in book.namelist() if "/pages/" in n and n.endswith(".xhtml")]
            images = [ET.fromstring(book.read(n)) for n in book.namelist() if "/art/" in n and n.endswith(".svg")]
    else:
        html = path.read_text()
        sheets = ET.fromstring(html[html.index("<main>"):html.index("</main>") + 7])
        files = [el for el in sheets if el.get("class") == "sheet"]
        images = list(sheets.iter("{http://www.w3.org/2000/svg}svg"))
    return files, images


def plain(root, name):
    return [el for el in root.iter() if name in el.get("class", "").split()]


def legacy(path):
    files, _ = fixed(path / "fixed.epub")
    text = " ".join(map(words, files))
    check(len(files) == 3 and clean(text), path)
    for term in ["52,5", "hot & cold", "<5 & 7>", "بغداد", "here", "number 13", "Black"]:
        check(text.count(term) == 1, term, path)

def overlay(path, old):
    files, images = fixed(path)
    ref, art = fixed(old)
    check(len(files) == len(images) == len(art) == len(ref) == 3, path)
    names = []
    fields, links, samples, boxes = [], [], [], []
    for page, before, image, old_image in zip(files, ref, images, art, strict=True):
        check(clean(ET.tostring(page, encoding="unicode")) and clean(ET.tostring(image, encoding="unicode")), path)
        for picture in [image, old_image]:
            for el in picture.iter():
                if el.get("role") == "img" and picture is image:
                    names.append(el.get("aria-label", ""))
                el.attrib.pop("aria-label", None)
        check(ET.tostring(image) == ET.tostring(old_image), "art changed", path)
        check([el.attrib for el in plain(page, "line")] == [el.attrib for el in plain(before, "line")],
              "changed line geometry", path)
        for layer in plain(page, "copy"):
            for el in layer.iter():
                if el.get("href", "").startswith("https://"):
                    links.append(el.get("href"))
                if el.get("data-pt-field"):
                    fields.append(el.get("aria-label"))
                if "pt-swatch" in el.get("class", "").split():
                    samples.append(el.get("aria-label"))
                if "pt-chip" in el.get("class", "").split():
                    boxes.append(words(el))
    text = " ".join(names)
    check(links == list(targets), "links", links)
    check(fields == ["row.price", "answer"], "fields", fields)
    check(samples == colours and len(boxes) == 24, "objects", samples, len(boxes))
    for term in ["بغداد", "مصر 21", "52,5", "hot & cold", "<5 & 7>", "number 13", "Black"]:
        check(boxes.count(term) == 1 and text.count(term) == 1, term, boxes, text)
    for ink, count in Counter(colours).items():
        check(text.count(ink) == count, "accessible colour", ink, text)
    return dict(pages=len(files), names=len(names), swatches=len(samples), labels=len(boxes),
                linkCount=len(links), fields=fields)


def rectangles(path, sizes):
    files, _ = fixed(path)
    positions = {}

    def bounds(node, x, y, w, h):
        values = {k: float(v) * 0.01 for k, v in
                  re.findall(r"(?:^|;)(left|top|width|height):([0-9.-]+)%", node.get("style", ""))}
        return x + w * values["left"], y + h * values["top"], w * values["width"], h * values["height"]

    for i, (page, size) in enumerate(zip(files, sizes, strict=True)):
        for line in plain(page, "line"):
            for box in plain(line, "pt-object"):
                anchors = [n.get("href") for n in box if n.get("href")]
                if anchors:
                    check(len(anchors) == 1, "anchor count", anchors)
                    x, y, w, h = bounds(box, *bounds(line, 0, 0, *size))
                    positions[anchors[0]] = [i, x, y, x + w, y + h]
    return positions


def geometry(path, new, out):
    with fitz.open(new / "ua1-book.pdf") as doc:
        sizes = [(p.rect.width, p.rect.height) for p in doc]
    expected = rectangles(new / path, sizes)
    check(set(expected) == set(targets), "overlay targets", expected)
    for name in ("ua1-book.pdf", "ua2-book.pdf"):
        for url, area in out[name]["areas"].items():
            check(all(abs(a - b) < 0.00005 for a, b in zip(expected[url], area, strict=True)),
                  "box placement in points", path, name, url, expected[url], area)


def proof(path, old):
    with fitz.open(old) as a, fitz.open(path) as b:
        check(len(a) == len(b) == 3, path)
        links = {}
        fields = {}
        raster = 0
        for before, after in zip(a, b, strict=True):
            for dpi in [72, 144, 288]:
                x = before.get_pixmap(dpi=dpi)
                y = after.get_pixmap(dpi=dpi)
                check((x.width, x.height, x.samples) == (y.width, y.height, y.samples), path, dpi, after.number)
                raster += 1
            for link in after.get_links():
                url = link["uri"]
                check(url in targets and url not in links, path, url)
                rect = link["from"]
                check(not rect.is_empty and after.rect.contains(rect), url, rect)
                check(b.xref_get_key(link["xref"], "Contents") == ("string", targets[url]), url, link)
                check(b.xref_get_key(link["xref"], "StructParent")[0] == "int", url, link)
                links[url] = [after.number, *rect]
            for field in after.widgets():
                fields[field.field_name] = field.field_value
            check(clean(after.get_text()), path, "placeholder")
        check(fields == {"row.price": "52,5", "answer": ""}, path, fields)
        check(set(links) == set(targets), path, links)
        logical = [b.xref_get_key(k, "ActualText")[1] for k in range(1, b.xref_length())
                   if b.xref_get_key(k, "ActualText")[0] == "string"]
        check(Counter(logical) == Counter(["بغداد", "مصر 21"]), "logical values", path, logical)
        figures = []
        for i in range(1, b.xref_length()):
            if b.xref_get_key(i, "S") == ("name", "/Figure"):
                figures.append(b.xref_get_key(i, "Alt")[1])
                check("/BBox" in b.xref_object(i), "missing figure extent", i)
        check(Counter(figures) == Counter(colours), path, figures)
        return dict(rasters=raster, figures=len(figures), areas=links, fields=fields)


if __name__ == "__main__":
    wasm, addon, old, new = map(Path, sys.argv[1:])
    legacy(wasm)
    legacy(addon)
    check((old / "page.png").read_bytes() == (new / "page.png").read_bytes(), "PNG changed")
    check(clean((new / "page.svg").read_text()), "SVG placeholder")
    out = {}
    for file in ("ua1-book.pdf", "ua2-book.pdf", "ua1-fixed.epub", "ua1-book.html"):
        fn = proof if file.endswith("pdf") else overlay
        out[file] = fn(new / file, old / file)
    for file in ("ua1-fixed.epub", "ua1-book.html"):
        geometry(file, new, out)
    print(json.dumps(out, indent=2))
