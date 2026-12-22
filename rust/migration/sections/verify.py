"""Independent old-mode equivalence and direct native section checks (#2571)."""
import argparse
import hashlib
import json
import math
from pathlib import Path


def read(path):
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    result = {row["name"]: row for row in rows}
    assert rows and len(result) == len(rows), f"Empty or repeated case in {path}"
    return result


def same(x, y):
    if isinstance(x, dict):
        return isinstance(y, dict) and x.keys() == y.keys() and all(same(v, y[k]) for k, v in x.items())
    if isinstance(x, list):
        return isinstance(y, list) and len(x) == len(y) and all(map(same, x, y))
    if type(x) in (float, int):
        return type(y) in (float, int) and abs(x - y) < 1e-6
    return type(x) is type(y) and x == y


def reference(rows):
    return {name: {k: v for k, v in row.items() if k != "ms"} for name, row in rows.items()}


def digest(row):
    data = json.dumps(row, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(data.encode()).hexdigest()


def samples(values):
    if not values:
        return None
    assert len(values) == 101 and all(math.isfinite(x) and x >= 0 for x in values)
    return [sorted(values)[math.ceil(len(values) * p / 100) - 1] for p in (50, 95, 99)]


def fields(row):
    pages = row["pages"]
    result = {"pages": len(pages), "warnings": row["warnings"]}
    result["labels"] = [[p["label"], p["blank"]] for p in pages]
    for key in ("headings", "body"):
        result[key] = [p[key] for p in pages]
    for side in ("header", "footer"):
        result[side] = [[
            [e["id"], e["kind"], e["image"], [l[0] for l in e["lines"]]] for e in p[side]
        ] for p in pages]
        result[side + "Design"] = [p[side] for p in pages]
    return result


def reading_sequences(direct):
    count = {}
    for key, row in direct.items():
        for i, page in enumerate(row["pages"]):
            sequence = page["sectionContent"]
            if key != "our-world":
                assert not sequence, (key, sequence)
                continue
            visible = [(j, e) for j, e in enumerate(page["header"]) if e["lines"]]
            assert len(visible) == len(sequence)
            for (ordinal, element), (role, path, text, start, end) in zip(visible, sequence):
                assert path == f"/headingStyles/{i}/header/elements/{ordinal}"
                assert role == ("heading" if element["id"].startswith("title-") else "paragraph")
                words = "".join(line[0] for line in element["lines"])
                assert "".join(text.casefold().split()) == "".join(words.casefold().split())
                assert end - start == len(element["lines"])
            count[key] = count.get(key, 0) + len(sequence)
    assert count == {"our-world": 16}
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("wasm", "addon", "direct"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--require", nargs="+", help="pages labels headings body header footer warnings or all")
    parser.add_argument("--require-reading", action="store_true")
    parser.add_argument("--baseline", type=Path, help="check the original inputs and both 1.x trees")
    args = parser.parse_args()
    wasm, addon, direct = map(read, (args.wasm, args.addon, args.direct))
    old = reference(wasm)
    assert old == reference(addon), "1.x engines disagree"
    assert old.keys() == direct.keys(), "different case sets"
    digests = {k: digest(v) for k, v in old.items()}
    if args.baseline:
        for name, value in json.loads(args.baseline.read_text())["reference"].items():
            assert digests.get(name) == value, f"Original input, font, resource or result changed in {name}"
    real = "our-world"
    before, after = old[real], direct[real]
    differences = {k: [] for k in fields(before)}
    for name, case in old.items():
        native = fields(direct[name])
        for k, expected in fields(case).items():
            if not same(expected, native[k]):
                differences[k].append(name)
    report = {
        "reference": digests,
        "fonts": before["fonts"],
        "cases": len(old),
        "pages": {k: sum(len(v["pages"]) for v in rows.values()) for k, rows in [("original", old), ("direct", direct)]},
        "mismatches": differences,
        "matches": {k: len(old) - len(v) for k, v in differences.items()},
        "our-world": {
            "sha256": before["hash"],
            "pages": [len(before["pages"]), len(after["pages"])],
            "contentWarnings": [len(before["warnings"]), len(after["warnings"])],
            "paintedGlyphs": after["glyphs"],
            "paintedImages": after["images"],
            "samples": len(after["ms"] or []),
            "composeMs": {k: samples(v[real]["ms"]) for k, v in [("wasm", wasm), ("addon", addon), ("direct", direct)]},
            "nativeAllocations": samples(after["requests"]),
            "nativeBytes": samples(after["bytes"]),
        },
    }
    if args.require_reading:
        report["sectionContent"] = reading_sequences(direct)
    print(json.dumps(report, indent=2, ensure_ascii=False, allow_nan=False))
    for k in (differences if args.require == ["all"] else args.require or []):
        assert not differences[k], (k, differences[k])


if __name__ == "__main__":
    main()
