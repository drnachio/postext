"""Verify the sole allowed IDML difference for #2843, without rewriting either delivery."""

import argparse
from collections import Counter
import filecmp
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile

STYLES = "Resources/Styles.xml"
PREFIX = "ObjectStyle/Box insets "
STYLE = re.compile(
    rb'<ObjectStyle Self="ObjectStyle/(Box insets [1-9][0-9]*)" Name="\1" '
    rb'EnableTextFrameGeneralOptions="true" EnableTextFrameBaselineOptions="true">'
    rb'<Properties><BasedOn type="string">\$ID/\[None\]</BasedOn></Properties>'
    rb'(<TextFramePreference [^>]+>.*?</TextFramePreference>)</ObjectStyle>'
)
ASSIGNMENT = re.compile(rb'AppliedObjectStyle="ObjectStyle/Box insets [1-9][0-9]*"')
NONE = b'AppliedObjectStyle="ObjectStyle/$ID/[None]"'


def require(test, detail):
    if not test:
        raise ValueError(detail)


def report(path):
    data = json.loads(path.read_bytes())
    for key in ("ms", "length"):
        del data[key]
    return data


def insets(before, after, counts):
    with ZipFile(before) as old, ZipFile(after) as new:
        members = new.namelist()
        require(members == old.namelist() and len(set(members)) == len(members), after)
        styles = new.read(STYLES)
        preferences = {
            "ObjectStyle/" + name.decode(): ET.tostring(ET.fromstring(pref))
            for name, pref in STYLE.findall(styles)
        }
        original, n = STYLE.subn(b"", styles)
        require(n == len(preferences) and n > 0 and original == old.read(STYLES), (after, STYLES))
        counts["styles"] += n
        seen = set()
        for name in members:
            if name == STYLES:
                continue
            left, right = old.read(name), new.read(name)
            if left == right:
                continue
            require(name.startswith("Stories/"), (after, name))
            # Compare the assigned style to the preference of this very
            # frame. An adjacent frame with the right insets is insufficient.
            assignments = 0
            for frame in ET.fromstring(right).iter("TextFrame"):
                key = frame.get("AppliedObjectStyle", "")
                if not key.startswith(PREFIX):
                    continue
                pref = frame.find("TextFramePreference")
                require(pref is not None and ET.tostring(pref) == preferences.get(key), (after, name, key))
                seen.add(key)
                assignments += 1
            original, n = ASSIGNMENT.subn(NONE, right)
            require(n == assignments and n > 0 and left == original, (after, name))
            counts["references"] += n
            counts["stories"] += 1
        require(seen == preferences.keys(), (after, "unused styles"))


def files(root):
    return {f.relative_to(root) for f in root.rglob("*") if f.is_file()}


def compare(before, after, books):
    counts = Counter(identical=0, changed=0, companions=0, reports=0, styles=0, stories=0, references=0)
    names = files(before)
    require(names and names == files(after), "different delivery contents")
    for item in sorted(names):
        a, b = before / item, after / item
        if item.name == "report.json":
            require(report(a) == report(b), item)
            counts["reports"] += 1
        elif item.name != "book.idml":
            require(filecmp.cmp(a, b, shallow=False), item)
            counts["companions"] += 1
        elif filecmp.cmp(a, b, shallow=False):
            counts["identical"] += 1
        else:
            insets(a, b, counts)
            counts["changed"] += 1
    require(counts["identical"] + counts["changed"] == counts["reports"] == books, counts)
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--books", type=int, default=67)
    args = parser.parse_args()
    print(json.dumps(compare(args.before, args.after, args.books)))
