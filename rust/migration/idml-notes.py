"""Compare retained IDML sets immediately before and after the QR note correction (#2861)."""
import argparse
from collections import Counter
import filecmp
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile


spec = spec_from_file_location("idml_insets", Path(__file__).with_name("idml-insets.py"))
checks = module_from_spec(spec)
spec.loader.exec_module(checks)
require = checks.require


def points(item):
    return item.findall("Properties/PathGeometry/GeometryPathType/PathPointArray/PathPointType")


def extent(item):
    a, b, c, d, x, y = map(float, item.attrib["ItemTransform"].split())
    require((a, b, c, d) == (1, 0, 0, 1), "Unexpected rotation in the two Señales editions")
    xy = [tuple(map(float, p.attrib["Anchor"].split())) for p in points(item)]
    return min(u for u, _ in xy) + x, min(v for _, v in xy) + y, max(u for u, _ in xy) + x, max(v for _, v in xy) + y


def mask(item):
    # The writer rounds to four decimal places. Compare all vertices
    # relative to the first, allowing translation only.
    vertices = []
    for p in points(item):
        require(p.get("LeftDirection") == p.get("Anchor") == p.get("RightDirection"), "Bent QR edge")
        vertices.append(tuple(map(float, p.attrib["Anchor"].split())))
    x, y = vertices[0]
    return [(u - x, v - y) for u, v in vertices]


def delivery(path):
    with ZipFile(path) as book:
        stories = [ET.fromstring(book.read(k)) for k in book.namelist() if k.startswith("Stories/")]
        spreads = [ET.fromstring(book.read(k)) for k in book.namelist() if k.startswith("Spreads/")]
        urls = Counter(t.attrib["DestinationURL"] for t in ET.fromstring(book.read("designmap.xml")).iter()
                       if "DestinationURL" in t.attrib)
        resources = {k: book.read(k) for k in book.namelist()
                     if k != "designmap.xml" and not k.startswith(("Stories/", "Spreads/", "MasterSpreads/"))}
        masters = [ET.fromstring(book.read(k)) for k in book.namelist() if k.startswith("MasterSpreads/")]
    ids, empty, text = {}, set(), {}
    for tree in stories:
        story = tree.find("Story")
        key = story.attrib["Self"]
        if story.find("ParagraphStyleRange") is None:
            require([v.tag for v in story] == ["StoryPreference", "InCopyExportOption"], f"{path} nonempty fragment")
            empty.add(key)
        else:
            ids[key] = len(ids)
            text[key] = "".join(t.text or "" for t in story.iter("Content"))

    def normalized(element):
        # Removing an empty frame renumbers subsequent objects. Resolve
        # embedded frame references by their target's position in the book.
        xml = re.sub(r'\bSelf="u[0-9a-f]+(p\d+)?"', r'Self="_\1"', ET.tostring(element, encoding="unicode"))
        return re.sub(r'ParentStory="(u[0-9a-f]+)"', lambda m: f'ParentStory="{ids[m[1]]}"', xml)

    content = [normalized(t) for t in stories if t.find("Story").get("Self") not in empty]
    frames, pictures, symbols, note_ids = [], [], [], []
    rules, threaded = Counter(), []
    for index, spread in enumerate(spreads):
        notes = []
        for frame in spread.iter("TextFrame"):
            key = frame.attrib["ParentStory"]
            if key in empty:
                continue
            if re.match(r"^\d+\u2002", text[key]):
                notes.append((len(note_ids), extent(frame)))
                note_ids.append((index, ids[key]))
            else:
                # The threaded English frame on spread 20 gains one line
                # of capacity at the foot. Keep its top and links fixed.
                if index == 19 and ids[key] == 58 and frame.get("PreviousTextFrame") != "n" and not threaded:
                    threaded.append(tuple(round(value, 3) for value in extent(frame)))
                    del frame.attrib["ItemTransform"]
                    for point in points(frame):
                        point.attrib.clear()
                frames.append((index, normalized(frame)))
        for item in spread.iter("Polygon"):
            x, y, right, bottom = extent(item)
            fits = [n for n, (l, t, r, b) in notes if l <= x and t <= y and right <= r and bottom <= b]
            require(not fits or fits == [len(symbols)], f"{path} QR inside a different note")
            symbols.append((mask(item), bool(fits)))
        pictures.extend((index, normalized(item)) for item in spread.iter("Rectangle"))
        rules.update(tuple(round(value, 3) for value in extent(item)) for item in spread.iter("GraphicLine"))
    require(len(note_ids) == len(symbols), f"{path} different counts of notes and codes")
    fixed = (resources, list(map(normalized, masters)), content, frames, pictures, note_ids, urls)
    return fixed, symbols, len(empty), rules, threaded


def compare(before, after):
    names = checks.files(before)
    require(names and names == checks.files(after), "Different delivery contents")
    counts = Counter()
    for item in sorted(names):
        left, right = before / item, after / item
        if item.name == "report.json":
            require(checks.report(left) == checks.report(right), item)
            counts["reports"] += 1
        elif item.name != "book.idml":
            require(filecmp.cmp(left, right, shallow=False), item)
            counts["companions"] += 1
        elif filecmp.cmp(left, right, shallow=False):
            counts["identical"] += 1
        else:
            edition = item.parent.name
            require(edition in ("senales.en", "senales.es"), item)
            old, a, missing, rules, former = delivery(left)
            new, b, remaining, current, extra = delivery(right)
            require(old == new, f"{item} changed resources, stories, other frames, pictures, note order or URLs")
            expected = 2 if edition == "senales.en" else 1
            require(len(a) == len(b) == (16 if expected == 2 else 14), f"{item} changed code count")
            require(missing == expected and not remaining, item)
            if edition == "senales.en":
                # One note group moves up. The other group moves to
                # the neighbouring column, sharing its separator.
                rules.subtract([(45.354, 179.657, 92.126, 179.657), (45.354, -18.343, 92.126, -18.343)])
                rules.update([(45.354, 166.457, 92.126, 166.457)])
                if former:
                    require(former == [(-436.535, -273.543, -246.449, 56.457)], item)
                    require(extra == [(-436.535, -273.543, -246.449, 69.657)], item)
            require(rules == current and len(former) == len(extra), f"{item} unexpected flow changes")
            require(sum(not fits for _, fits in a) == expected, f"{item} unexpected starting bounds")
            for (p, _), (q, fits) in zip(a, b, strict=True):
                require(fits and len(p) == len(q), f"{item} QR outside its frame or missing vertices")
                require(all(abs(x - u) < 0.00021 and abs(y - v) < 0.00021 for (x, y), (u, v) in zip(p, q)),
                        f"{item} changed QR pattern")
            counts.update(changed=1, codes=len(b), earlierOverflows=missing, urls=sum(new[-1].values()))
    require(counts["reports"] == 67 and counts["identical"] == 65 and counts["changed"] == 2, counts)
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.before, args.after), sort_keys=True))
