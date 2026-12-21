"""Inspect the two-part book independently of its in-memory layout.

Compare the two 1.x directories and a Rust export. Each may have a
sibling <directory>.json with the export measurements.
"""
from argparse import ArgumentParser
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import posixpath
import re
import xml.etree.ElementTree as ET
import zipfile

import pymupdf as pdf

ROOT = Path(__file__).resolve().parent
ORIGINAL = {
    "ua1-book.html": "7804bd9433442106dc48ccaa5b6615a702b3397117a09b556f557b86cef0a51d",
    "ua1-book.pdf": "0f6781417dbad58e718182510f71b1be3e3be35809625b3519fcd49a9190238c",
    "ua2-book.pdf": "293ac6647dbbf36fd300845c1853520cae24334b5c869c380bbaa556e5dfc8b5",
    "ua1-fixed.epub": "6dd42744aac6b257a1bf9e3a7c9bbbadb944292b513c43ae88f17cfbbb834d31",
    "ua1-flow.epub": "d4d6c17a1926606ee4c6587ef8e80aaf795d49c4587211f1abaf22832833c444",
}
TITLES = ["I Headwaters", "First light", "II The estuary", "Last light"]
LEVELS = [1, 2, 1, 2]
PAGES = [3, 4, 5, 6]
RECTS = [[22, y, 258, y + h] for y, h in [(22, 24), (46, 19), (65, 24), (89, 19)]]
OPENER = [(3, [220, 243, 234]), (5, [210, 231, 250])]


def check(value, *details):
    if not value:
        raise ValueError(details)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def ref(body, field):
    match = re.search(r"/" + field + r"\s+\[?\s*(\d+)\s+0 R", body)
    return int(match[1]) if match else None


def compact(s):
    return re.sub(r"\s+", "", s)


def ink(page):
    return [[span["text"], *[round(v, 3) for v in span["origin"]], round(span["size"], 3), span["color"]]
            for block in page.get_text("dict")["blocks"] for line in block.get("lines", [])
            for span in line["spans"] if span["text"].strip()]


def read_pdf(path):
    with pdf.open(path) as doc:
        pages = [p.xref for p in doc]
        links = sorted([(p.number, list(a["from"]), a["xref"]) for p in doc for a in p.get_links()],
                       key=lambda row: (row[0], row[1][1]))
        annotations = [doc.xref_object(x) for _, _, x in links]
        targets = [pages.index(ref(o, "(?:D|Dest)")) + 1 for o in annotations]
        refs = [ref(o, "SD") for o in annotations]
        objects = {}
        for i in range(1, doc.xref_length()):
            try:
                objects[i] = doc.xref_object(i)
            except RuntimeError as err:
                if "cannot find object in xref" not in str(err):
                    raise
        roles = {i: m[1] for i, body in objects.items()
                 if "/Type /StructElem" in body and (m := re.search(r"/S /(\w+)", body))}
        structure = []
        for (_, _, annotation), destination, target in zip(links, refs, targets, strict=True):
            owner = next((i for i in roles if roles[i] == "Link" and ref(objects[i], "Obj") == annotation), None)
            reference = ref(objects.get(owner, ""), "P")
            row = ref(objects.get(reference, ""), "P")
            toc = ref(objects.get(row, ""), "P")
            valid = (roles.get(reference) == "Reference" and roles.get(row) == "TOCI"
                     and roles.get(toc) == "TOC" and "/MCID " in objects[owner])
            if "ua2" in path.name:
                valid = (valid and roles.get(destination) == "H1" and ref(objects[row], "Ref") == destination
                         and ref(objects[destination], "Pg") == pages[target - 1])
            structure.append(valid)
        boxes = []
        for p in doc:
            for d in p.get_drawings():
                if d.get("fill") and tuple(d["rect"]) == (0, 0, 280, 60):
                    boxes.append([p.number + 1, [round(c * 255) for c in d["fill"]]])
        return dict(pages=len(doc), outline=doc.get_toc(), fromPages=[s + 1 for s, _, _ in links],
                    targets=targets, rectangles=[r for _, r, _ in links], tagged=structure, panels=boxes,
                    index=ink(doc[0]), headings=[ink(doc[i])[:1] for i in range(2, len(doc))],
                    blank=[p.number + 1 for p in doc if not p.get_text().strip()],
                    headingLevels=[r for r in roles.values() if re.fullmatch(r"H\d", r)])


