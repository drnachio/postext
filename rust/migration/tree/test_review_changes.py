from copy import deepcopy
import unittest

import review_changes as review


def book(*rows):
    return {"pages": [{"columns": [{"blocks": [{"lines": list(rows)}]}]}]}


class ChapterChanges(unittest.TestCase):
    def test_only_the_padding_at_a_square_edge_may_go(self):
        def row(x, width, colour="red"):
            return {"highlights": [dict(x=x, width=width, radiusLeft=0, radiusRight=0, color=colour)]}

        def check(b):
            return review.revise("prose-without-stacks/es", book(row(-2, 20)), book(b), False)

        self.assertEqual(check(row(0, 18)), {"left": 1})
        for wrong in [row(1, 18), row(0, 19), row(0, 18, "blue")]:
            with self.assertRaises(ValueError):
                check(wrong)

    def test_distinct_verse_readings_and_original_text(self):
        def verse(key, text="蟹"):
            return book(*[{"segments": [{"ruby": {"id": i, "text": t}}]} for i, t in [(1, "泣"), (key, text)]])

        def check(current):
            return review.revise("haiku-and-tanka/en", verse(1), current, False)

        self.assertEqual(check(verse(2)), {"rubyIds": 1})
        for wrong in [verse(1), verse(2, "字")]:
            with self.assertRaises(ValueError):
                check(wrong)

    def test_thai_segments_keep_advances_and_spaces(self):
        def row(parts):
            return dict(bbox={"width": 10}, segments=[
                dict(kind="space" if text.isspace() else "text", text=text, width=width)
                for text, width in parts
            ])

        def check(parts):
            before = row([("ดิน", 3), ("แดน", 4), (" ", 1), ("ๆ", 2)])
            return review.revise("thai-declaration-word-breaks/es", book(before), book(row(parts)), False)

        self.assertEqual(check([("ดินแดน", 7), (" ", 1), ("ๆ", 2)]), {"thaiLines": 1})
        for wrong in [[("ดินแดน", 6), (" ", 1), ("ๆ", 3)], [("ดินแดน", 8), ("ๆ", 2)]]:
            with self.assertRaises(ValueError):
                check(wrong)

    def test_the_optical_hint_must_be_the_only_change(self):
        key = "boxes-split-float-pin/es/boxes-split-float-pin.postext#0"
        old = book({"text": "test"})
        new = dict(old, opticalFonts=["Roboto Flex"])
        self.assertEqual(review.revise(key, deepcopy(old), new, True), {"opticalFonts": 1})
        for wrong in [dict(new, opticalFonts=["Other"]), dict(new, pages=[])]:
            with self.assertRaises(ValueError):
                review.revise(key, deepcopy(old), wrong, True)

    def test_a_supplement_cannot_change_existing_text_or_pagination(self):
        old = dict(review={"chapter": {"differences": 1, "textSHA256": "a"}},
                   pages=1, original={}, withMatchedFonts={})
        for new in [dict(old, pages=2), dict(old, review={"chapter": {"differences": 1, "textSHA256": "b"}})]:
            with self.assertRaises(ValueError):
                review.supplement(new, old)
