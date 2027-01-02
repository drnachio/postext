#!/usr/bin/env python3
"""Check a retained, complete Sandbox replay without changing the historical comparison.

    python3 review.py WORK RUN [--before PRE_BUMP_RUN] [--against APPROVED.json]

Use run.mjs --installed ... --keep --replay --out RUN first. Names
are under WORK/out. The optional pre-bump run must contain identical
bytes, except for the exact engine version in each pagination record.
"""
import argparse
from collections import Counter
import gzip
import hashlib
import json
from pathlib import Path
import re
import sys
import unicodedata


HERE = Path(__file__).resolve().parent
LABEL = ["record.engine differs", 1, "1.149.1/4", "2.0.0/4"]
KINDS = ("body", "objects", "running")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(value):
    return hashlib.sha256(json.dumps(value, ensure_ascii=False, sort_keys=True,
                                     separators=(",", ":")).encode()).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def split_record(row):
    """Read only the record, never search and replace in a document."""
    start = row.index(b',"record":') + len(b',"record":')
    end = row.index(b',"tree":', start)
    return start, end, row[start:end]


def check_label(line, version):
    _, _, record = split_record(line)
    if record == b"null":
        return False
    data = json.loads(record)
    if not data:
        return False
    require(data["engine"] == version, f"Unexpected pagination engine {data['engine']}")
    return True


def before_bump(line):
    """Only for the optional byte comparison with the earlier native build."""
    start, end, record = split_record(line)
    if not check_label(line, LABEL[3]):
        return line
    marker = b'"engine":"2.0.0/4"'
    require(record.count(marker) == 1, "Ambiguous engine label")
    return line[:start] + record.replace(marker, b'"engine":"1.149.1/4"', 1) + line[end:]


def classify(row):
    """Keep the original verdict. Distinguish the cache version from every other field."""
    require(row["verdict"] in ("equal", "listed", "different"), f"{row['key']} was not set")
    labels = [f for f in row["fields"] if f[0].startswith("record.engine ")]
    require(labels == [] or labels == [LABEL], f"{row['key']} unexpected cache record {labels}")
    if not labels:
        return row["verdict"], False
    require(row["verdict"] == "different" and "record" in row["bad"], f"{row['key']} missing record difference")
    if len(row["fields"]) > 1:
        return "different", True
    require(set(row["bad"]) <= {"record", "members", "tree", "look", "lines"}, f"{row['key']} inconsistent report")
    return ("listed" if row["used"] else "equal"), True


def rotated(tree):
    """Compare the placed object and the occupied band independently (decision 052)."""
    out = []
    for page in tree["pages"]:
        for column in page["columns"]:
            for block in column["blocks"]:
                obj = block.get("resourceBlock") or {}
                if "rotation" in obj:
                    out.append((page["index"], obj["resource"]["id"], block["bbox"],
                                obj["rotation"], obj["bodyRect"]))
    return out


def check_placements(original, current):
    """1.x reserves the band. Rust reports the centered figure with the same transform."""
    def near(x, y):
        return abs(x - y) <= 0.01

    def same(a, b):
        return a.keys() == b.keys() and all(a[k] == b[k] or
            isinstance(a[k], (int, float)) and isinstance(b[k], (int, float)) and near(a[k], b[k]) for k in a)

    count = 0
    for old, new in zip(original, current, strict=True):
        page, name, band, turn, body = old
        at, other, box, rotation, image = new
        require((page, name) == (at, other) and same(body, image) and same(turn, rotation),
                f"{name} moved or resized on page {page}")
        require(near(band["y"], box["y"]) and near(band["height"], box["height"])
                and near(band["x"] + band["width"]/2, box["x"] + box["width"]/2)
                and near(box["width"], turn["height"]) and near(box["x"], turn["originX"])
                and near(box["y"] + box["height"], turn["originY"]) and turn["direction"] == "ccw",
                f"{name} unexpected placement on page {page}")
        count += not near(band["width"], box["width"])
    require(count > 0, "No turned figure accounts for the changed boxes")
    return count


def visit(node, parent=None):
    if isinstance(node, list):
        for v in node:
            yield from visit(v, parent)
    elif isinstance(node, dict):
        if parent in ("lines", "rows", "cellLines") and isinstance(node.get("text"), str):
            yield node["text"]
        else:
            for field in sorted(node):
                if field not in ("segments", "glyphs") and isinstance(node[field], (dict, list)):
                    yield from visit(node[field], field)


