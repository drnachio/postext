"""Check deliveries from sandbox/idml.mjs independently of either Postext reader."""

import argparse
import base64
import json
from collections import Counter
from pathlib import Path
from urllib.parse import unquote
from xml.etree import ElementTree as ET
from zipfile import ZIP_STORED, ZipFile


def require(test, detail):
    if not test:
        raise ValueError(detail)


def companions(folder):
    files = set()
    if folder.exists():
        for file in folder.iterdir():
            require(file.is_file() and file.stat().st_size, file)
            require(file.name.casefold() not in files, f"duplicate companion {file}")
            files.add(file.name.casefold())
    return files


def inspect(path, report):
    links, stories, parents = set(), set(), set()
    visible, applied = {}, set()
    counts = Counter(books=1)
    with ZipFile(path) as archive:
        members = archive.infolist()
        names = {m.filename for m in members}
        require(len(names) == len(members), "duplicate member")
        require(members[0].filename == "mimetype" and members[0].compress_type == ZIP_STORED
                and archive.read("mimetype") == b"application/vnd.adobe.indesign-idml-package", "mimetype")
        root = ET.fromstring(archive.read("META-INF/container.xml"))
        require([e.get("full-path") for e in root.findall(".//{*}rootfile")] == ["designmap.xml"], "rootfile")
        design = ET.fromstring(archive.read("designmap.xml"))
        parts = [e.get("src") for e in design.iter() if "src" in e.attrib]
        require(len(set(parts)) == len(parts)
                and set(parts) == names - {"mimetype", "META-INF/container.xml", "designmap.xml"},
                "missing, duplicate or unreferenced design map part")
        for el in design.iter("Condition"):
            visible[el.attrib["Self"]] = el.attrib["Visible"] == "true"
        for name in parts:
            counts["parts"] += 1
            require(name.endswith(".xml") and not name.startswith("/") and ".." not in name.split("/"), name)
            with archive.open(name) as stream:
                for _, el in ET.iterparse(stream):
                    if name.startswith("Spreads/") and el.tag == "Page":
                        counts["pages"] += 1
                    elif el.tag == "Story" and name.startswith("Stories/"):
                        story = el.attrib["Self"]
                        require(story not in stories, f"duplicate story {story}")
                        stories.add(story)
                    elif el.tag == "TextFrame":
                        parents.add(el.attrib["ParentStory"])
                    elif el.tag == "Contents":
                        require(base64.b64decode("".join(el.text.split()), validate=True), f"empty image in {name}")
                        counts["contents"] += 1
                    elif el.tag == "Link":
                        uri = el.attrib["LinkResourceURI"]
                        leaf = unquote(uri.removeprefix("file:Links/"))
                        require(uri.startswith("file:Links/") and leaf not in ("", ".", "..")
                                and "/" not in leaf and "\\" not in leaf, uri)
                        if el.attrib["StoredState"] == "Embedded":
                            counts["embedded"] += 1
                        else:
                            require(el.attrib["StoredState"] == "Normal"
                                    and report["settings"]["images"] == "link", uri)
                            require((path.parent / "Links" / leaf).is_file(), uri)
                            links.add(leaf.casefold())
                    if el.get("AppliedConditions"):
                        applied.update(map(unquote, el.attrib["AppliedConditions"].split()))
                        counts["conditionedRuns"] += 1
                    if el.get("ParagraphDirection") == "RightToLeftDirection":
                        require(el.get("Composer") == "$ID/HL Single Optyca", f"missing RTL composer in {name}")
                        counts["rtlParagraphs"] += 1
                    el.clear()
    require(counts["pages"] == report["pages"] > 0, "page count")
    if report["name"].endswith(".ar"):
        require(counts["rtlParagraphs"] and "text.rtl" not in report["codes"], "Arabic paragraph direction")
    require(parents <= stories, f"missing stories {parents - stories}")
    require(counts["contents"] == counts["embedded"], "embedded picture count")
    require(len(links) == report["links"] and links == companions(path.parent / "Links"), "companion images")
    require(len(companions(path.parent / "Document fonts")) == report["fonts"], "companion fonts")
    require(applied <= visible.keys(), f"missing conditions {applied - visible.keys()}")
    if report["name"] in ("made-conditions.en", "made-conditions-teacher.en"):
        teacher = "teacher" in report["name"]
        if report["conditions"] == "all":
            require(visible == {"Condition/audience%3a student": not teacher, "Condition/audience%3a teacher": teacher}
                    and applied == visible.keys(), "wrong version visibility")
        else:
            require(not visible and not applied, "unexpected alternate versions")
    counts.update(stories=len(stories), links=len(links), fonts=report["fonts"])
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    totals = Counter()
    failures = []
    for folder in sorted(args.directory.iterdir()):
        if not folder.is_dir():
            continue
        try:
            report = json.loads((folder / "report.json").read_text())
            path = folder / "book.idml"
            require(report["name"] == folder.name and path.stat().st_size == report["length"], "file identity")
            totals.update(inspect(path, report))
        except (ValueError, KeyError, OSError, ET.ParseError) as error:
            failures.append([folder.name, str(error)])
    print(json.dumps({**totals, "failed": failures}))
    if failures or not totals["books"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
