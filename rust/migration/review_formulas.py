#!/usr/bin/env python3
"""Check installed formula records, including independent 1.x label controls."""
import argparse
from collections import Counter
import hashlib
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import xml.etree.ElementTree as ET

spec = spec_from_file_location("geometry", Path(__file__).with_name("math-geometry-diff.py"))
geometry = module_from_spec(spec)
spec.loader.exec_module(geometry)
FIELDS = ("tex", "display", "em", "lineBoxPx", "containerWidthPx")
OFFICE = ("omml", "inherited", "styled")
SVG = "{http://www.w3.org/2000/svg}"
MML = "{http://www.w3.org/1998/Math/MathML}"


def rows(path):
    with path.open(encoding="utf-8") as file:
        for record in file:
            yield json.loads(record)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def same(x, y):
    if isinstance(x, dict) and isinstance(y, dict):
        return x.keys() == y.keys() and all(same(v, y[k]) for k, v in x.items())
    if isinstance(x, list) and isinstance(y, list):
        return len(x) == len(y) and all(same(a, b) for a, b in zip(x, y))
    if type(x) in (float, int) and type(y) in (float, int):
        return abs(x - y) < 1e-8
    return type(x) is type(y) and x == y


def different(left, right):
    fields = [k for k in ("xml", *OFFICE) if left[k] != right[k]]
    a, b = left["drawing"], right["drawing"]
    for key in sorted((a.keys() | b.keys()) - {"paths", "svg"}):
        if key not in a or key not in b or not same(a[key], b[key]):
            fields.append(key)
    ink = geometry.paint(a["paths"], b["paths"])
    if ink:
        fields.append(ink)
    return fields


def check_svg(drawing, counts):
    root = ET.fromstring(drawing["svg"])
    require(root.tag == SVG + "svg", "missing standalone SVG namespace")
    box = drawing["viewBox"]
    require(same(list(map(float, root.get("viewBox").split())), [box[k] for k in ("minX", "minY", "width", "height")]),
            "SVG view box")
    for dim in ("width", "height"):
        require(same(float(root.get(dim)), drawing[dim + "Px"]), "SVG " + dim)
    before = 0
    letters = iter(drawing.get("fallbackText", []))
    paths = drawing["paths"]
    for item in root:
        if item.tag == SVG + "path":
            require(item.attrib == paths[before], "SVG path or fill")
            before += 1
        else:
            require(item.tag == SVG + "text", "unexpected SVG element")
            letter = next(letters, None)
            require(letter and letter["beforePath"] == before and item.text == letter["text"], "fallback order or text")
            require(item.get("fill") == letter["fill"] and item.get("font-family") == "serif", "fallback font or fill")
            require(same(float(item.get("font-size").removesuffix("px")), letter["em"]), "fallback size")
            matrix = item.get("transform")
            require(matrix.startswith("matrix(") and matrix.endswith(")"), "missing fallback transform")
            require(same(list(map(float, matrix[7:-1].split())), [1, 0, 0, 1, letter["x"], letter["y"]]),
                    "fallback position")
            counts["fallbackLetters"] += 1
    require(before == len(paths) and next(letters, None) is None, "missing ink")
    counts["paths"] += before


def check_markup(entry, counts):
    root = ET.fromstring(entry["xml"]["mathml"])
    require(root.tag == MML + "math", "missing MathML namespace")
    annotation = root.find(".//" + MML + "annotation")
    require(annotation is not None and annotation.get("encoding") == "application/x-tex"
            and annotation.text == entry["tex"], "source annotation")
    if entry["omml"] is None:
        require(all(entry[k] is None for k in OFFICE), "inconsistent Office Math refusal")
        counts["noEquation"] += 1
        return
    for key in OFFICE:
        xml = entry[key]
        require(xml is not None, "missing Office Math override")
        story = ET.fromstring(f'<root xmlns:m="urn:math" xmlns:w="urn:word">{xml}</root>')
        require(len(story) == 1 and len(story.findall(".//{urn:math}oMath")) == 1, "Office Math equation count")
        expected = "oMathPara" if entry["display"] else "oMath"
        require(story[0].tag == "{urn:math}" + expected, "Office Math display mode")
    counts["editable"] += 1


def compare(published, reference, candidate, labels):
    inputs = [published, reference, candidate, labels]
    fresh = {r["index"]: r for r in rows(labels)}
    counts = Counter()
    changes = Counter()
    for i, (old, ref, new) in enumerate(zip(*map(rows, inputs[:3]), strict=True)):
        try:
            require(all(old[k] == ref[k] == new[k] for k in FIELDS), "input mismatch")
            delta = different(ref, new)
            require(not delta, f"differs from corrected 1.x in {delta}")
            check_svg(new["drawing"], counts)
            check_markup(new, counts)
            counts["cases"] += 1
            for key in ("unknownMacros", "unsupported", "labels"):
                counts[key] += bool(new["xml"][key])
            try:
                ET.fromstring(old["drawing"]["svg"])
            except ET.ParseError as error:
                require("unbound prefix" in str(error), f"unexpected 1.x SVG error {error}")
                counts["unboundPrefix1x"] += 1
            delta = different(old, ref)
            if i in fresh:
                control = fresh.pop(i)
                require(control["tex"] == old["tex"] and r"\label{" in old["tex"], "wrong label control")
                require("multiply defined" in old["drawing"].get("error", ""), "unexpected label diagnostic")
                require(not different(control, ref), "fresh label conversion still differs")
                counts["isolatedLabels"] += 1
            elif delta:
                require(delta == ["fallbackText"] and "fallbackText" not in old["drawing"],
                        f"unreviewed 1.x differences {delta}")
                counts["restoredFallback"] += 1
            else:
                counts["same1x"] += 1
            changes.update(delta)
        except Exception as error:
            raise ValueError(f'row {i}, {new["tex"][:70]!r}: {error}') from error
    require(not fresh and counts["cases"] > 0, "missing inputs or surplus controls")
    return dict(checks=dict(counts), originalDifferences=dict(changes),
                sha256=dict(zip(("published", "checkout", "candidate", "isolated"), map(digest, inputs))))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("published", "reference", "candidate", "labels"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--against", type=Path)
    args = parser.parse_args()
    result = compare(args.published, args.reference, args.candidate, args.labels)
    if args.against:
        require(result == json.loads(args.against.read_text()), "recorded result changed")
    print(json.dumps(result, indent=2, sort_keys=True))
