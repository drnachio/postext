"""Verify the placed Japanese edition in two directions and two PDF profiles."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile

import fitz
import numpy as np


BASE = "私の先生は本を見た。「本」と書いた。先生の本。何人に見せた。"
LABELS = ["せん", "せい", "ほん", "ほん", "せんせい", "なんにん"]
LINK = "https://example.org/jp"
TONE = (128, 39, 66)
MARK = "#802742"


def resolve(prefix, direction):
    return Path(f"{prefix}-{direction}")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pdf_objects(doc):
    for i in range(1, doc.xref_length()):
        try:
            yield i, doc.xref_object(i)
        except RuntimeError as err:
            # pdf-lib leaves holes in the cross-reference table.
            if "cannot find object in xref" not in str(err):
                raise


def structure(doc, verify=False):
    objects = dict(pdf_objects(doc))
    kinds = {}
    for i, o in objects.items():
        if "/Type /StructElem" in o and (s := re.search(r"/S /(\w+)", o)):
            kinds[i] = s[1]
    pairs = 0
    for i, kind in kinds.items():
        if kind != "Ruby":
            continue
        direct = re.search(r"/K\s*\[([^\]]*)\]", objects[i])[1]
        child = list(map(int, re.findall(r"(\d+) 0 R", direct)))
        assert [kinds[j] for j in child] == ["RB", "RT"]
        for j in child:
            assert f"/P {i} 0 R" in objects[j] and "/MCID " in objects[j]
        pairs += 1
    counts = Counter(kinds.values())
    assert pairs == counts["RB"] == counts["RT"]
    if verify:
        # Follow the tree. The six annotations are painted at the
        # end of each line and have non-consecutive content ids.
        logical = []

        def walk(i, parent):
            if kinds.get(i) == "RT":
                assert doc.xref_get_key(i, "Lang") == ("string", "ja")
                logical.append((doc.xref_get_key(i, "ActualText")[1], parent))
                return
            children = doc.xref_get_key(i, "K")[1]
            for ref in re.findall(r"(\d+) 0 R", children):
                j = int(ref)
                if j in kinds:
                    walk(j, kinds[i] if kinds.get(j) == "Ruby" else parent)

        top = doc.xref_get_key(doc.pdf_catalog(), "StructTreeRoot")[1]
        walk(int(top.split()[0]), None)
        assert logical == [(t, "Link" if i == 4 else "P") for i, t in enumerate(LABELS)], logical
    return pairs


def plain(path, page):
    def poppler(*args):
        buf = subprocess.check_output(["pdftotext", *args, str(path), "-"])
        return buf.decode("utf8")

    values = {"poppler": poppler(), "layout": poppler("-layout"), "raw": poppler("-raw"), "mupdf": page.get_text()}
    return {k: "".join(v.split()) for k, v in values.items()}


def trace(page):
    ink = {"base": [], "label": []}
    for run in page.get_texttrace():
        rgb = tuple(round(v * 255) for v in run["color"])
        assert rgb in (TONE, (0, 0, 0)), rgb
        kind = "label" if rgb == TONE else "base"
        for c, gid, (x, y), _ in run["chars"]:
            assert gid > 0
            ink[kind].append((chr(c), run["size"], x, y))
    return ink


def compare_ink(a, b):
    result = {"expected": len(a), "placed": len(b)}
    if not b:
        return result
    expected, actual = ["".join(t[0] for t in items) for items in [a, b]]
    if expected != actual:
        result["text"] = actual
        return result
    differences = []
    for i, (p, q) in enumerate(zip(a, b, strict=True)):
        delta = [round(y - x, 6) for x, y in zip(p[1:], q[1:], strict=True)]
        if any(abs(v) > 0.0001 for v in delta):
            differences.append([i, p[0], *delta])
    result["displacements"] = differences
    return result


def page_pixels(before, after, dpi, changed):
    def image(p):
        pix = p.get_pixmap(dpi=dpi, alpha=False, colorspace=fitz.csRGB)
        return np.frombuffer(pix.samples, np.uint8).reshape((pix.height, pix.width, 3))
    a, b = image(before), image(after)
    assert a.shape == b.shape
    delta = np.abs(a.astype(np.int16) - b)
    mismatch = np.any(delta != 0, axis=2)
    if changed is not None:
        # Keep the original difference count. Require exact agreement
        # outside the actual changed outlines, allowing one edge pixel
        # for subpixel rasterization of either glyph.
        outside = mismatch.copy()
        for box in changed:
            x0, y0, x1, y1 = [v * dpi / 72 for v in box]
            outside[max(0, math.floor(y0) - 1):math.ceil(y1) + 1,
                    max(0, math.floor(x0) - 1):math.ceil(x1) + 1] = False
        assert not outside.any(), (dpi, int(outside.sum()))
    return [int(mismatch.sum()), int(delta.max())]


def host_order(doc):
    """Check physical order and resolve the MCIDs back to logical Ruby pairs."""
    page = doc[0].read_contents()
    lines = re.split(rb"/ActualText\s*<FEFF", page)[1:]
    words = [bytes.fromhex(line.split(b">")[0].decode("ascii")).decode("utf-16be") for line in lines]
    assert words == [t for s in BASE.split("。")[:-1] for t in (s + "。", "")]
    physical = []
    for line, readings, count in zip(lines[::2], lines[1::2], [3, 1, 1, 1], strict=True):
        pattern = rb"/(\w+)\s*<<\s*/MCID\s+(\d+)"
        body = re.findall(pattern, line)
        marks = re.findall(pattern, readings)
        assert not any(tag == b"RT" for tag, _ in body)
        assert [tag for tag, _ in marks] == [b"RT"] * count
        base = [int(i) for tag, i in body if tag == b"RB"]
        label = [int(i) for _, i in marks]
        assert len(base) == len(label) == count
        physical.extend(zip(base, label, strict=True))
    logical = []

    def walk(i, parent):
        role = doc.xref_get_key(i, "S")[1]
        children = doc.xref_get_key(i, "K")[1]
        refs = [int(j) for j in re.findall(r"(\d+) 0 R", children)]
        if role == "/Ruby":
            assert len(refs) == 2  # structure() checks roles and back references
            ids = [int(re.search(r"/MCID\s*(\d+)", doc.xref_object(j))[1]) for j in refs]
            assert doc.xref_get_key(refs[1], "ActualText") == ("string", LABELS[len(logical)])
            logical.append((tuple(ids), parent))
        else:
            for j in refs:
                if doc.xref_get_key(j, "Type")[1] == "/StructElem":
                    walk(j, role)

    top = doc.xref_get_key(doc.pdf_catalog(), "StructTreeRoot")[1]
    walk(int(top.split()[0]), None)
    assert logical == [(pair, "/Link" if i == 4 else "/P") for i, pair in enumerate(physical)], logical
    return physical


def compare_hosts(before, after):
    with fitz.open(before) as a, fitz.open(after) as b:
        assert len(a) == len(b) == 1
        assert structure(a) == structure(b) == len(LABELS)
        assert trace(a[0]) == trace(b[0])
        assert [(link["uri"], link["from"]) for link in a[0].get_links()] == [
            (link["uri"], link["from"]) for link in b[0].get_links()
        ]
        for option in ([], ["-raw"], ["-layout"], ["-bbox"]):
            def extract(path):
                return subprocess.check_output(["pdftotext", *option, str(path), "-"])
            assert extract(before) == extract(after), (before, option)
        pixels = {dpi: page_pixels(a[0], b[0], dpi, []) for dpi in [72, 144, 288]}
        old = plain(before, a[0])
        return {"sha256": sha(before), "previousText": {k: v for k, v in old.items() if v != BASE},
                "raster": pixels}


def pdf(a, b, direction, require, require_host, from_vmtx):
    with fitz.open(a) as old, fitz.open(b) as new:
        assert len(old) == len(new) == 1
        left, right = old[0], new[0]
        original, candidate = trace(left), trace(right)
        assert "".join(t[0] for t in original["base"]) == BASE
        assert "".join(t[0] for t in original["label"]) == "".join(LABELS)
        assert structure(old) == len(LABELS)
        result = {"host": sha(a), "rust": sha(b), "pairs": structure(new, require)}
        for key in original:
            result[key] = compare_ink(original[key], candidate[key])
        result["extraction"] = {}
        for label, path, page in [("host", a, left), ("rust", b, right)]:
            raw = plain(path, page)
            result["extraction"][label] = {k: v for k, v in raw.items() if v != BASE}
            links = page.get_links()
            assert len(links) == 1 and links[0]["uri"] == LINK
            result[label + "Link"] = [round(c, 4) for c in links[0]["from"]]
        if require_host:
            assert not result["extraction"]["host"], result["extraction"]["host"]
            result["hostOrder"] = host_order(old)
        changed = None
        if require:
            from reading_outlines import proof
            assert result["pairs"] == len(LABELS) and not result["extraction"]["rust"]
            result["verified"], changed = proof(left, right, direction == "v", from_vmtx)
            result["verified"]["changedGlyphs"] = len(changed) // 2
        result["raster"] = {dpi: page_pixels(left, right, dpi, changed) for dpi in [72, 144, 288]}
        return result


def readers(folder):
    def check(file):
        if file.endswith("epub"):
            with ZipFile(folder / file) as z:
                s = "\n".join(z.read(n).decode() for n in z.namelist() if n.endswith((".xhtml", ".svg")))
        else:
            s = (folder / file).read_text()
        return dict(tags=len(re.findall(r"<rt\b", s)), colours=s.lower().count(MARK), links=s.count(LINK))

    return {name: check(name) for name in
            ["ua1-book.html", "ua1-flow.html", "ua1-flow.epub", "ua1-fixed.epub", "page.svg"]
            if (folder / name).is_file()}


def main():
    parser = ArgumentParser()
    parser.add_argument("wasm", help="prefix of the two 1.x WASM output directories (-h and -v)")
    parser.add_argument("addon", help="prefix of the identical addon replay")
    parser.add_argument("native", help="prefix of the two Rust output directories")
    parser.add_argument("report", type=Path)
    parser.add_argument("--require", action="store_true", help="check writing modes, contours, links and both readers")
    parser.add_argument("--require-vmtx", action="store_true", help="replay the pre-#2574 TTB native result")
    parser.add_argument("--require-host", action="store_true", help="check the repaired 1.x line and Ruby order")
    parser.add_argument("--previous-host", help="prefix of the old 1.x files for a direct artwork comparison")
    opt = parser.parse_args()
    if opt.require_vmtx:
        opt.require = True
    if opt.previous_host:
        opt.require_host = True
    records = {}
    for d in "hv":
        a, b, n = [resolve(k, d) for k in (opt.wasm, opt.addon, opt.native)]
        shared = ["ua1-book.pdf", "ua2-book.pdf", "ua1-book.html", "ua1-fixed.epub", "ua1-flow.epub"]
        for name in shared:
            assert (a / name).read_bytes() == (b / name).read_bytes(), (d, name)
        if opt.previous_host:
            earlier = resolve(opt.previous_host, d)
            for name in shared[2:]:
                assert (a / name).read_bytes() == (earlier / name).read_bytes(), (d, name)
        row = dict(host=readers(a), rust=readers(n))
        if opt.require:
            assert set(row["rust"]) == {*shared[2:], "ua1-flow.html", "page.svg"}
            for k, item in row["rust"].items():
                if k != "page.svg":
                    assert item["tags"] == 6 and item["links"] == 1, (k, item)
                if k in ("page.svg", "ua1-book.html", "ua1-fixed.epub"):
                    assert item["colours"] >= 6, (k, item)
        for kind in ("ua1", "ua2"):
            f = kind + "-book.pdf"
            info = pdf(a / f, n / f, d, opt.require, opt.require_host, opt.require_vmtx)
            if opt.previous_host:
                info["previousHost"] = compare_hosts(earlier / f, a / f)
            print(d, kind, "pairs", info["pairs"], "glyphs", info["label"]["placed"],
                  "extraction differences", list(info["extraction"]["rust"]), "rasters", info["raster"])
            row[kind] = info
        records[d] = row
    with opt.report.open("x") as f:
        print(json.dumps(records, ensure_ascii=False, indent=2), file=f)


if __name__ == "__main__":
    main()
