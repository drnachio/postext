"""Verify the explicit source correction in #2623 against both captures."""
from collections import Counter
import json
from pathlib import Path
import sys

from mixed import check, digest, here, read


def capture(directory, group, version):
    inputs = []
    hosts = []
    for name in ("wasm", "native"):
        inputs.append(read(directory / name / "mixed-inputs.jsonl"))
        raw = read(directory / name / "mixed-results.jsonl")
        check(all(r["host"] == name for r in raw.values()), (version, name))
        hosts.append({k: r["control"] for k, r in raw.items()})
    check(inputs[0] == inputs[1] and hosts[0] == hosts[1], version)
    check(list(inputs[0]) == list(hosts[0]), "chapter order")
    pin = here / "results" / f"heading-{group}-{version}.json"
    expected = json.loads(pin.read_text(encoding="utf-8"))
    actual = dict(inputs=digest(inputs[0]), control=digest({k: digest(v) for k, v in hosts[0].items()}))
    check(expected["reference"] == actual, pin)
    return inputs[0], hosts[0]


def units(text):
    return len(text.encode("utf-16-le")) // 2


def shape(state):
    (head,) = state["heads"]
    (slot,) = state["slots"]
    (mark,) = slot["marks"][:1]
    check(head["source"] == slot["source"], "owner")
    check(head["source"][1] == head["lines"][-1]["source"][1], "last line")
    return head, mark


def check_group(group, before, after):
    inputs, old = capture(before, group, "before")
    other, new = capture(after, group, "sources")
    check(inputs == other, "source changed")
    repaired = Counter()
    printed = taller = total = 0
    for key, row in inputs.items():
        check(len(old[key]) == len(new[key]) == 2, key)
        for i, (a, b) in enumerate(zip(old[key], new[key])):
            total += 1
            single = group == "titles" and "/adjacent" not in key
            if single:
                check(a == b, (key, i))
                continue
            end = units(row["markdown"].split(" {", 1)[0]) + i * units(row["inspectMixed"]["insert"])
            ha, ma = shape(a)
            hb, mb = shape(b)
            check(hb["source"] == [0, end], (key, i, "full heading"))
            if a == b:
                continue
            check(ha["source"][1] < end, (key, i, "new change"))
            repaired[end - ha["source"][1]] += 1
            # Remove only the corrected owner/line intervals and the text
            # of the specific label with restored word separators.
            for state, head in [(a, ha), (b, hb)]:
                del state["slots"][0]["source"], head["source"]
                for line in head["lines"]:
                    del line["source"]
            if ma != mb:
                check(group == "breaks", (key, i, "unrelated label"))
                left, right = ma.pop("lines"), mb.pop("lines")
                def title(lines):
                    return " ".join(" ".join(line[0] for line in lines).split())
                check(title(left) != title(right), key)
                check(title(left).replace(" ", "") == title(right).replace(" ", ""), key)
                printed += 1
                if len(left) != len(right):
                    check(len(left) == 2 and len(right) == 3, key)
                    check(ma["frame"].pop("height") == 30 and mb["frame"].pop("height") == 45, key)
                    taller += 1
            check(a == b, (key, i, "unrelated layout or ink"))
    counts = total, dict(repaired), printed, taller
    expected = ((160, {1: 34, 2: 42, 3: 20, 4: 14, 5: 2}, 32, 4)
                if group == "breaks" else (176, {1: 8}, 0, 0))
    check(counts == expected, counts)
    print(group, counts)


if __name__ == "__main__":
    check(len(sys.argv) == 5, "provide original and repaired directories for breaks, then titles")
    check_group("breaks", Path(sys.argv[1]), Path(sys.argv[2]))
    check_group("titles", Path(sys.argv[3]), Path(sys.argv[4]))
