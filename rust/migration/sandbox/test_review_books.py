"""Negative controls for the post-release-version review of the installed engine."""
from collections import Counter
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
spec = spec_from_file_location("sandbox_review_examples", Path(__file__).with_name("review_examples.py"))
examples = module_from_spec(spec)
spec.loader.exec_module(examples)
spec = spec_from_file_location("sandbox_review_balance", Path(__file__).with_name("review_balance.py"))
balance = module_from_spec(spec)
spec.loader.exec_module(balance)
highlights = balance.sibling('review_highlights')
advances = balance.sibling('review_advances')
notes = balance.sibling('review_notes')
guides = balance.sibling('review_guides')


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


class LiteralChecks(unittest.TestCase):
    def test_only_the_complete_example_in_one_cell_of_the_guide(self):
        new = "$…$ / $$…$$ / ```abc"
        for lang, old in [("en", "$…$ / $$…$$ /  `abc "), ("zh-Hans", "$…$ / $$…$$ / ` `abc `")]:
            key = f"postext-guide.{lang}/5/paginate"
            before, after = [[old, "Other"]], [[new, "Other"]]
            self.assertTrue(review.guide_code(key, before, after))
            self.assertFalse(review.guide_code("other.en/5/paginate", before, after))
            self.assertFalse(review.guide_code(key, before, [["Other", new]]))
            self.assertFalse(review.guide_code(key, before, [[new, "Changed"]]))
            self.assertFalse(review.guide_code(key, before, [[new], ["Other"]]))
            self.assertFalse(review.guide_code(key, before, [[new[:-1], "Other"]]))

    def test_wording_alone_does_not_prove_correct_code_runs(self):
        source = {"content": "`$…$` / `$$…$$` / ` ```abc `"}
        chips = [dict(kind="chip", text=t, chip=dict(runs=[dict(text=t)])) for t in ("$…$", "$$…$$", "```abc")]
        cell = dict(row=11, col=0, lines=[dict(text="$…$ / $$…$$ / ```abc", segments=chips)])
        table = dict(resource=dict(id="document-format", table=dict(model=dict(rows=[[]] * 11 + [[source]]))),
                     table=dict(cells=[cell]))
        example = dict(key="postext-guide.en/5/paginate", tree=dict(pages=[dict(floats=[dict(resourceBlock=table)])]))
        examples.code_sample(example)
        with patch.dict(source, content="Other"), self.assertRaises(ValueError):
            examples.code_sample(example)
        with patch.dict(chips[-1]["chip"], runs=[dict(text="abc")]), self.assertRaises(ValueError):
            examples.code_sample(example)


class FloatChecks(unittest.TestCase):
    def test_require_the_named_figure_on_the_page_that_cites_it(self):
        ref = dict(contentIndex=7, lines=[dict(text="See fig.\u00a02.27.")])
        figure = dict(resourceBlock=dict(resource=dict(id=examples.DOGS), number="2.27"),
                      contentIndex=7, bbox=dict(x=100, y=0, width=50, height=60))
        other = dict(bbox=dict(x=100, y=72, width=50, height=30))
        page = dict(columns=[dict(blocks=[ref])], floats=[figure, other])
        row = dict(key="sample", tree=dict(pages=[page]))

        def check():
            return examples.citations(row, {examples.DOGS})

        self.assertEqual(check(), {examples.DOGS: ["2.27", 0]})
        for fragment, change in [(ref["lines"][0], dict(text="fig. 2.270")),
                                 (ref, dict(contentIndex=8)), (other["bbox"], dict(y=59)),
                                 (figure["resourceBlock"], dict(resource=dict(id="es-2-cnx-uphysics-02-03-dogs"))),
                                 (page, dict(floats=[figure, figure]))]:
            with patch.dict(fragment, change), self.assertRaises(ValueError):
                check()

    def test_check_both_offsets_and_actual_depth_of_a_kept_box(self):
        box = dict(type="callout", sourceStart=25, sourceEnd=130, bbox=dict(y=24, height=102))
        page = dict(floats=[box], contentArea=dict(y=20, height=100))
        warning = dict(kind="calloutOverflow", sourceStart=25, sourceEnd=130, pageIndex=0, overflowPx=6)
        row = dict(key="sample", tree=dict(pages=[page], warnings=[warning]))
        self.assertEqual(examples.overflows(row, 1), [[0, 25, 6]])
        for key in ("sourceStart", "sourceEnd", "overflowPx"):
            with patch.dict(warning, {key: warning[key] + 1}), self.assertRaises(ValueError):
                examples.overflows(row, 1)
        with patch.dict(row["tree"], dict(warnings=[])), self.assertRaises(ValueError):
            examples.overflows(row, 1)


