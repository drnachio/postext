"""Verify the repeated-contents publication from decoded files.

Usage: python3 -B contents-check.py original-wasm original-native native-rust
Requires PyMuPDF. The six target rows, physical readings and rectangles are
checked independently of the benchmark's self-reported view.
"""
from collections import Counter
import json
from pathlib import Path
import posixpath
import re
import sys
import xml.etree.ElementTree as ET
import zipfile

import pymupdf as pdf


SOURCE = [0, 0, 0, 0, 1, 1]
DEST = [2, 2, 3, 3, 2, 3]
HEADINGS = [0, 1, 2, 3, 0, 2]
TITLES = ["The first trip", "The southern path",
          "A long journey through the hills above the town and the valley", "A bridge"]
RECTS = [(22, y, 258, y + h) for y, h in [(22, 38), (60, 16), (76, 38), (114, 16), (22, 38), (60, 38)]]


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def ref(data, name):
    match = re.search(r"/" + name + r"\s+\[?\s*(\d+)\s+0 R", data)
    check(match, "missing reference", name, data[:240])
    return int(match.group(1))


def obj(doc, i):
    return doc.xref_object(i)


def pdf_rows(path, native, modern):
    with pdf.open(path) as doc:
        check(len(doc) == 4, path, len(doc))
        pages = [p.xref for p in doc]
        links = [(p.number, a["xref"], tuple(a["from"])) for p in doc for a in p.get_links()]
        check([s for s, _, _ in links] == SOURCE, path, "sources", links)
        annotations = [obj(doc, i) for _, i, _ in links]
        targets = [pages.index(ref(o, "(?:D|Dest)")) for o in annotations]
        check(targets == DEST, path, "target pages", targets)
        rects = [r for _, _, r in links]
        for r, wanted in zip(rects, RECTS, strict=True):
            check(max(abs(a - b) for a, b in zip(r, wanted, strict=True)) < 0.001, path, "rect", r, wanted)
        if native:
            objects = {i: obj(doc, i) for i in range(1, doc.xref_length())}
            roles = {i: m[1] for i, body in objects.items()
                     if "/Type /StructElem" in body and (m := re.search(r"/S /(\w+)", body))}
            def get(kind):
                return [i for i in roles if roles[i] == kind]

            heads = [i for i in roles if roles[i] in ("H1", "H2")]
            counts = Counter(roles.values())
            for kind, n in {"TOC": 2, "TOCI": 6, "Lbl": 4, "Reference": 6, "Link": 6}.items():
                check(counts[kind] == n, path, kind, counts)
            for k, (link, (_, annot, _)) in enumerate(zip(get("Link"), links, strict=True)):
                body = objects[link]
                check(ref(body, "Obj") == annot and "/MCID " in body, path, "OBJR or text", k)
                reference = ref(body, "P")
                row = ref(objects[reference], "P")
                check(roles[reference] == "Reference" and roles[row] == "TOCI", path, "parent", k)
                check(ref(objects[row], "P") == get("TOC")[SOURCE[k]], path, "directive", k)
                if modern:
                    wanted = heads[HEADINGS[k]]
                    check(ref(objects[row], "Ref") == ref(annotations[k], "SD") == wanted, path, "structure", k)
            for p in doc:
                check("..." not in p.get_text(), path, "spoken leader", p.number)
        return rects


def epub_rows(path, fixed, native):
    docs, targets, hrefs = {}, {}, []
    with zipfile.ZipFile(path) as z:
        for name in sorted(z.namelist()):
            if not name.endswith(".xhtml") or name.endswith("nav.xhtml"):
                continue
            root = ET.fromstring(z.read(name))
            docs[name] = root
            for n in root.iter():
                if key := n.get("id"):
                    check((name, key) not in targets, path, "duplicate", name, key)
                    targets[name, key] = n
                if n.tag.endswith("}a") and n.get("href"):
                    part, _, key = n.get("href").partition("#")
                    to = posixpath.normpath(posixpath.join(posixpath.dirname(name), part)) if part else name
                    hrefs.append((name, (to, key)))
                    check("..." not in "".join(n.itertext()), path, "leader")
    check(len(hrefs) == 6, path, "link count", len(hrefs))
    if fixed:
        check([list(docs).index(name) for name, _ in hrefs] == SOURCE, path, "sources")
        check([list(docs).index(k[0]) for _, k in hrefs] == DEST, path, "pages")
    for (_, key), h in zip(hrefs, HEADINGS, strict=True):
        check(key in targets, path, "unresolved", key)
        if native or not fixed:
            target = targets[key]
            title = re.sub(r"\s+", "", "".join(target.itertext()))
            check(TITLES[h].replace(" ", "") in title, path, "wrong heading", key, title)
    return len(hrefs)


def main():
    wasm, addon, rust = map(Path, sys.argv[1:])
    for name in ("ua1-book.pdf", "ua2-book.pdf", "ua1-flow.epub", "ua1-fixed.epub", "ua1-book.html"):
        check((wasm / name).read_bytes() == (addon / name).read_bytes(), "host difference", name)
    for modern in (False, True):
        name = "ua2-book.pdf" if modern else "ua1-book.pdf"
        left = pdf_rows(wasm / name, False, modern)
        right = pdf_rows(rust / name, True, modern)
        check(left == right, name, "host rectangle drift")
    for fixed in (False, True):
        name = "ua1-fixed.epub" if fixed else "ua1-flow.epub"
        for root in (wasm, rust):
            epub_rows(root / name, fixed, root == rust)
    print(json.dumps({"pdfRectangles": 12, "pdfPageTargets": 12, "ua2HeadingTargets": 6,
                      "epubTargets": 12, "originalPairsWithIdenticalBytes": 5}))


if __name__ == "__main__":
    main()
