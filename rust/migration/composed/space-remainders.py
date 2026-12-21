"""Check the exact effect of losing kerning at a forced break (#2548)."""
from collections import defaultdict
from copy import deepcopy
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
shared = runpy.run_path(str(HERE / "hanging-geometry.py"))
check, close, encoded = shared["check"], shared["close"], shared["encoded"]


def projected(row, old):
    """Use isolated EB Garamond runs at 12 pt. Leave unrelated cells untouched."""
    key = row["key"]
    sample, measure, align, _ = key.split("-")
    width = int(measure)
    fields = deepcopy(old)
    right = 18 + width

    def change(i, text, before, actual):
        box, run = fields["boxes"][i], fields["paint"][i]
        check(run[:2] == [i, text] and close(run[3], before), key, i, run)
        check(close(box[2], before), key, i, box)
        box[2] = actual
        run[2] = right - actual if align == "right" else 18
        run[3] = actual

    # "bove" measured whole is 21.576. The mark is 3.288.
    if sample == "twice":
        if width == 18:
            change(3, "ve-", 21.576 - 12.120 + 3.288, 9.636 + 3.288)
        else:
            change(3, "e-", 21.576 - 17.196 + 3.288, 4.680 + 3.288)

    if width == 18:
        if sample == "twice":
            # "board" loses the pair between "bo" and "ard".
            i, j, delta = 6, 0, 26.748 - 12.120 - 14.868
        else:
            # Bold "ground" is divided into "gr", "ou", "nd".
            i, j, delta = 5, 1, 36.900 - 10.968 - 12.648 - 13.428
        change(i, "　", 12 + delta, 12)
        _, y, _, h, _ = fields["boxes"][i]
        x = fields["paint"][i][2]
        fields["stops"][2*j:2*j+2] = [[x, y + h/2], [x + 12, y + h/2]]
        fields["highlights"][j] = [[x, y, 12, h]]
    return fields


def prior_remainders(lines):
    saved = defaultdict(dict)
    for record in (HERE.parent / "baseline/composed/space-remainder-fields.ndjson").read_text().splitlines():
        keys, field, before = json.loads(record)
        for key in keys:
            saved[key][field] = before
    check(len(saved) == 12, "incomplete set of remainders")
    restored = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        old = saved.pop(key, None)
        if old:
            for field, expected in projected(row, old).items():
                actual = row["observed"][field]
                check(close(expected, actual) and not close(old[field], actual), key, field)
                current = encoded(field, actual)
                check(line.count(current) == 1, key, field)
                line = line.replace(current, encoded(field, old[field]))
        restored.append(line)
    check(not saved, "missing remainder cases", list(saved))
    return b"".join(restored)
