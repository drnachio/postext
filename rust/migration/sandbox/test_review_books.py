"""Negative controls for the post-release-version review of the installed engine."""
import gzip
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from importlib.util import module_from_spec, spec_from_file_location


# The chapter suite also has a module named review.
spec = spec_from_file_location("sandbox_review", Path(__file__).with_name("review.py"))
review = module_from_spec(spec)
spec.loader.exec_module(review)
spec = spec_from_file_location("sandbox_review_frames", Path(__file__).with_name("review_frames.py"))
frames = module_from_spec(spec)
spec.loader.exec_module(frames)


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


def sheet(book="pepper-carrot.en", side="Front", amount=8):
    notice = dict(kind="frameCovered", frame="title", coveredBy="volume", text="Tide",
                  sourceStart=7, sourceEnd=11, overlapMm2=amount,
                  proposals=[dict(kind="move", frame="volume", dxMm=amount, dyMm=0)])
    log = [dict(kind="covered", frame="title", cause="volume", areaMm2=amount)]
    composed = dict(layoutKey=f"frames-{amount:016x}", log=log)
    return dict(key=f"{book}/book/cover-hardcover-endpaper{side}", record={"engine": "2.0.0/4"},
                tree=dict(contentWarnings=[notice], pages=[dict(composed=composed, title="Tide", x=8)]))


class Frames(unittest.TestCase):
    def test_limit_review_to_measured_fields_on_the_named_endpapers(self):
        compare = frames.compare_rows
        name = "pepper-carrot.en"
        self.assertIn(compare(name, sheet(), sheet(amount=3)), frames.SIDES)
        for key in ("other", name + "/book/cover-hardcover-case"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare(name, dict(sheet(), key=key), dict(sheet(), key=key))
        for field in ("version", "line", "source", "position", "warning", "proposal", "cause", "key"):
            row = sheet(amount=3)
            tree = row["tree"]
            page = tree["pages"][0]
            notice = tree["contentWarnings"][0]
            if field == "version":
                row["record"]["engine"] = "1.149.1/4"
            elif field == "line":
                page["title"] = "Tides"
            elif field == "source":
                notice["sourceStart"] += 1
            elif field == "position":
                page["x"] += 1
            elif field == "warning":
                tree["contentWarnings"].append({"kind": "missingGlyph"})
            elif field == "proposal":
                notice["proposals"][0]["frame"] = "title"
            elif field == "cause":
                page["composed"]["log"][0]["cause"] = "cover"
            else:
                page["composed"]["layoutKey"] = "invalid"
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare(name, sheet(), row)

    def test_the_three_added_overlaps_have_to_match_the_arabic_sheet_and_log(self):
        def changed():
            row = sheet(frames.ARABIC)
            tree = row["tree"]
            for (frame, other), area in frames.EXTRA.items():
                tree["contentWarnings"].append(dict(kind="frameCovered", frame=frame, coveredBy=other, overlapMm2=area))
                tree["pages"][0]["composed"]["log"].append(dict(kind="covered", frame=frame, cause=other, areaMm2=area))
            return row

        frames.compare_rows(frames.ARABIC, sheet(frames.ARABIC), changed())
        for field in ("duplicate", "missing", "amount"):
            row = changed()
            notices = row["tree"]["contentWarnings"]
            if field == "duplicate":
                notices.append(notices[-1].copy())
            elif field == "missing":
                row["tree"]["pages"][0]["composed"]["log"].pop()
            else:
                notices[-1]["overlapMm2"] += 1
            with self.subTest(field=field), self.assertRaises(ValueError):
                frames.compare_rows(frames.ARABIC, sheet(frames.ARABIC), row)

    def test_both_endpapers_and_stream_digests_are_required(self):
        name = "pepper-carrot.en"

        def stream(folder, sides, amount):
            data = b"".join(json.dumps(sheet(name, side, amount)).encode() + b"\n" for side in sides)
            dest = work / "out" / folder / (name + ".jsonl.gz")
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(gzip.compress(data))
            return {"editions": {name: {"nativeSHA256": hashlib.sha256(data).hexdigest()}}}

        with tempfile.TemporaryDirectory() as root, patch.object(frames, "BOOKS", {name}):
            work = Path(root)
            sides = ["Front", "Back"]
            old = stream("old", sides, 8)
            new = stream("new", sides, 3)
            self.assertEqual(list(frames.audit(work, "old", "new", old, new)), [name])
            with self.assertRaises(ValueError):
                frames.audit(work, "old", "new", old, old)
            for before, after in [(sides, sides[:1]), (sides, sides[::-1]), (sides[:1], sides[:1]),
                                  (sides * 2, sides * 2)]:
                with self.subTest(before=before, after=after), self.assertRaises(ValueError):
                    frames.audit(work, "old", "new", stream("old", before, 8), stream("new", after, 3))


if __name__ == "__main__":
    unittest.main()