def passages(tree):
    groups = (("columns", "composed"), ("floats", "marginNotes", "footnoteAreas"),
              ("header", "footer", "openerBand", "designOverlay"))
    return [[[word for field in fields for word in visit(p.get(field))] for p in tree["pages"]]
            for fields in groups]


def placements(tree):
    """Object identities in storage order, with page-local geometry."""
    items = []
    for page in tree["pages"]:
        for group in ("floats", "marginNotes", "footnoteAreas"):
            for block in page.get(group, []):
                obj = block.get("resourceBlock") or {}
                label = (obj.get("resource") or {}).get("id")
                identity = (page["index"], group, block.get("type"), block.get("contentIndex"), label)
                items.append((identity, block.get("bbox")))
    return items


# Decision 601. Each entry describes all note groups in a column,
# including disconnected ones. A scrolling chapter and its copy in
# the book have the same box. The text, rule and individual notes do
# not move. Pin both upper edges and the shared lower edge in px.
NOTE_BOUNDS = {
    ("openstax-fisica.en", 2): (198967.55763, 195500.51763),
    ("openstax-fisica.en", 3): (198684.13352, 197706.69352),
    ("openstax-fisica.es", 2): (199341.89881, 195083.41417),
}


def note_envelope(key, item, before, after):
    """Only these six aggregate rectangles can grow above their old top."""
    if not isinstance(item, tuple) or item[1:] != ("footnoteAreas", None, None, None):
        return False
    for (name, chapter), (old, new) in NOTE_BOUNDS.items():
        if (key, item[0]) not in ((f"{name}/{chapter}/html-scroll", 0), (f"{name}/book/html-scroll", chapter + 1)):
            continue
        def matches(rect, top):
            expected = dict(x=0, y=top, width=693.21496, height=old + 107.36 - top)
            return rect and rect.keys() == expected.keys() and all(abs(rect[k] - v) < 0.0001 for k, v in expected.items())
        return matches(before, old) and matches(after, new)
    return False


def verify_order(key, before, after):
    """Check every placement, including the reviewed aggregate note bounds."""
    a, b = dict(before), dict(after)
    require(len(a) == len(before) == len(after) == len(b) and a.keys() == b.keys(), f"{key} changed objects")
    require(list(a) != list(b), f"{key} changed text within an object")
    for item, rect in a.items():
        other = b[item]
        if note_envelope(key, item, rect, other):
            continue
        require(rect == other or rect and other and rect.keys() == other.keys()
                and all(abs(x - other[k]) <= 0.01 for k, x in rect.items()), f"{key} moved {item}")
    return len(a)


def guide_code(key, before, after):
    """The one changed cell in the guide's syntax table (#2743).
    The Chinese 1.x example has the same characters in another order.
    Never classify that as reordering whole objects.
    """
    if not re.fullmatch(r"postext-guide\.[\w-]+/(?:5|book)/(?:paginate|unpaginated|html-paged|html-scroll)", key):
        return False
    if len(before) != len(after):
        return False
    old = "$…$ / $$…$$ / " + ("` `abc `" if key.startswith("postext-guide.zh-Hans/") else " `abc ")
    changes = []
    for a, b in zip(before, after):
        if len(a) != len(b):
            return False
        changes.extend((x, y) for x, y in zip(a, b) if x != y)
    return changes == [(old, "$…$ / $$…$$ / ```abc")]


def compare(a, b):
    """Describe the first level at which strings agree. Only 'literal' is exact."""
    if a == b:
        return "literal"
    if list(map("".join, a)) == list(map("".join, b)):
        return "cuts"
    x, y = ("".join("".join(page) for page in side) for side in (a, b))
    if x == y:
        return "pages"
    x, y = ("".join(unicodedata.normalize("NFC", s).split()) for s in (x, y))
    if x == y:
        return "spaces"
    x, y = (re.sub("[-‐‑\u00ad\u200b]", "", s) for s in (x, y))
    if x == y:
        return "hyphen"
    return "order" if Counter(x) == Counter(y) else "text"


