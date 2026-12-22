"""Inspect text, navigation, ink and reading order independently (#2571)."""
import argparse
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET
import zipfile

import pymupdf as pdf
from verify import read, samples


def flat(text):
    return "".join(text.casefold().split())


class Reading(HTMLParser):
    """Ignore navigation, hidden artwork, scripts and metadata."""
    skip = ("svg", "nav", "script", "style", "head", "template")
    void = ("area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr")

    def __init__(self):
        super().__init__()
        self.level = 0
        self.words = []

    def handle_starttag(self, name, attrs):
        if name in self.void:
            return
        if self.level or name in self.skip or dict(attrs).get("aria-hidden") == "true":
            self.level += 1

    def handle_endtag(self, name):
        if name not in self.void and self.level:
            self.level -= 1

    def handle_data(self, data):
        if not self.level:
            self.words.append(data)

    def text(self):
        return flat(" ".join(self.words))


def html(payload):
    reader = Reading()
    reader.feed(payload.decode())
    reader.close()
    return reader.text()


def contents(path):
    if path.suffix == ".html":
        return html(path.read_bytes())
    with zipfile.ZipFile(path) as book:
        if path.suffix == ".epub":
            import posixpath
            root = ET.fromstring(book.read("META-INF/container.xml")).find(".//{*}rootfile").get("full-path")
            package = ET.fromstring(book.read(root))
            items = {e.get("id"): e.get("href") for e in package.findall(".//{*}manifest/{*}item")}
            return "".join(html(book.read(posixpath.normpath(posixpath.join(posixpath.dirname(root), items[p.get("idref")]))))
                           for p in package.findall(".//{*}spine/{*}itemref"))
        if path.suffix == ".idml":
            paths = [name for name in book.namelist() if name.startswith("Stories/Story_")]
            leaf = "Content"
        else:
            paths, leaf = ["word/document.xml"], "t"
        return flat("".join(e.text or "" for p in paths for e in ET.fromstring(book.read(p)).iterfind(".//{*}" + leaf)))


def page_data(path):
    with pdf.open(path) as doc:
        tags = []
        for i in range(1, doc.xref_length()):
            if doc.xref_get_key(i, "Type")[1] == "/StructElem":
                tags.append((doc.xref_get_key(i, "S")[1], doc.xref_get_key(i, "K")[1] != "null"))
        return {
            "toc": doc.get_toc(),
            "text": [flat(p.get_text()) for p in doc],
            "pictures": [len(p.get_image_info()) for p in doc],
            "rgb": {str(dpi): [hashlib.sha256(p.get_pixmap(dpi=dpi).samples).hexdigest() for p in doc]
                    for dpi in [72, 144, 288]},
            "marked": [len(re.findall(rb"/MCID\b", p.read_contents())) for p in doc],
            "tags": [[kind, live] for kind, live in tags if kind != "/Document"],
        }


def same_ink(path, second):
    """Check each output condition against its own unchanged baseline.
    Keep the cross-profile colour difference visible independently.
    """
    import numpy as np
    before = Path(__file__).parent.parent / "results/sections/profile-before.json"
    baseline = json.loads(before.read_text())["result"]
    for field in ("rgb", "text", "toc", "pictures"):
        assert second[field] == baseline[field], (field, "PDF/A-4 regression")
    changes = {}
    with pdf.open(path / "book.pdf") as a, pdf.open(path / "ua2.pdf") as b:
        for index, (first, next_page) in enumerate(zip(a, b, strict=True)):
            assert first.read_contents() == next_page.read_contents(), index
            for dpi in [72, 144, 288]:
                pixels = [np.frombuffer(p.get_pixmap(dpi=dpi).samples, dtype=np.uint8).astype(np.int16)
                          for p in (first, next_page)]
                diff = np.abs(pixels[1] - pixels[0])
                changes.setdefault(str(dpi), []).append(dict(channels=int(np.count_nonzero(diff)), peak=int(diff.max())))
    return {"rgb": second["rgb"], "crossProfileDifference": changes}


def pdf_reading(path, groups):
    """Check both directions of the lesson's flat structure and decode
    the text of each element in isolation. Only an in-memory copy changes.
    This fixture has a single stream per page and no nested marked text.
    """
    refs = lambda value: [int(x) for x in re.findall(r"(\d+) 0 R", value)]
    expected = [(i, "/H1" if name.startswith("title-") else "/P", text)
                for i, group in enumerate(groups) for name, text in group]
    with pdf.open(stream=path.read_bytes(), filetype="pdf") as doc:
        def key(ref, k):
            return doc.xref_get_key(ref, k)[1]

        root, = refs(key(doc.pdf_catalog(), "StructTreeRoot"))
        book, = refs(key(root, "K"))
        assert key(book, "S") == "/Document"
        nodes = refs(key(book, "K"))
        assert len(nodes) == len(expected)
        parent, = refs(key(root, "ParentTree"))
        parents = {int(k): refs(doc.xref_object(int(x))) for k, x in
                   re.findall(r"(\d+)\s+(\d+) 0 R", key(parent, "Nums"))}
        streams = [p.read_contents() for p in doc]
        pattern = re.compile(rb"/(H1|P) << /MCID (\d+) >> BDC(.*?)EMC", re.S)
        owned = [[] for _ in doc]
        decoded = []
        for ref, (page, role, text) in zip(nodes, expected):
            assert key(ref, "S") == role and refs(key(ref, "P")) == [book]
            pairs = re.findall(r"/Pg\s*(\d+) 0 R\s*/MCID\s*(\d+)", key(ref, "K"))
            assert pairs and all(int(p) == doc[page].xref for p, _ in pairs)
            ids = [int(k) for _, k in pairs]
            start = len(owned[page])
            assert ids == list(range(start, start + len(ids)))
            owned[page].extend([ref] * len(ids))
            keep = set(ids)
            part = pattern.sub(lambda m: m[0] if int(m[2]) in keep else b" ", streams[page])
            stream, = doc[page].get_contents()
            doc.update_stream(stream, part)
            actual = flat(doc[page].get_text())
            assert actual == text, (path, page, role, ids, actual, text)
            decoded.append([page, role, ids, actual])
        for page, owners in enumerate(owned):
            assert parents[int(key(doc[page].xref, "StructParents"))] == owners
            assert len(owners) == len(pattern.findall(streams[page]))
            for role, k, _ in pattern.findall(streams[page]):
                assert key(owners[int(k)], "S") == "/" + role.decode("ascii")
        return decoded


