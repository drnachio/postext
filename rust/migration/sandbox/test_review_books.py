"""Negative controls for the post-release-version review of the installed engine."""
import gzip
import json
from pathlib import Path
import tempfile
import unittest

from importlib.util import module_from_spec, spec_from_file_location


# The chapter suite also has a module named review.
spec = spec_from_file_location("sandbox_review", Path(__file__).with_name("review.py"))
review = module_from_spec(spec)
spec.loader.exec_module(review)


def recorded(version, **changes):
    record = dict(engine=version, chapter=1)
    data = dict(key="sample/1/page", record=record, tree=dict(pages=[]), **changes)
    return json.dumps(data, separators=(",", ":")).encode() + b"\n"


def place(width):
    bounds = dict(x=90 - width / 2, y=12, width=width, height=50)
    turn = dict(direction="ccw", originX=60, originY=62, width=50, height=60)
    return [(1, "portrait", bounds, turn, dict(x=0, y=0, width=50, height=57))]


class Replay(unittest.TestCase):
    def test_change_only_the_top_level_engine_label_in_the_record(self):
        old, new = review.LABEL[2:]
        now = recorded(new, title=new)
        self.assertEqual(review.before_bump(now), recorded(old, title=new))
        self.assertFalse(review.check_label(b'{"key":"sample","record":null,"tree":{}}', new))
        with self.assertRaises(ValueError):
            review.before_bump(recorded("2.0.1/4"))

    def test_preserve_other_fields_and_listed_differences(self):
        row = dict(key="a", verdict="different", bad=["record"], used=[], fields=[review.LABEL])
        self.assertEqual(review.classify(row), ("equal", True))
        row.update(used=["differences/0"], bad=["record", "members"])
        self.assertEqual(review.classify(row), ("listed", True))
        row["fields"].append(["record.citationFootnotes extra", 1, None, "1"])
        self.assertEqual(review.classify(row), ("different", True))
        row["fields"] = [["record.engine differs", 1, "1.149.1/4", "2.0.0/5"]]
        with self.assertRaises(ValueError):
            review.classify(row)

    def test_changed_text_and_configurations_still_fail(self):
        old, new = review.LABEL[2:]
        config = b'{"config":{"size":12}}\n'
        with tempfile.TemporaryDirectory() as root:
            a, b = Path(root) / "old.gz", Path(root) / "new.gz"
            a.write_bytes(gzip.compress(config + recorded(old)))
            current = config + recorded(new)

            def verify(content):
                b.write_bytes(gzip.compress(content))
                return review.inspect(b, [("sample/1/page", True)], new, {}, {}, a)

            self.assertEqual(len(verify(current)), 64)
            for changed in (config + recorded(new, text="Extra"), current.replace(b"12", b"13"),
                            config, current + recorded(new), current.replace(b"/1/page", b"/2/page")):
                with self.subTest(changed=changed), self.assertRaises(ValueError):
                    verify(changed)

    def test_key_and_version_have_to_match_the_report_without_an_older_installation(self):
        new = review.LABEL[3]
        with tempfile.TemporaryDirectory() as root:
            f = Path(root) / "book.gz"
            f.write_bytes(gzip.compress(recorded(new)))
            for expect in ([], [("sample/1/page", False)], [("other", True)], [("sample/1/page", True)] * 2):
                with self.subTest(expect=expect), self.assertRaises(ValueError):
                    review.inspect(f, expect, new, {}, {})

    def test_diagnose_without_making_any_text_difference_equal(self):
        a = [["ab", "cd"], []]
        for kind, other in dict(literal=a, cuts=[["abcd"], []], pages=[[], ["abcd"]],
                                spaces=[["ab cd"]], hyphen=[["ab‐cd"]], order=[["cdab"]],
                                text=[["abc"]]).items():
            self.assertEqual(review.compare(a, other), kind)

    def test_array_order_is_distinct_from_missing_or_moved_objects(self):
        before = [("a", dict(x=1)), ("b", dict(x=2))]
        self.assertEqual(review.verify_order("a", before, before[::-1]), 2)
        for changed in (before, before[1:], [before[1], ("a", dict(x=2))], [before[1]] * 2):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                review.verify_order("a", before, changed)

    def test_rotated_figure_requires_same_ink_and_center(self):
        self.assertEqual(review.check_placements(place(80), place(60)), 1)
        for index, key in [(2, "x"), (2, "y"), (3, "originX"), (4, "height")]:
            changed = place(60)
            changed[0][index][key] += 1
            with self.subTest(key=key), self.assertRaises(ValueError):
                review.check_placements(place(80), changed)
        with self.assertRaises(ValueError):
            review.check_placements([], [])


if __name__ == "__main__":
    unittest.main()
