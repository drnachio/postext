"""Tests of a hidden second set of labels on a figure (#1135): a map whose
degrees are set twice, the visible set over the map and a smaller copy
under its paint, a little off the visible one.

    python3 -m unittest discover -s plugins/postext/skills/postext-port/scripts/tests
"""
from __future__ import annotations

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(SCRIPTS))

try:
    import fitz
    import numpy  # noqa: F401
    import PIL  # noqa: F401
    HAVE_DEPS = True
except Exception:  # pragma: no cover
    HAVE_DEPS = False

if HAVE_DEPS:
    import pdf_regions as pr

MM = 72 / 25.4
DEGREES = ["0°", "15°", "30°", "45°", "60°", "75°", "90°"]


def draw_page(doc) -> None:
    page = doc.new_page(width=210 * MM, height=297 * MM)
    page.insert_text((20 * MM, 20 * MM), "The map shows the lines of longitude every fifteen degrees.",
                     fontsize=11, fontname="helv")
    # the hidden copy: smaller, 1.2 mm right of and 1 mm under the visible one, painted before the map
    for k, d in enumerate(DEGREES):
        page.insert_text(((31.2 + k * 22) * MM, 51 * MM), d, fontsize=4.5, fontname="helv", color=(0.1, 0.1, 0.1))
    page.draw_rect(fitz.Rect(25 * MM, 40 * MM, 185 * MM, 140 * MM), color=None, fill=(0.6, 0.8, 0.92))
    for i in range(12):
        x, y = 30 + (i % 4) * 38, 60 + (i // 4) * 25
        pts = [fitz.Point((x + a) * MM, (y + b) * MM) for a, b in ((0, 0), (30, 3), (34, 20), (5, 22), (-3, 10))]
        page.draw_polyline(pts + [pts[0]], color=None, fill=(0.35, 0.6, 0.3), closePath=True)
    for k, d in enumerate(DEGREES):
        page.insert_text(((30 + k * 22) * MM, 50 * MM), d, fontsize=5, fontname="helv", color=(0.1, 0.1, 0.1))
    page.insert_text((20 * MM, 285 * MM), "8", fontsize=9, fontname="helv")


@unittest.skipUnless(HAVE_DEPS, "needs PyMuPDF, numpy and Pillow")
class HiddenLabelsTest(unittest.TestCase):
    def test_only_the_visible_set_is_kept(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            doc = fitz.open()
            draw_page(doc)
            pdf = root / "map.pdf"
            doc.save(str(pdf))
            out = root / "out"
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                pr.main(["extract", str(pdf), "--out", str(out), "--lang", "en", "--name-frames", "never"])
            figs = json.loads((out / "figures.json").read_text(encoding="utf-8"))
            report = json.loads((out / "report.json").read_text(encoding="utf-8"))
        words = [g["plain"] for f in figs["figures"] for g in f["labels"]]
        self.assertEqual(sorted(words, key=lambda w: int(w[:-1])), DEGREES, figs)
        hidden = [t for ts in report["hiddenTexts"].values() for t in ts]
        self.assertEqual(sorted(hidden, key=lambda w: int(w[:-1])), DEGREES)

    def _extract_md_and_report(self, doc: fitz.Document) -> tuple[str, dict]:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            pdf = root / "same.pdf"
            doc.save(str(pdf))
            out = root / "out"
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                pr.main(["extract", str(pdf), "--out", str(out), "--lang", "en", "--name-frames", "never"])
            md = (out / "chapters" / "en" / "01-pages.md").read_text(encoding="utf-8")
            report = json.loads((out / "report.json").read_text(encoding="utf-8"))
            return md, report

    def test_covered_title_same_bbox_different_text(self):
        # Exact repro from #2299: UNIT 1 covered by opaque white rect, replaced by UNIT 2 at same bbox
        doc = fitz.open()
        page = doc.new_page(width=320, height=200)
        page.insert_text((32, 80), "UNIT 1", fontsize=24, fontname="helv")
        page.draw_rect(fitz.Rect(24, 45, 296, 92), color=None, fill=(1, 1, 1))
        page.insert_text((32, 80), "UNIT 2", fontsize=24, fontname="helv")
        md, report = self._extract_md_and_report(doc)
        self.assertEqual(md.count("UNIT 2"), 1, md)
        self.assertNotIn("UNIT 1", md)
        hidden = [t for ts in report["hiddenTexts"].values() for t in ts]
        self.assertIn("UNIT 1", hidden)

    def test_covered_title_same_bbox_identical_text(self):
        doc = fitz.open()
        page = doc.new_page(width=320, height=200)
        page.insert_text((32, 80), "CHAPTER ONE", fontsize=20, fontname="helv")
        page.draw_rect(fitz.Rect(24, 45, 296, 92), color=None, fill=(1, 1, 1))
        page.insert_text((32, 80), "CHAPTER ONE", fontsize=20, fontname="helv")
        md, report = self._extract_md_and_report(doc)
        self.assertEqual(md.count("CHAPTER ONE"), 1, md)
        hidden = [t for ts in report["hiddenTexts"].values() for t in ts]
        self.assertIn("CHAPTER ONE", hidden)

    def test_white_title_over_dark_box_covering_black_title(self):
        doc = fitz.open()
        page = doc.new_page(width=320, height=200)
        page.insert_text((32, 80), "OLD TITLE", fontsize=22, fontname="helv", color=(0, 0, 0))
        page.draw_rect(fitz.Rect(24, 45, 296, 95), color=None, fill=(0.1, 0.2, 0.4))
        page.insert_text((32, 80), "NEW TITLE", fontsize=22, fontname="helv", color=(1, 1, 1))
        md, report = self._extract_md_and_report(doc)
        self.assertEqual(md.count("NEW TITLE"), 1, md)
        self.assertNotIn("OLD TITLE", md)
        hidden = [t for ts in report["hiddenTexts"].values() for t in ts]
        self.assertIn("OLD TITLE", hidden)

    def test_partially_visible_lower_span_survives(self):
        # Lower span extends well outside the small covering patch: must not be falsely dropped
        doc = fitz.open()
        page = doc.new_page(width=360, height=200)
        page.insert_text((20, 80), "VISIBLE LONG HEADING", fontsize=18, fontname="helv")
        # Tiny opaque patch covering only the first two letters
        page.draw_rect(fitz.Rect(18, 55, 42, 90), color=None, fill=(1, 1, 1))
        page.insert_text((20, 80), "XX", fontsize=18, fontname="helv")
        md, _ = self._extract_md_and_report(doc)
        self.assertIn("VISIBLE LONG HEADING", md)


class Lab:
    def __init__(self, x: float, base: float, size: float, text: str = "10°"):
        self.x0, self.x1, self.base, self.size, self.rotate, self.plain = x, x + 3, base, size, 0.0, text


class SeriesTest(unittest.TestCase):
    def test_two_sizes_in_two_even_rows_over_each_other(self):
        a = [Lab(30 + k * 22, 50, 5.0) for k in range(7)]
        b = [Lab(31 + k * 22, 51, 4.5) for k in range(7)]
        self.assertEqual(pr.label_series(a + b), (4.5, 5.0))
        self.assertIsNone(pr.label_series(a))
        far = [Lab(31 + k * 22, 90, 4.5) for k in range(7)]
        self.assertIsNone(pr.label_series(a + far))
        uneven = [Lab(x, 51, 4.5) for x in (31, 35, 60, 62, 100)]
        self.assertIsNone(pr.label_series(a + uneven))


if __name__ == "__main__":
    unittest.main()
