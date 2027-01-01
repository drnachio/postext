from io import StringIO
import json
import unittest

import review_frames as review


def page(body, *, title="An opening", pictures=("one", "one"), frames=()):
    def line(value):
        return {"lines": [{"text": value}]}

    label = dict(line(title), attr="title")
    blocks = [dict(line(value), designOverlay={"blocks": [label]}) for value in body]
    floats = [{"resourceBlock": {"resource": {"id": resource}}} for resource in pictures]
    return {"columns": [{"blocks": blocks}], "floats": floats, "composed": {"frames": frames}}


def row(key, *pages):
    return json.dumps({"key": key, "tree": {"pages": pages}}).encode()


class FrameReview(unittest.TestCase):
    def test_retains_each_ordinal_and_the_absence_of_a_control(self):
        a = row("case", page(["a", "b"]))
        b = row("case", page(["b", "a"]))
        out = StringIO()
        stats = review.compare([b"{}"] * 2, [a, a], [a, b], out)
        change = json.loads(out.getvalue())
        self.assertEqual((change["index"], change["key"]), (1, "case"))
        self.assertEqual(change["inspect"], ["order"])
        self.assertEqual(stats["transitions"], {"no-control -> no-control": 1})
        self.assertEqual(stats["counts"], dict(cases=2, changed=1, charactersBefore=2, resourcesBefore=2))

    def test_checks_both_ends_of_continuations_and_occurrences(self):
        original = page(["a"], frames=[dict(id="f", continuesTo="g"), dict(id="g", continuedFrom="f")])
        result = page(["b"], title="End", pictures=["one"],
                      frames=[dict(id="f", continuesTo="f", overflowPx=1), dict(id="g", continuedFrom="h")])
        a = review.parts({"pages": [original]})
        b = review.parts({"pages": [result, page([], pictures=[])]})
        self.assertEqual((a["broken"], b["broken"]), (0, 2))
        self.assertEqual(review.inspect(a, b), ["more pages", "more overflow", "body", "resources", "titles", "links"])

    def test_ignores_only_reflow_marks_in_the_text_inventory(self):
        self.assertEqual(review.text(["cafe\u0301\u00ad", " ‐ \u200broyal"]), "caféroyal")
        self.assertNotEqual(review.text(["4"]), review.text(["5"]))

    def test_rejects_empty_truncated_or_misaligned_runs_even_when_output_repeats(self):
        a, b = [row("a", page(["A"]))], [row("b", page(["B"]))]
        for args in [([], [], []), (a, a, []), (a, b, b), (a, a, b)]:
            with self.assertRaises(ValueError):
                review.compare(*args, StringIO())
