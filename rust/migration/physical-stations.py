"""Audit every station in two full PDF timing series after changing physical units.

Verify the hashes recorded by pdf-streams.py first. Use MuPDF separately
from the engine, after timing, for text, glyphs and geometry.
"""
import argparse
import hashlib
import json
from pathlib import Path

import pymupdf as fitz


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def verified(folder):
    rows = {}
    for line in (folder / "times.ndjson").read_text().splitlines():
        row = json.loads(line)
        n = row["pages"]
        path = folder / f"stations-{n}.pdf"
        check(n not in rows and row["reuse"] and row["n"] == 101, path, "series")
        check(row["bytes"] == path.stat().st_size, path, "length")
        check(hashlib.sha256(path.read_bytes()).hexdigest() == row["sha256"], path, "digest")
        rows[n] = path
    check(sorted(rows) == [100, 500, 1000, 5000], folder, "missing size")
    return rows


def verify_pair(n, left, right):
    glyphs = links = 0
    size = origin = 0
    with fitz.open(left) as before, fitz.open(right) as after:
        check(len(before) == len(after) == n, n)
        check(before.get_toc() == after.get_toc(), n, "bookmarks")
        check(before.get_page_labels() == after.get_page_labels(), n, "labels")
        for page, (a, b) in enumerate(zip(before, after, strict=True), 1):
            for key in ("rect", "mediabox", "cropbox", "trimbox", "bleedbox", "artbox"):
                check(getattr(a, key) == getattr(b, key), page, key)
            text = b.get_text()
            check(text == a.get_text() and f"station {page}." in text, page, "reading")
            for old, new in zip(a.get_links(), b.get_links(), strict=True):
                for key in ("kind", "from", "uri", "to", "page"):
                    check(old.get(key) == new.get(key), page, key)
                links += 1
            for old, new in zip(a.get_texttrace(), b.get_texttrace(), strict=True):
                check(old["font"] == new["font"], page, "font")
                size = max(size, abs(old["size"] - new["size"]))
                for i, j in zip(old["chars"], new["chars"], strict=True):
                    check(i[:2] == j[:2], page, "glyph")
                    origin = max(origin, abs(i[2][0] - j[2][0]), abs(i[2][1] - j[2][1]))
                    glyphs += 1
    check(glyphs > 0 and max(size, origin) < .001, n, size, origin)
    return dict(pages=n, glyphs=glyphs, links=links, maxSizePt=size, maxOriginPt=origin)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    a, b = verified(args.before), verified(args.after)
    for count in sorted(a):
        print(json.dumps(verify_pair(count, a[count], b[count])), flush=True)


if __name__ == "__main__":
    main()