def inspect(file, expected, version, capture, figures, before=None):
    """Hash the uncompressed stream, including configurations. Check order and coverage."""
    h = hashlib.sha256()
    earlier = gzip.open(before, "rb") if before else None
    try:
        index = 0
        with gzip.open(file, "rb") as stream:
            for line in stream:
                h.update(line)
                config = line.startswith(b'{"config"')
                if earlier:
                    old = next(earlier, None)
                    require(old == (line if config else before_bump(line)),
                            f"{file.stem} row {index} changed beyond the engine label")
                    del old
                if config:
                    continue
                require(index < len(expected), f"Extra build in {file}")
                key, changed = expected[index]
                require(line.startswith(b'{"key":' + json.dumps(key, ensure_ascii=False).encode() + b','),
                        f"Expected {key} in {file}")
                require(check_label(line, version) == changed, f"{key} cache record does not match the report")
                if key in capture:
                    tree = json.loads(line)["tree"]
                    capture[key] = passages(tree), placements(tree)
                    del tree
                if key in figures:
                    figures[key] = rotated(json.loads(line)["tree"])
                index += 1
        require(index == len(expected), f"Missing builds in {file}")
        if earlier:
            require(next(earlier, None) is None, f"Extra builds in {before}")
        return h.hexdigest()
    finally:
        if earlier:
            earlier.close()


def review(work, run, before=None):
    out = work / "out" / run
    prior = work / "out" / before if before else None
    references = work / "cases"
    names = sorted(path.parent.name for path in references.glob("*/ref.jsonl.gz"))
    require(len(names) == 67 and names == sorted(p.name.removesuffix(".jsonl.gz") for p in out.glob("*.jsonl.gz")),
            "Expected all 67 editions in the recording and the retained replay")
    editions = {}
    raw, checked = Counter(), Counter()
    versions = 0
    texts = {kind: Counter() for kind in KINDS}
    keys = set()
    for name in names:
        rows = read(out / f"{name}.json")
        expected, picked, turns = [], {}, {}
        for row in rows:
            key = row["key"]
            require(key.startswith(name + "/") and key not in keys, f"Unexpected build {key}")
            keys.add(key)
            kind, changed = classify(row)
            raw[row["verdict"]] += 1
            checked[kind] += 1
            versions += changed
            expected.append((key, changed))
            if kind == "different":
                picked[key] = None
            elif "lines" in row["bad"]:
                turns[key] = None
        reference, current = picked.copy(), picked.copy()
        first, second = turns.copy(), turns.copy()
        ref = inspect(references / name / "ref.jsonl.gz", expected, LABEL[2], reference, first)
        file = out / f"{name}.jsonl.gz"
        native = inspect(file, expected, LABEL[3], current, second, prior / file.name if prior else None)
        for key in turns:
            turns[key] = check_placements(first[key], second[key])
        reordered = {}
        for key in picked:
            (a, old), (b, new) = reference[key], current[key]
            kinds = [compare(x, y) for x, y in zip(a, b, strict=True)]
            if kinds[1] in ("text", "order") and guide_code(key, a[1], b[1]):
                kinds[1] = "code"
            for field, difference in zip(KINDS, kinds, strict=True):
                texts[field][difference] += 1
            if kinds[1] == "order":
                reordered[key.removeprefix(name + "/")] = verify_order(key, old, new)
            picked[key] = kinds
        editions[name] = dict(builds=len(rows), referenceSHA256=ref, nativeSHA256=native,
                              comparisonSHA256=digest(rows), reorderedObjects=reordered,
                              turnedBoxes={k.removeprefix(name + "/"): v for k, v in turns.items()}, different={
                                  k.removeprefix(name + "/"): v for k, v in picked.items()})
        print(name, len(rows), len(picked), file=sys.stderr, flush=True)
    summary = read(out / "summary.json")
    require(len(keys) == summary["taken"] == 3765 and summary["failed"] == 0 and summary["verdicts"] == raw,
            "Incomplete comparison or inconsistent summary")
    return dict(builds=len(keys), keysSHA256=digest(sorted(keys)), knownSHA256=digest(read(HERE / "known.json")),
                raw=raw, engine=LABEL, versionDifferences=versions, excludingVersion=checked,
                textFields=list(KINDS), text=texts, editions=editions)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("run")
    parser.add_argument("--before")
    parser.add_argument("--against", type=Path)
    args = parser.parse_args()
    report = review(args.work, args.run, args.before)
    print(json.dumps(report, indent=2, ensure_ascii=False, sort_keys=True))
    if args.against:
        approved = read(args.against)
        if report != approved:
            for k, v in report["editions"].items():
                if approved["editions"].get(k) != v:
                    print(f"Review {k}", file=sys.stderr)
            raise SystemExit("Sandbox replay differs from the reviewed set")


if __name__ == "__main__":
    main()
