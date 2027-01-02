"""Check the published and native Señales PDFs for #2878.

The second input is the native file before the annotation correction.
Inspect the actual URI actions, the number tree in both directions and
the rectangles painted by this writer in page coordinates.
"""
import argparse
from collections import Counter
import re
import unicodedata

import pymupdf as pdf

# Page count, total external links and the printed codes on each note page.
EDITIONS = {
    "es": (56, 59, {15: 3, 21: 4, 26: 3, 33: 2, 42: 2}),
    "en": (52, 65, {13: 3, 18: 4, 22: 3, 29: 2, 38: 2, 43: 2}),
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def key(doc, obj, name):
    return doc.xref_get_key(obj, name)[1]


def refs(value):
    return [int(n) for n in re.findall(r"(\d+) 0 R", value)]


def numbers(doc, node):
    """The native writer stores both its arrays and its links indirectly."""
    for child in refs(key(doc, node, "Kids")):
        yield from numbers(doc, child)
    for index, target in re.findall(r"(\d+) (\d+) 0 R", key(doc, node, "Nums")):
        yield int(index), int(target)


def words(page):
    return "".join(unicodedata.normalize("NFKC", page.get_text()).split()).replace("\xad", "")


def addresses(page):
    return Counter(link["uri"] for link in page.get_links() if link["kind"] == pdf.LINK_URI)


def plates(page):
    for link in page.get_links():
        r = link["from"]
        if link["kind"] == pdf.LINK_URI and max(abs(r.width - 14 * 72 / 25.4), abs(r.width - r.height)) < .002:
            yield link


def check_plate(doc, parents, page, plate, stream):
    uri, target = plate["uri"], plate["xref"]
    require(key(doc, target, "Contents") == uri, f"wrong annotation label for {uri}")
    owner = parents[int(key(doc, target, "StructParent"))]
    require(key(doc, owner, "S") == "/Link", f"missing Link for {uri}")
    kids = key(doc, owner, "K")
    ref = re.fullmatch(r"\[(\d+) 0 R<</Type/OBJR/Pg (\d+) 0 R/Obj (\d+) 0 R>>\]", kids)
    require(ref and (int(ref[2]), int(ref[3])) == (page.xref, target), f"wrong link children for {uri}")
    figure = int(ref[1])
    require(key(doc, figure, "S") == "/Figure" and refs(key(doc, figure, "P")) == [owner], uri)
    require(key(doc, figure, "Alt") == uri and refs(key(doc, figure, "Pg")) == [page.xref], uri)
    require(key(doc, figure, "A/BBox") == key(doc, target, "Rect"), f"figure outside target for {uri}")

    sequence = key(doc, figure, "K")
    marked = re.fullmatch(r"\[<</Type/MCR/Pg (\d+) 0 R/MCID (\d+)>>\]", sequence)
    require(marked and int(marked[1]) == page.xref, f"wrong content page for {uri}")
    table = parents[int(key(doc, page.xref, "StructParents"))]
    require(refs(doc.xref_object(table))[int(marked[2])] == figure, f"wrong content parent for {uri}")
    bodies = re.findall(r"/Figure << /MCID " + marked[2] + r" >> BDC(.*?)EMC", stream, re.S)
    require(len(bodies) == 1, f"missing or repeated drawing for {uri}")
    runs = re.findall(r"([\d.]+) ([\d.]+) ([\d.]+) ([\d.]+) re\b", bodies[0])
    require(runs, f"empty code for {uri}")
    ink = pdf.Rect()
    for run in runs:
        x, y, w, h = map(float, run)
        ink |= pdf.Rect(x, y, x + w, y + h)
    # The fixture has one quiet module around each symbol.
    r = plate["from"]
    gaps = (ink.x0 - r.x0, ink.y0 - r.y0, r.x1 - ink.x1, r.y1 - ink.y1)
    require(max(abs(g - h) for g in gaps) < .002, f"ink does not fit the active area for {uri}")


def check(original, before, current, locale="es"):
    pages, links, codes = EDITIONS[locale]
    require(len(original) == len(before) == len(current) == pages, "changed pagination")
    [root] = refs(key(current, current.pdf_catalog(), "StructTreeRoot/ParentTree"))
    parents = dict(numbers(current, root))
    counts = {}
    total = 0
    for i, (old, prior, page) in enumerate(zip(original, before, current, strict=True), 1):
        require(words(old) == words(page) and prior.get_text() == page.get_text(), f"page {i} text")
        require(addresses(old) == addresses(page), f"page {i} URI actions differ from 1.x")
        total += sum(addresses(page).values())
        added = list(plates(page))
        if added:
            counts[i] = len(added)
            stream = page.read_contents().decode("latin-1")
            for link in added:
                check_plate(current, parents, page, link, stream)
        urls = Counter(link["uri"] for link in added)
        require(urls == Counter(link["uri"] for link in plates(old)), f"page {i} targets")
        require(addresses(prior) + urls == addresses(page), f"page {i} changed non-QR links")
        require(prior.get_pixmap(dpi=144).digest == page.get_pixmap(dpi=144).digest, f"page {i} pixels")
    require(counts == codes, f"{locale} expected codes {codes}, got {counts}")
    require(total == links, f"{locale} expected {links} external links, got {total}")
    print(f"{len(current)} pages, {total} URI annotations, {sum(counts.values())} linked codes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--locale", choices=EDITIONS, default="es")
    for name in ("published", "before", "after"):
        parser.add_argument(name)
    args = parser.parse_args()
    with pdf.open(args.published) as old, pdf.open(args.before) as prior, pdf.open(args.after) as new:
        check(old, prior, new, args.locale)
