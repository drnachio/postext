"""Tests of rotated PDF pages (/Rotate 90, 180, 270) in `pdf_regions.py extract` (#2302).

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


@unittest.skipUnless(HAVE_DEPS, "needs PyMuPDF, numpy and Pillow")
class RotatedPagesTest(unittest.TestCase):
    def _extract(self, doc: fitz.Document) -> tuple[dict, str, list[dict]]:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            pdf = root / "rot.pdf"
            doc.save(str(pdf))
            out = root / "out"
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                pr.main(["extract", str(pdf), "--out", str(out), "--lang", "en", "--name-frames", "never"])
            report = json.loads((out / "report.json").read_text(encoding="utf-8"))
            md = (out / "chapters" / "en" / "01-pages.md").read_text(encoding="utf-8")
            regions = json.loads((out / "regions.json").read_text(encoding="utf-8"))
            return report, md, regions

    def test_visible_text_survives_all_rotations(self):
        for rotation in (0, 90, 180, 270):
            with self.subTest(rotation=rotation):
                doc = fitz.open()
                page = doc.new_page(width=400, height=600)
                page.insert_text((60, 120), "Test paragraph.", fontsize=14, fontname="helv")
                page.set_rotation(rotation)
                report, md, regions = self._extract(doc)
                self.assertEqual(report["frames"], 1, f"rotation={rotation}: {report}")
                self.assertEqual(report["hiddenTexts"], {}, f"rotation={rotation}: {report}")
                self.assertEqual(md.count("Test paragraph."), 1, md)
                # Visual dimensions match the rotated orientation
                w, h = regions[0]["trim"]
                if rotation in (90, 270):
                    self.assertGreater(w, h)
                else:
                    self.assertGreater(h, w)

    def test_occluded_text_still_dropped_on_rotated_page(self):
        for rotation in (90, 180, 270):
            with self.subTest(rotation=rotation):
                doc = fitz.open()
                page = doc.new_page(width=400, height=600)
                page.insert_text((60, 120), "Hidden text", fontsize=14, fontname="helv")
                page.draw_rect(fitz.Rect(40, 95, 240, 140), color=None, fill=(1, 1, 1))
                page.insert_text((60, 240), "Visible text", fontsize=14, fontname="helv")
                page.set_rotation(rotation)
                report, md, _ = self._extract(doc)
                self.assertEqual(md.count("Visible text"), 1, md)
                self.assertNotIn("Hidden text", md)
                hidden = [t for ts in report["hiddenTexts"].values() for t in ts]
                self.assertIn("Hidden text", hidden)

    def test_asymmetric_trimbox_preserved_under_rotation(self):
        doc = fitz.open()
        page = doc.new_page(width=420, height=620)
        page.set_trimbox(fitz.Rect(10, 20, 390, 580))  # 380 x 560 pt unrotated -> 560 x 380 pt rotated
        page.insert_text((60, 120), "Inside trim", fontsize=14, fontname="helv")
        page.set_rotation(90)
        report, md, regions = self._extract(doc)
        self.assertEqual(md.count("Inside trim"), 1, md)
        w, h = regions[0]["trim"]
        self.assertAlmostEqual(w, 560 * 25.4 / 72, delta=0.5)
        self.assertAlmostEqual(h, 380 * 25.4 / 72, delta=0.5)


if __name__ == "__main__":
    unittest.main()