def text(n):
    return " ".join("".join(n.itertext()).split())


def nav_list(ol, depth=1):
    for li in ol.findall("{*}li"):
        link = li.find("{*}a")
        yield depth, link
        for nested in li.findall("{*}ol"):
            yield from nav_list(nested, depth + 1)


def read_epub(path):
    fixed = "fixed" in path.name
    with zipfile.ZipFile(path) as z:
        names = [name for name in z.namelist() if name.endswith(".xhtml")]
        nav = next(name for name in names if name.endswith("nav.xhtml"))
        docs = {name: ET.fromstring(z.read(name)) for name in names}
        opf = next(k for k in z.namelist() if k.endswith(".opf"))
        package = ET.fromstring(z.read(opf))
        files = {item.get("id"): posixpath.normpath(posixpath.join(posixpath.dirname(opf), item.get("href")))
                 for item in package.findall("{*}manifest/{*}item")}
        spine = [files[item.get("idref")] for item in package.findall("{*}spine/{*}itemref")]
        ids = {}
        for name in spine:
            for n in docs[name].iter():
                if key := n.get("id"):
                    check((name, key) not in ids, "duplicate id", name, key)
                    ids[name, key] = n

        def resolve(name, a):
            target, _, key = a.get("href").partition("#")
            to = posixpath.normpath(posixpath.join(posixpath.dirname(name), target)) if target else name
            if to not in spine or (key and (to, key) not in ids):
                return [None, None]
            copy = text(ids.get((to, key), docs[to]))
            if fixed and not copy:
                copy = text(docs[to].find("{*}body"))
            return [spine.index(to) + 1 if fixed else 0, copy[:88]]

        navs = list(nav_list(docs[nav].find(".//{*}nav/{*}ol")))
        toc = [(name, a) for name in spine for a in docs[name].findall(".//{*}a") if a.get("href")]
        return dict(navigation=[[level, text(a)] for level, a in navs],
                    navTargets=[resolve(nav, a) for _, a in navs],
                    rowTargets=[resolve(name, a) for name, a in toc],
                    rows=[text(a) for _, a in toc],
                    fixedIndex=text(docs[spine[0]].find("{*}body")) if fixed else None,
                    headings=[[n.tag[-1], text(n)] for name in spine for n in docs[name].iter()
                              if re.search(r"}h[1-6]$", n.tag)])


class HtmlRows(HTMLParser):
    def __init__(self):
        super().__init__()
        self.copy = []
        self.rows = []
        self.link = False

    def handle_starttag(self, name, attrs):
        if name == "a" and "pt-toc-link" in dict(attrs).get("class", "").split():
            self.rows.append([dict(attrs).get("href"), ""])
            self.link = True

    def handle_endtag(self, name):
        if name == "a":
            self.link = False

    def handle_data(self, data):
        if self.link:
            self.rows[-1][1] += data
        self.copy.append(data)


def decode(root):
    html = HtmlRows()
    html.feed((root / "ua1-book.html").read_text())
    html.close()
    return dict(pdf={p: read_pdf(root / (p + "-book.pdf")) for p in ("ua1", "ua2")},
                epub={k: read_epub(root / ("ua1-" + k + ".epub")) for k in ("flow", "fixed")},
                html=dict(rows=html.rows, titleOccurrences=[compact("".join(html.copy)).count(compact(t)) for t in TITLES]))


def index_ink(rows):
    return sorted([[t.strip(), *pos] for t, *pos in rows])


