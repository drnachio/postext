from copy import deepcopy
import unittest

import review_runs as review


def book(**block):
    return {"pages": [{"columns": [{"blocks": [block]}]}]}


class ReviewedRuns(unittest.TestCase):
    def test_formula_color_cannot_hide_a_new_path_or_change_position(self):
        def formula():
            return {"mathRender": {"svg": '<svg width="20"><path d="M1 2"/></svg>', "height": 15}}

        key = next(k for k in review.EXPECTED if k.startswith(review.MATHS))
        old = book(lines=[{"segments": [formula() for _ in range(57)]}],
                   resourceBlock={"captionLines": [{"segments": [formula() for _ in range(4)]}]})
        old["pages"][0]["columns"][0]["blocks"].extend(formula() for _ in range(7))
        new = deepcopy(old)
        for block in review.earlier.blocks(new):
            for _, item in review.drawings(block):
                item["svg"] = item["svg"].replace("<svg ", '<svg color="#1d2130" ')
        self.assertEqual(review.inspect(key, deepcopy(old), new, False), review.EXPECTED[key])
        item = next(review.drawings(next(review.earlier.blocks(new))))[1]
        item["height"] += 1
        with self.assertRaises(ValueError):
            review.inspect(key, deepcopy(old), new, False)
        item["height"] -= 1
        item["svg"] = item["svg"].replace("M1 2", "M1 3")
        with self.assertRaises(ValueError):
            review.inspect(key, deepcopy(old), new, False)

    def test_words_may_regroup_only_at_equal_advances_and_source_offsets(self):
        def tree(parts):
            return book(lines=[dict(bbox={"width": 10}, segments=[
                dict(kind="text", text=text, width=width) for text, width in parts
            ], sourceStart=i, justifiedSpaceRatio=0.7) for i in range(4)])

        key = next(k for k in review.EXPECTED if k.startswith(review.KOREAN))
        old = tree([("‘헌법(", 4), ("憲法)", 4), ("은’", 2)])
        new = tree([("‘헌법", 3), ("(憲法)", 5), ("은’", 2)])
        row = next(review.earlier.blocks(new))["lines"][0]
        row["justifiedSpaceRatio"] += 1e-14
        self.assertEqual(review.inspect(key, deepcopy(old), new, False), review.EXPECTED[key])
        for bad in ({"sourceStart": 3}, {"justifiedSpaceRatio": 0.71},
                    {"segments": [dict(kind="text", text="‘헌법(憲法)은’", width=9.9)]}):
            wrong = deepcopy(new)
            next(review.earlier.blocks(wrong))["lines"][0].update(bad)
            with self.assertRaises(ValueError):
                review.inspect(key, deepcopy(old), wrong, False)
