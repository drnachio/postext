"""Compares the findings of both engines on the cases of `replay.mjs`.

    python3 migration/findings/replay.py EXPECTED.jsonl OWN.jsonl [KIND]

A line for each kind: findings that are equal, only in 1.x and only native.
With KIND it shows the differences of that kind.
"""
import collections
import json
import sys


def plain(finding):
    """A finding without what only one engine writes: the block of 1.x, which
    the source range tells here, the chapter of what has no source, and the
    last digits of a division."""
    out = {k: v for k, v in finding.items() if k not in ("blockId", "setting")}
    if "sourceStart" not in out:
        out.pop("chapter", None)
    for name, value in out.items():
        if isinstance(value, float):
            out[name] = int(value) if value == int(value) else round(value, 9)
    return json.dumps(out, sort_keys=True, ensure_ascii=False)


def glyphs(found):
    """The findings of missing characters without what the engines tell in
    another way. 1.x names as `supplier` a family of the same font list and
    the native engine the face that draws, so that it can write several
    findings for one; the characters of 1.x are in the order of the line,
    also from right to left; and it writes the family of `figureStyle` with
    the name that it has inside (`@onum`)."""
    out, merged = [], {}
    for finding in found:
        if not finding["kind"].startswith("glyphFallback"):
            out.append(finding)
            continue
        rest = {k: v for k, v in finding.items() if k not in ("supplier", "characters", "count", "blockId")}
        rest["family"] = rest["family"].split("@")[0]
        key = json.dumps(rest, sort_keys=True)
        if key not in merged:
            merged[key] = {**rest, "characters": set()}
            out.append(merged[key])
        merged[key]["characters"].update(finding["characters"])
    for finding in merged.values():
        finding["characters"] = sorted(finding["characters"])
    return out


def pairs(found, others):
    """Findings with a place that 1.x does not tell are equal to its own."""
    out = collections.Counter()
    for text in found:
        finding = json.loads(text)
        if "sourceStart" in finding:
            continue
        for other in others:
            rest = json.loads(other)
            if "sourceStart" in rest and all(rest.get(k) == v for k, v in finding.items()):
                if set(rest) - set(finding) <= {"sourceStart", "sourceEnd", "chapter"}:
                    count = min(found[text], others[other])
                    out[text, other] += count
                    break
    return out


def places(found, others):
    """The characters that a page lacks of a face, where the engines share
    them out in another way between a figure, its labels and its chips."""
    def pages(texts):
        out = collections.defaultdict(lambda: [set(), []])
        for text in texts:
            finding = json.loads(text)
            if finding["kind"] == "glyphFallbackAt":
                key = tuple(str(finding.get(k)) for k in ("pageIndex", "family", "weight", "style"))
                out[key][0].update(finding["characters"])
                out[key][1].append(text)
        return out

    own, equal = pages(others), []
    for key, (characters, texts) in pages(found).items():
        if own[key][0] == characters:
            equal += [(text, own[key][1]) for text in texts]
    return equal


def rows(name):
    for line in open(name, encoding="utf-8"):
        yield json.loads(line)


def differences(row, other):
    """The findings of a case that are equal, only in 1.x and only native,
    and whether the lists have the same order."""
    lists = []
    for found in map(glyphs, (row["findings"], other["findings"])):
        # Each chapter of 1.x tells again of the settings of the book.
        settings, rest = {}, []
        for finding in found:
            text = plain(finding)
            if finding.get("setting") or "path" in finding and "sourceStart" not in finding:
                settings[text] = None
            else:
                rest.append(text)
        lists.append(rest + list(settings))
    a, b = map(collections.Counter, lists)
    for (text, told), count in pairs(a - b, b - a).items():
        b[told] -= count
        b[text] += count
    b = +b
    for text, told in places(a - b, b - a):
        for found in told:
            b.pop(found, None)
        b[text] = a[text]
    return a & b, a - b, b - a, lists[0] == lists[1]


def main():
    expected, own, *shown = sys.argv[1:]
    native = {row["key"]: row for row in rows(own)}
    counts = {name: collections.Counter() for name in ("equal", "1.x", "native")}
    cases = same = ordered = 0
    for row in rows(expected):
        other = native.get(row["key"])
        if other is None:
            continue
        cases += 1
        if row["findings"] is None or other["findings"] is None:
            same += row["findings"] is other["findings"]
            print(row["key"], "1.x:", row.get("error"), "native:", other.get("error"))
            continue
        equal, left, extra, order = differences(row, other)
        if not left and not extra:
            same += 1
            ordered += order
        for name, found in (("equal", equal), ("1.x", left), ("native", extra)):
            for text, count in found.items():
                kind = json.loads(text)["kind"]
                counts[name][kind] += count
                if name != "equal" and kind in shown:
                    print(f"{row['key'][-70:]} {name}{'' if count == 1 else f' x{count}'} {text}")
    print(f"{cases} cases, {same} with the same findings, {ordered} of them in the same order")
    print(f"{'kind':30}{'equal':>8}{'1.x':>8}{'native':>8}")
    for kind in sorted(set().union(*counts.values())):
        print(f"{kind:30}" + "".join(f"{counts[name][kind]:8}" for name in counts))


if __name__ == "__main__":
    main()