def inspect(data, reference, native):
    checks = {}
    for profile, p in data["pdf"].items():
        other = reference["pdf"][profile]
        checks[profile] = dict(
            layout=p["pages"] == 6 and p["blank"] == [2] and p["panels"] == [list(v) for v in OPENER],
            physical=p["targets"] == PAGES and p["rectangles"] == RECTS and p["fromPages"] == [1] * 4,
            semantic=p["tagged"] == [True] * 4 and p["headingLevels"] == ["H1"] * 4,
            navigation=p["outline"] == [list(v) for v in zip(LEVELS, TITLES, PAGES, strict=True)],
            headings=p["headings"] == other["headings"],
            index=len(p["index"]) == 10 and index_ink(p["index"]) == index_ink(other["index"]),
        )
    for kind, e in data["epub"].items():
        fixed = kind == "fixed"
        cases = checks[kind] = dict(navigation=e["navigation"] == [list(v) for v in zip(LEVELS, TITLES, strict=True)])
        for k in ("navTargets", "rowTargets"):
            cases[k] = len(e[k]) == 4 and all(
                (page == (want if fixed else 0)) and compact(title) in compact(copy or "")
                for (page, copy), title, want in zip(e[k], TITLES, PAGES, strict=True)
            )
        if native or not fixed:
            cases["headings"] = e["headings"] == [["1", t] for t in TITLES]
        if fixed:
            visible = compact(e["fixedIndex"])
            cases["index"] = all(compact(TITLES[i]) + str(PAGES[i]) in visible for i in [0, 2])
            if native:
                cases["linkText"] = len(e["rows"]) == 4 and all(
                    compact(t) + str(page) in compact(row)
                    for t, page, row in zip(TITLES, PAGES, e["rows"], strict=True))
    h = data["html"]
    checks["html"] = dict(occurrences=h["titleOccurrences"] == [3 if native else 2] * 4)
    if native:
        checks["html"]["links"] = len(h["rows"]) == 4 and all(
            link.startswith("#") and compact(t) + str(page) in compact(row)
            for t, page, (link, row) in zip(TITLES, PAGES, h["rows"], strict=True))
    return [".".join((kind, key)) for kind, checks_by_kind in checks.items() for key, ok in checks_by_kind.items() if not ok]


def pixels(root, direct):
    result = {}
    for profile in ("ua1", "ua2"):
        name = profile + "-book.pdf"
        with pdf.open(root / name) as a, pdf.open(direct / name) as b:
            result[profile] = {}
            for dpi in (72, 144, 288):
                different = []
                for i in range(len(a)):
                    if i >= len(b):
                        different.append(None)
                        continue
                    left, right = (doc[i].get_pixmap(dpi=dpi).samples for doc in (a, b))
                    different.append(0 if left == right else sum(x != y for x, y in zip(left, right, strict=True)))
                result[profile][dpi] = different
    return result


def timings(root):
    path = root.with_name(root.name + ".json")
    if not path.exists():
        return None
    data = json.loads(path.read_text())
    if not data["n"]:
        return None
    check((data["n"], data["warmup"], data["unit"]) == (101, 5, "ms"), path)
    result = {}
    for profile in data["results"]:
        for row in profile["data"]:
            key = profile["profile"] + "-" + row["name"]
            check((root / key).stat().st_size == row["bytes"], path, key)
            result[key] = {k: round(v, 6) for k, v in row.items() if k != "name"}
    check(set(ORIGINAL).issubset(result), path)
    return result


def main():
    parser = ArgumentParser()
    for arg in ("wasm", "addon", "rust"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--require-pixels", action="store_true")
    args = parser.parse_args()
    check(sha(ROOT / "part-book.json") == "0982f3c753e12fddf0572fb16ff90f57c55c5f46af0a49afd8b24466e5d824ad", "input")
    for name, digest in ORIGINAL.items():
        check(sha(args.wasm / name) == digest == sha(args.addon / name), "reference bytes", name)
    reference = decode(args.wasm)
    check(not (issues := inspect(reference, reference, False)), "original", issues)
    native = decode(args.rust)
    differences = inspect(native, reference, True)
    rasters = pixels(args.wasm, args.rust)
    print("Original pairs with identical bytes", len(ORIGINAL))
    print("Native differences", differences)
    print("Different RGB samples on each sheet", rasters)
    data = dict(sha256=ORIGINAL, nativeSha256={k: sha(args.rust / k) for k in ORIGINAL},
                original=reference, native=native, differences=differences, differentSamples=rasters,
                ms={k: timings(getattr(args, k)) for k in ("wasm", "addon", "rust")})
    if args.report:
        with args.report.open("x") as f:
            print(json.dumps(data, ensure_ascii=False, indent=2), file=f)
    if args.require or args.require_pixels:
        check(not differences, differences)
    if args.require_pixels:
        check(all(row == [0] * 6 for runs in rasters.values() for row in runs.values()), rasters)


if __name__ == "__main__":
    main()