def verify_publication(path, expected, require):
    lines = expected["pages"]
    labels = [[1, p["headings"][0]["text"], i + 1] for i, p in enumerate(lines)]
    groups = [[[e["id"], flat(" ".join(l[0] for l in e["lines"]))] for e in p["header"] if e["lines"]]
              for p in lines]
    text = ["".join(s for _, s in group) for group in groups]
    assert list(map(len, groups)) == [5, 6, 5]
    tree = page_data(path / "book.pdf")
    assert tree["toc"] == labels and tree["text"] == text and tree["pictures"] == [1, 1, 1], path
    formats = {}
    for name in ["book.html", "flow.html", "fixed.epub", "flow.epub", "fixed.docx", "book.idml"]:
        if not (path / name).exists():
            continue
        printed = contents(path / name)
        paragraphs = [e for group in groups for e in group if e[0].startswith("body-")]
        assert len(paragraphs) == 9
        counts = [printed.count(s) for _, s in paragraphs]
        order = ["".join(v for _, v in page) in printed for page in groups]
        formats[name] = {"paragraphOccurrences": counts, "pageOrder": order}
        if require and name.endswith((".html", ".epub")):
            assert counts == [1] * 9, (path, name, counts)
            assert all(order), (path, name, order)
    if require:
        assert all(tree["marked"]), (path, "missing PDF text associations")
        tree["reading"] = pdf_reading(path / "book.pdf", groups)
        if (path / "ua2.pdf").exists():
            second = page_data(path / "ua2.pdf")
            tree["secondProfile"] = same_ink(path, second)
            assert pdf_reading(path / "ua2.pdf", groups) == tree["reading"]
            for i, group in enumerate(groups, 1):
                svg = ET.parse(path / f"page-{i}.svg")
                labels = [(e.get("role"), flat(e.get("aria-label"))) for e in svg.iter() if e.get("aria-label")]
                assert labels == [("heading" if name.startswith("title-") else "img", s) for name, s in group]
            tree["svgElements"] = [len(g) for g in groups]
        kinds = [t for t, children in tree["tags"] if children]
        assert kinds.count("/H1") == 3 and kinds.count("/P") == 13, (path, kinds)
    tree["formats"] = formats
    return tree


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("commands", type=Path, help="directory with wasm, native and rust CLI results")
    parser.add_argument("sdk", type=Path)
    parser.add_argument("--require-reading", action="store_true")
    parser.add_argument("--require-warnings", action="store_true")
    parser.add_argument("--baseline", type=Path)
    args = parser.parse_args()
    expected = read(args.reference)["our-world"]
    reports = {}
    for host in ("wasm", "native", "rust", "sdk"):
        here = args.sdk if host == "sdk" else args.commands / host
        data = verify_publication(here, expected, args.require_reading and host in ("rust", "sdk"))
        if host != "sdk":
            data["warnings"] = {}
            for name in ["book.pdf", "book.html", "fixed.epub", "flow.epub"]:
                info = json.loads((here / (name + ".json")).read_text())
                data["warnings"][name] = [w for w in info.get("warnings", []) if w["kind"] == "contentInConfig"]
        reports[host] = data
    if args.require_reading:
        assert reports["sdk"]["secondProfile"]
        assert reports["sdk"]["reading"] == reports["rust"]["reading"]
    assert reports["wasm"] == reports["native"], "old mode publication mismatch"
    assert all(v["rgb"] == reports["wasm"]["rgb"] for v in reports.values()), "different page ink"
    if args.baseline:
        assert json.loads(args.baseline.read_text())["wasm"] == reports["wasm"], "1.x reference changed"
    if args.require_warnings:
        # The native report preserves the machine code of every diagnostic
        # alongside the 1.x kind. Here the two values must be identical.
        expected = {
            name: [w | {"code": w["kind"]} for w in warnings]
            for name, warnings in reports["wasm"]["warnings"].items()
        }
        assert reports["rust"]["warnings"] == expected
        assert all(len(v) == 3 for v in reports["rust"]["warnings"].values())
    costs = {}
    for r in json.loads((args.sdk / "report.json").read_text()):
        costs[r["name"]] = {"size": r["bytes"], "ms": samples(r["ms"]), "allocations": samples(r["allocations"]),
                            "requested": samples(r["requested"]), "diagnostics": r["diagnostics"]}
    reports["exports"] = costs
    print(json.dumps(reports, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