class BalanceReview(unittest.TestCase):
    def test_a_page_cut_cannot_hide_a_lost_word_or_a_new_line_break(self):
        def text(*pages):
            return {"pages": [{"columns": [{"lines": [{"text": s} for s in lines]}]} for lines in pages]}
        key = "postext-guide.fr/9/paginate"
        old = text(["First."], ["Second.", "Third."])
        new = text(["First.", "Second."], ["Third."])
        balance.text(key, old, new)
        for changed in (text(["First.Second."], ["Third."]), text(["First."], ["Third."]),
                        text(["Second.", "First."], ["Third."])):
            with self.assertRaises(ValueError):
                balance.text(key, old, changed)
        with self.assertRaises(ValueError):
            balance.text("postext-guide.ar/6/paginate", old, new)

    def test_the_rule_must_clear_the_column_and_the_preceding_text(self):
        def page(y, end=98):
            blocks = [dict(bbox=dict(y=10, height=20)),
                      dict(footnoteNote=True, bbox=dict(y=y + 8, height=end - y - 8))]
            return dict(columns=[dict(index=0, bbox=dict(y=10, height=90), blocks=blocks)],
                        footnoteAreas=[dict(columnIndex=0, bbox=dict(y=y, height=end - y),
                                            rule=dict(y=y + .5, lineWidthPx=1), noteIds=["n"])])
        old = page(8)
        balance.notes("sample", old, page(31), balance.Counter())
        for wrong in (page(9), page(28), page(31, 101)):
            with self.assertRaises(ValueError):
                balance.notes("sample", old, wrong, balance.Counter())


class GuideReview(unittest.TestCase):
    def test_only_the_vertical_offset_of_a_neighbour_can_change(self):
        def block(y, text="記事", baseline=7, x=4):
            return dict(bbox=dict(x=x, y=y), bulletY=y + 1,
                        lines=[dict(text=text, baseline=y + 3)],
                        designOverlay=dict(blocks=[dict(lines=[dict(baselineY=y + baseline)])]))

        guides.moved(block(80), block(112), 32, "guide")
        for bad in (block(111), block(112, text="記"), block(112, baseline=6), block(112, x=3)):
            with self.assertRaises(ValueError):
                guides.moved(block(80), bad, 32, "guide")

    def test_a_removed_warning_must_be_accounted_for_by_a_specific_paragraph(self):
        key = f"{guides.JA}/19/html-paged"

        def record(tracking, warnings, text="IDML（あい・でぃー・えむ・える）。"):
            block = dict(letterSpacing=tracking, lines=[dict(text=text)] * 5)
            page = dict(columns=[dict(blocks=[block])])
            return dict(key=key, tree=dict(pages=[page], contentWarnings=warnings))

        before = record(0.0925, [dict(kind="cjkLooseLine")])
        after = record(0.185, [])
        guides.inspect(before, after, Counter())
        for bad in (record(0.3, []), record(0.185, [], "IDML"), record(0.185, [dict(kind="cjkLooseLine")])):
            with self.assertRaises(ValueError):
                guides.inspect(before, bad, Counter())
        with self.assertRaises(ValueError):
            guides.inspect(record(0.0925, [dict(kind="missingFont")]), after, Counter())


