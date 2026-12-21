"""Verify retained stops, physical ink, accessible words and package text.

Supply the output directory from contents_publication --fields and the
corresponding 1.x directory. Each requires its sibling <output>.json file.
Use --require to make rule geometry and reflow field checks mandatory.
The inputs are the local fields-book.json publications only.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET
import zipfile

import pymupdf as fitz


SOURCE = json.loads(Path(__file__).with_name("fields-book.json").read_bytes())
WORDS = " ".join(SOURCE["reading"]).split()
LINKS = {"https://example.org/cafe": "Café", "https://example.org/pan": "5,60"}


def check(test, *args):
    if not test:
        raise ValueError(args)


def equal(x, y, eps=1e-6):
    if isinstance(x, (list, tuple)):
        return len(x) == len(y) and all(equal(a, b, eps) for a, b in zip(x, y))
    return abs(x - y) <= eps if isinstance(x, (float, int)) else x == y


def meta(path):
    data = json.loads(Path(str(path) + ".json").read_bytes())["results"]
    a, b = data
    check(a["pages"] == b["pages"] == 2 and a["positions"] == b["positions"], path, "profiles")
    fields = a["positions"]
    check(len(fields) == 16 and sum(bool(f[-1]) for f in fields) == 10, path, "field count")
    return fields


def tags(doc):
    catalog = doc.pdf_catalog()
    root = int(doc.xref_get_key(catalog, "StructTreeRoot")[1].split()[0])
    todo, seen = [root], set()
    while todo:
        n = todo.pop()
        if n in seen:
            continue
        seen.add(n)
        if n != root and doc.xref_get_key(n, "Type")[1] != "/StructElem":
            continue
        kids = doc.xref_get_key(n, "K")[1]
        todo.extend(int(k) for k in re.findall(r"(\d+) \d+ R", kids))
        if doc.xref_get_key(n, "S")[1] == "/Link":
            check("/MCID" in kids and "/OBJR" in kids, "incomplete link", kids)
            yield from map(int, re.findall(r"/Obj\s+(\d+) \d+ R", kids))


def inspect_pdf(path):
    raw = subprocess.check_output(["pdftotext", "-raw", str(path), "-"]).decode()
    check(raw.split() == WORDS, path, "poppler", raw)
    glyphs, lines, links, pixels = [], [], {}, []
    with fitz.open(path) as doc:
        check(len(doc) == 2, path, "pages")
        text = " ".join(p.get_text() for p in doc)
        check(text.split() == WORDS, path, "mupdf", text)
        annotations = []
        empty = 0
        for p in doc:
            content = p.read_contents()
            # Each leader has an empty alternate text inside an artifact.
            for mark in re.finditer(rb"/ActualText\s*(<>|<FEFF>|\(\))", content):
                prev = content[:mark.start()]
                check(prev.rfind(b"/Artifact") > prev.rfind(b"EMC"), path, "leader outside artifact")
                empty += 1
            for trace in p.get_texttrace():
                for code, gid, (x, y), _ in trace["chars"]:
                    check(gid > 0, path, ".notdef", code)
                    glyphs.append([p.number, x, y, gid, code])
            for shape in p.get_drawings():
                x, y, r, b = shape["rect"]
                if r - x > 30 and b - y < 1:
                    lines.append([p.number, x, r, (b + y) / 2, shape["width"] or b - y])
            for link in p.get_links():
                href, rect = link["uri"], link["from"]
                check(href in LINKS and href not in links, path, "extra link", href)
                found = [w[4] for w in p.get_text("words") if rect.contains(fitz.Point((w[0] + w[2]) / 2, (w[1] + w[3]) / 2))]
                check(found == [LINKS[href]], path, href, found)
                links[href] = [p.number, *rect]
                annotations.append(link["xref"])
            for dpi in [72, 144]:
                pix = p.get_pixmap(dpi=dpi)
                pixels.append(hashlib.sha256(pix.samples).hexdigest())
        check(sorted(tags(doc)) == sorted(annotations) and set(links) == set(LINKS), path, "tags")
        check(empty == 8 and len(lines) == 2, path, "leader count", empty, lines)
    return glyphs, lines, links, pixels


def compare_pdf(path, ref):
    a, lines, links, pixels = inspect_pdf(path)
    b, prior, annotations, expected = inspect_pdf(ref)
    check(len(a) == len(b) == 550, path, "painted glyphs", len(a), len(b))
    check(all(equal(links[k], r, .001) for k, r in annotations.items()), path, "link geometry")
    maximum = max(abs(x[i] - y[i]) for x, y in zip(a, b) for i in [1, 2])
    different = []
    for x, y in zip(a, b):
        check(x[0] == y[0] and x[3] == y[3] and maximum <= .001, path, "glyph", x, y)
        if x[-1] != y[-1]:
            check([x[-1], y[-1]] == [0xfffd, 0x2013], path, "scalar", x, y)
            different.append(x[-1])
    check(len(different) in (0, 26), path, "decorative en dashes", different)
    return dict(words=len(WORDS), glyphs=len(a), maxDeltaPt=round(maximum, 7), links=links,
                artifactScalars=len(different), rules=lines, ruleAgreement=equal(lines, prior, .001),
                equalRasters=sum(a == b for a, b in zip(pixels, expected, strict=True)))


def classes(element):
    return element.get("class", "").split()


def read(e):
    if e.get("aria-hidden") == "true" or e.get("role") == "doc-pagebreak":
        return " "
    gap = " " if "pt-tab-part" in classes(e) or "pt-tab-row" in classes(e) else ""
    return gap + (e.text or "") + "".join(read(x) + (x.tail or "") for x in e) + gap


def epub(path, fixed):
    rows = parts = dots = rules = 0
    reading = []
    links = []
    folder = "/pages/" if fixed else "/text/"
    with zipfile.ZipFile(path) as z:
        check(z.testzip() is None, path, "crc")
        check(z.infolist()[0].filename == "mimetype" and z.infolist()[0].compress_type == 0, path, "mimetype")
        for file in sorted(z.namelist()):
            if file.endswith((".xml", ".xhtml", ".opf", ".svg", ".ncx")):
                root = ET.fromstring(z.read(file))
                if folder not in file or not file.endswith(".xhtml"):
                    continue
                body = root.find("{*}body")
                reading += read(body).split()
                for e in body.iter():
                    if e.get("href") in LINKS:
                        check("".join(e.itertext()) == LINKS[e.get("href")], path, "link label")
                        links.append(e.get("href"))
                    names = classes(e)
                    rows += "pt-tab-row" in names
                    parts += "pt-tab-part" in names
                    dots += "pt-leader-dots" in names
                    rules += "pt-leader-rule" in names
                    if "pt-leader-rule" in names or "pt-leader-dots" in names:
                        check(e.get("aria-hidden") == "true" and not read(e).strip(), path, "decorative border")
    check(reading == WORDS and sorted(links) == sorted(LINKS), path, "epub", reading, links)
    return dict(words=len(reading), links=len(links), rows=rows, parts=parts, dots=dots, rules=rules)


def compare_hosts(path, ref):
    """Check only the corrected 1.x writer against the preserved old exports."""
    names = {p.name for p in path.iterdir() if p.suffix in (".pdf", ".html", ".epub")}
    check(names == {p.name for p in ref.iterdir() if p.suffix in (".pdf", ".html", ".epub")}
          and len(names) == 5, "1.x artifacts")
    changed = [name for name in names if (path / name).read_bytes() != (ref / name).read_bytes()]
    check(changed == ["ua1-flow.epub"], "extra publication change", changed)
    with zipfile.ZipFile(ref / changed[0]) as a, zipfile.ZipFile(path / changed[0]) as b:
        check(a.namelist() == b.namelist(), "EPUB order")
        members = [name for name in a.namelist() if a.read(name) != b.read(name)]
        check(members == ["OEBPS/text/chapter-001.xhtml"], members)
        old, new = (z.read(members[0]).decode().splitlines() for z in [a, b])
        diff = [(x, y) for x, y in zip(old, new, strict=True) if x != y]
        for (x, y), word in zip(diff, ["Azúcar", "Sal"], strict=True):
            check(word in x and word in y and "overflow-wrap:anywhere" in y,
                  "unexpected row change", word)
    return dict(artifacts=changed, entries=members, rows=len(diff))


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("directory", type=Path)
    cli.add_argument("reference", type=Path)
    cli.add_argument("--require", action="store_true")
    cli.add_argument("--corrected-epub", action="store_true", help="compare 1.x corrected to original")
    cli.add_argument("--exact-pixels", action="store_true", help="require both pages at both resolutions")
    cli.add_argument("--fonts", action="store_true", help="require mapped leader glyphs")
    args = cli.parse_args()
    d, ref = args.directory, args.reference
    placements = meta(d)
    check(equal(placements, meta(ref)), d, "field positions")
    result = dict(placements=len(placements))
    for k in ["ua1-book.pdf", "ua2-book.pdf"]:
        result[k] = compare_pdf(d / k, ref / k)
    result["fixed"] = epub(d / "ua1-fixed.epub", True)
    flow = result["flow"] = epub(d / "ua1-flow.epub", False)
    if args.corrected_epub:
        result["changed"] = compare_hosts(d, ref)
    print(json.dumps(result, indent=2))
    for k in ["ua1-book.pdf", "ua2-book.pdf"]:
        if args.exact_pixels:
            check(result[k]["equalRasters"] == 4, k, "page pixels")
        if args.fonts or args.require:
            check(result[k]["artifactScalars"] == 0, k, "unmapped glyph")
        if args.require:
            check(result[k]["ruleAgreement"], k, "rules")
    if args.require:
        check([flow[k] for k in ["rows", "parts", "dots", "rules"]] == [12, 26, 8, 2], flow)


if __name__ == "__main__":
    main()
