"""Faults that the second pass over the original chapter controls must catch."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import review


def block(*words, **extra):
    return {"kind": "text", "lines": [{"text": x} for x in words], **extra}


def tree(*pages):
    return {"pages": list(pages)}


class Review(unittest.TestCase):
    def test_literal_page_coverage(self):
        before = tree(block("a ", "b"), block("c"))
        for after in [tree(block("a b", "c")), tree(block("a", "b"), block("c")),
                      tree(block("a", " "), block("bc")), tree(block("a b"), block("c"))]:
            with self.subTest(after=after), self.assertRaises(ValueError):
                review.check_text("sample", before, after)
        result = review.check_text("sample", before, tree(block("a", " b"), block("c")))
        self.assertEqual(result["changedLines"], [[1, 1], [1, 2]])
        self.assertEqual(result["pageChanges"][0]["kind"], "lineBreak")

    def test_empty_header_is_reported_but_the_same_change_in_the_body_fails(self):
        for slot in ["header", "columns"]:
            before = tree({slot: {"blocks": [block("1"), block("")]}})
            after = tree({slot: {"blocks": [block("1")]}})
            if slot == "header":
                result = review.check_text("sample", before, after)
                self.assertEqual((result["lines"], result["nativeLines"]), (2, 1))
                self.assertEqual(result["pageChanges"][0]["kind"], "emptyRunningHead")
            else:
                with self.assertRaises(ValueError):
                    review.check_text("sample", before, after)
        with self.assertRaises(ValueError):
            review.check_text("sample", tree({"header": {"blocks": [block(" ")]}}), tree({}))

    def test_design_variation_requires_the_label_and_a_separate_artifact(self):
        key = "activity-book-growing-boxes/en/activity-book-growing-boxes.postext#0"
        label = block("Step by step", attr="label", bbox={"y": 2, "height": 1})
        marker = block("Continued", artifact=True, bbox={"y": 9, "height": 1})

        def page(*items):
            return tree({}, {}, {}, {"floats": [{}] * 10 + [{"designOverlay": {"blocks": list(items)}}]})

        before = page(marker, label)
        result = review.check_text(key, before, page(label, marker))
        self.assertEqual(result["pageChanges"][0]["kind"], "continuationPaintOrder")
        for bad in [{**marker, "artifact": False}, {**marker, "bbox": {"y": 2}},
                    block("Continue", artifact=True, bbox=marker["bbox"])]:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                review.check_text(key, before, page(label, bad))

    def test_moving_a_title_space_cannot_lose_source_text(self):
        key = "living-newspaper-video-loops/en/living-newspaper-video-loops.postext#0"
        head, end = "Harbour line: what you need to", "know"

        def title(space, source):
            item = block(head + space, end, attr="title", sourceText=source)
            parent = {"designOverlay": {"blocks": [{}, {}, item]}}
            return tree({}, {"columns": [{}, {}, {}, {"blocks": [{}] * 4 + [parent]}]})

        source = head + " " + end
        result = review.check_text(key, title(" ", source), title("", source))
        self.assertEqual(result["pageChanges"][0]["kind"], "titleSpaceAtWrap")
        with self.assertRaises(ValueError):
            review.check_text(key, title(" ", source), title("", head + end))

    def test_recheck_the_face_bytes_and_coordinates(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            font = folder / "test.ttf"
            font.write_bytes(b"fixture")
            face = dict(file=str(font), family="Test", weight=400)
            spec = dict(faces=[dict(face, sha256=review.digest(b"fixture"))])
            with patch.object(review, "SPEC", spec):
                manifest = folder / "faces.json"
                manifest.write_text(json.dumps([face]), encoding="utf-8")
                review.check_fonts(folder)
                font.write_bytes(b"substitute")
                with self.assertRaisesRegex(ValueError, "font bytes"):
                    review.check_fonts(folder)
                manifest.write_text(json.dumps([dict(face, weight=600)]), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "face settings"):
                    review.check_fonts(folder)


if __name__ == "__main__":
    unittest.main()
