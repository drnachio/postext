"""Inspect text, glyph paint and marked structure separately from file validation.

Requires PyMuPDF and pdftotext as independent test tools.
The manuscript is the oracle for reading. Compare exports without
correcting the original hosts, even where they agree with each other.
"""
import argparse
import html
import json
from pathlib import Path
import re
import subprocess
import zipfile

import pymupdf as fitz


def words(s):
    return " ".join(s.split())


def original():
    text = json.loads(Path(__file__).with_name("initial-book.json").read_text())["markdown"]
    rows = [s for s in text.splitlines() if s and not s.startswith(":::")]
    return [re.sub(r"\[(.+?)\]\([^)]+\)", r"\1", s.replace("*", "")) for s in rows]


def compare(actual):
    expected = original()
    value = words(actual)
    return dict(complete=value == words(" ".join(expected)),
                missing=[p[:20] for p in expected if words(p) not in value])


def copy_text(x):
    return html.unescape(re.sub(r"<[^>]*>", "", x))


def markup(pages):
    body = "\n".join(s.split("<body", 1)[1].split(">", 1)[1].split("</body>", 1)[0] for s in pages)
    main = re.search(r"<main\b[^>]*>(.*)</main>", body, flags=re.DOTALL)
    if main:
        body = main[1]
    body = re.sub(r"<(svg|script|style)\b[^>]*>.*?</\1>", "", body, flags=re.DOTALL)
    href = r'<a\b[^>]*\bhref="https://example.org/river"[^>]*>(.*?)</a>'
    linked = "".join(copy_text(m) for m in re.findall(href, body, re.DOTALL))
    text = copy_text(body)
    return dict(**compare(text), link=linked, initials=len(re.findall(r'\bclass="pt-dropcap ', body)))


def tree(doc):
    # Follow the catalog's actual structure. Unreachable objects and
    # free numbers in cross-reference streams carry no logical text.
    top = int(doc.xref_get_key(doc.pdf_catalog(), "StructTreeRoot")[1].split()[0])
    todo, seen = [top], set()
    while todo:
        n = todo.pop()
        if n in seen:
            continue
        seen.add(n)
        if n != top and doc.xref_get_key(n, "Type")[1] != "/StructElem":
            continue
        kids = doc.xref_get_key(n, "K")[1]
        todo.extend(reversed([int(k) for k in re.findall(r"(\d+) \d+ R", kids)]))
        if doc.xref_get_key(n, "S")[1] == "/Span":
            yield n


def pdf(file, before):
    raw = subprocess.check_output(["pdftotext", "-raw", str(file), "-"]).decode()
    with fitz.open(file) as doc:
        visual = []
        if before:
            with fitz.open(before / file.name) as old:
                assert len(doc) == len(old)
                for page in doc:
                    for dpi in [72, 144]:
                        a = page.get_pixmap(dpi=dpi)
                        b = old[page.number].get_pixmap(dpi=dpi)
                        if (a.width, a.height, a.samples) != (b.width, b.height, b.samples):
                            visual.append([page.number, dpi])
        logical = []
        for n in tree(doc):
            typ, value = doc.xref_get_key(n, "ActualText")
            if typ != "string" or not value:
                continue
            parent = doc.xref_get_key(n, "P")[1]
            kind = doc.xref_get_key(int(parent.split()[0]), "S")[1]
            children = doc.xref_get_key(n, "K")[1]
            logical.append([value, kind, children.count("/MCID")])
        links = [l["from"] for page in doc for l in page.get_links() if l.get("uri") == "https://example.org/river"]
        independent = compare("\n".join(page.get_text() for page in doc))
        return dict(poppler=compare(raw), mupdf=independent, span=logical, annotations=len(links),
                    paint=visual if before else None)


def inspect(root, before):
    record = json.loads(Path(str(root) + ".json").read_bytes())["results"]
    assert record[0]["initials"] == record[1]["initials"]
    out = dict(pages=record[0]["pages"], initials=record[0]["initials"])
    for f in sorted(root.iterdir()):
        if f.suffix == ".pdf":
            out[f.name] = pdf(f, before)
        elif f.suffix == ".html":
            out[f.name] = markup([f.read_text()])
        elif f.suffix == ".epub":
            with zipfile.ZipFile(f) as z:
                out[f.name] = markup([z.read(fn).decode() for fn in z.namelist()
                                      if fn.endswith(".xhtml") and not fn.endswith("nav.xhtml")])
    return out


def same_art(root, before):
    def html_art(directory):
        text = (directory / "ua1-book.html").read_bytes()
        return re.findall(rb"<svg\b.*?</svg>", text, flags=re.DOTALL)

    def epub_art(directory):
        with zipfile.ZipFile(directory / "ua1-fixed.epub") as z:
            return {k: z.read(k) for k in z.namelist() if k.endswith(".svg")}

    def links(directory, file):
        with fitz.open(directory / file) as doc:
            return [[page.number, list(entry["from"]), entry.get("uri")]
                    for page in doc for entry in page.get_links()]

    assert len(html_art(root)) == len(epub_art(root)) == 2
    assert html_art(root) == html_art(before)
    assert epub_art(root) == epub_art(before)
    for name in ("ua1-book.pdf", "ua2-book.pdf"):
        assert len(links(root, name)) == 2
        assert links(root, name) == links(before, name)
    return dict(html=2, fixed=2, rectangles=4)


def native_reading(data):
    native_structure(data)
    for name in ("ua1-book.pdf", "ua2-book.pdf"):
        assert data[name]["paint"] == [], data[name]


def native_structure(data):
    for name in ("ua1-book.pdf", "ua2-book.pdf"):
        record = data[name]
        assert record["mupdf"]["complete"], record
        assert record["annotations"] == 2
        for word, owner, mcids in record["span"]:
            assert owner == ("/Link" if word == "Riverside" else "/P"), record
            assert mcids >= (1 if word == "A " else 2), record


def require(result):
    expected = ["Half", "“Meet", "A ", "Álvaro", "«Inside", "Riverside", "Clouds", "Walking"]
    assert [r[1] for r in result["initials"]] == [w.rstrip() for w in expected]
    for name in ["ua1-book.pdf", "ua2-book.pdf"]:
        pdf = result[name]
        assert sorted(s[0] for s in pdf["span"]) == sorted(expected), pdf
        assert pdf["poppler"]["complete"] and pdf["annotations"] >= 1 and not pdf["paint"], pdf
    for name in ["ua1-book.html", "ua1-fixed.epub", "ua1-flow.epub", "ua1-flow.html"]:
        if name == "ua1-flow.html" and name not in result:
            continue
        r = result[name]
        assert r["complete"] and r["link"] == "Riverside", (name, r)
        if "flow" in name:
            assert r["initials"] == len(expected), (name, r)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dir", type=Path)
    parser.add_argument("--before", type=Path, help="same writer and fonts before changing text ownership")
    parser.add_argument("--check", action="store_true", help="require the manuscript, links and marked word")
    parser.add_argument("--native", action="store_true", help="require both PDF readers, link ownership and identical art")
    args = parser.parse_args()
    if args.native and not args.before:
        parser.error("--native needs --before")
    data = inspect(args.dir, args.before)
    if args.native:
        data["same_art"] = same_art(args.dir, args.before)
    print(json.dumps(data, ensure_ascii=False, indent=2))
    if args.check or args.native:
        require(data)
    if args.native:
        native_reading(data)
