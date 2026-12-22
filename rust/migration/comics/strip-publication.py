"""Inspect caption order and text ownership in the exported strip PDFs."""
import argparse
from pathlib import Path
import re
import pymupdf as pdf
from audit import check


def inspect(path):
    for name in ("above", "below"):
        for profile in ("ua1", "ua2"):
            file = path / name / (profile + ".pdf")
            with pdf.open(file) as doc:
                def nodes(kind):
                    return [i for i in range(1, doc.xref_length()) if doc.xref_get_key(i, "S")[1] == kind]

                def children(obj):
                    k = doc.xref_get_key(obj, "K")[1]
                    return [int(i) for i in re.findall(r"(\d+) 0 R", k)]

                check(len(doc) == 1, file, "page count")
                section, = nodes("/Sect")
                caption, = nodes("/Caption")
                kids = children(section)
                check(len(kids) == 2 and kids[0 if name == "above" else -1] == caption, file, "caption order")
                check("/MCID" in doc.xref_get_key(caption, "K")[1], file, "no caption text")
                para = kids[-1 if name == "above" else 0]
                check(para in nodes("/P"), file, "balloon paragraph")
                speech, = children(para)
                check(doc.xref_get_key(speech, "ActualText") == ("string", "Morning!"), file, "logical speech")
                check("/MCID" in doc.xref_get_key(speech, "K")[1], file, "no balloon text")
                page = doc[0]
                text = page.get_text()
                for label in ("Before.", "After.", "Morning!", "On the way."):
                    check(text.count(label) == 1, file, label)
                spoken, = page.search_for("Morning!")
                title, = page.search_for("On the way.")
                check((title.y0 < spoken.y0) == (name == "above"), file, "physical order")
                print(name, profile, "caption and speech order agree")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    inspect(parser.parse_args().folder)