class NoteReview(unittest.TestCase):
    def test_only_the_six_complete_note_envelopes_may_expand_upwards(self):
        area = (0, "footnoteAreas", None, None, None)
        key = "openstax-fisica.en/2/html-scroll"
        before = dict(x=0, y=198967.55763, width=693.21496, height=107.36)
        after = dict(x=0, y=195500.51763, width=693.21496, height=3574.4)
        self.assertTrue(review.note_envelope(key, area, before, after))
        self.assertTrue(review.note_envelope("openstax-fisica.en/book/html-scroll",
                                             (3, *area[1:]), before, after))
        self.assertFalse(review.note_envelope(key, (0, "floats", None, None, None), before, after))
        self.assertFalse(review.note_envelope(key, (1, *area[1:]), before, after))
        for field in after:
            with self.subTest(field=field):
                changed = dict(after)
                changed[field] += 0.1
                self.assertFalse(review.note_envelope(key, area, before, changed))
        left = dict(index=0, footnoteAreas=[dict(bbox=before, noteIds=["a", "b"])])
        right = dict(index=0, footnoteAreas=[dict(bbox=after, noteIds=["a"])])
        with self.assertRaises(ValueError):
            notes.envelopes(key, left, right, {})

    def test_a_qr_code_must_fit_the_same_fragment_as_its_first_line(self):
        symbol = dict(text="link", dx=15, dy=0, side=25, rows=["101"])
        rect = dict(x=4, y=6, width=40, height=25)
        line = dict(text="example.org", qr=symbol, bbox=rect, baseline=14)
        note = dict(footnoteNote="1", lines=[line], bbox=rect)
        tree = dict(pages=[dict(columns=[dict(blocks=[note])])])

        def capture():
            return list(notes.lines("sample", tree, Counter(), False))

        control = capture()
        for field in ("dx", "dy", "side"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                line["qr"] = {**symbol, field: symbol[field] + 1}
                capture()
        line["qr"] = dict(symbol, rows=["111"])
        self.assertNotEqual(control, capture())
        line["qr"] = dict(symbol, text="another")
        self.assertNotEqual(control, capture())


class HighlightReview(unittest.TestCase):
    def test_only_the_expected_ink_edge_may_change(self):
        def sample(key, mark, body="word"):
            line = dict(text=body, highlights=[mark])
            block = dict(lines=[line])
            return dict(key=key, tree=dict(pages=[dict(columns=[dict(blocks=[block])])]))

        def check(key, radius, pad, left):
            before = dict(color="#f3e4b2", x=-pad if left else 3, width=40, radiusLeft=radius, radiusRight=radius)
            after = dict(before, width=40 - pad)
            if left:
                after.update(radiusLeft=0, x=0)
            else:
                after.update(radiusRight=0)
            tally = balance.Counter()
            highlights.inspect(sample(key, before.copy()), sample(key, after.copy()), tally)
            self.assertEqual(tally, {"left" if left else "right": 1})
            for wrong in (dict(after, x=7), dict(after, color="red"), dict(after, width=40),
                          dict(after, radiusLeft=0, radiusRight=0)):
                with self.assertRaises(ValueError):
                    highlights.inspect(sample(key, before.copy()), sample(key, wrong), balance.Counter())
            with self.assertRaises(ValueError):
                highlights.inspect(sample(key, before.copy()), sample(key, after.copy(), "words"), balance.Counter())

        check("postext-guide.de/8/paginate", 5.9375, 4.75, True)
        check("postext-guide.el/book/html-paged", 2.85, 2.28, False)

    def test_only_the_reviewed_builds_and_scales_are_in_scope(self):
        before = dict(color="#f3e4b2", x=-4.75, width=40, radiusLeft=5.9375, radiusRight=5.9375)
        after = dict(before, x=0, width=35.25, radiusLeft=0)
        for key in ("postext-guide.ca/18/paginate", "postext-guide.el/book/html-paged"):
            def page(mark):
                block = dict(lines=[dict(highlights=[mark])])
                return dict(key=key, tree=dict(pages=[dict(columns=[dict(blocks=[block])])]))
            with self.assertRaises(ValueError):
                highlights.inspect(page(before), page(after), balance.Counter())


class IndexReview(unittest.TestCase):
    def test_only_the_total_of_the_original_segments_may_replace_the_width(self):
        def sample(width, number="29", first=50):
            parts = ["Knuth", "–", "Plass法", ",", " ", number]
            segments = [dict(text=t, width=w) for t, w in zip(parts, [first, 20, 60, 6, 4, 20])]
            line = dict(text="".join(parts), segments=segments, bbox=dict(width=width))
            col = dict(blocks=[{}] * 8 + [dict(lines=[line])])
            return dict(key="postext-guide.ja/18/html-paged", tree=dict(pages=[dict(columns=[{}, col])]))

        original = 152.73839999999998
        tally = balance.Counter()
        advances.inspect(sample(original), sample(160), tally)
        self.assertEqual(tally, {"widths": 1, "segments": 6})
        for altered in (sample(161), sample(160, "28"), sample(161, first=51)):
            with self.assertRaises(ValueError):
                advances.inspect(sample(original), altered, balance.Counter())


if __name__ == "__main__":
    unittest.main()
