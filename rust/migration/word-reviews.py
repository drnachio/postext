#!/usr/bin/env python3
"""Generate independent Office review operations, never editing an export
map, original package, source fixture or expected return value in place.
Use with word-return.mjs and its existing reference projection.
"""
import json
from copy import deepcopy
from pathlib import Path
import sys
import zipfile

src, dest = map(Path, sys.argv[1:])
dest.mkdir()
for design in ("semantic", "formatted"):
    (dest / design).mkdir()
cases = {r["id"]: r for r in map(json.loads, (src / "cases.ndjson").open())}
output = []


def replace(text, old, new):
    assert text.count(old) == 1, (old, text.count(old))
    return text.replace(old, new)


def example(label, name, changes, local=None, comment=False):
    for design in ("semantic", "formatted"):
        parent = f"{name}-{design}"
        rid = f"review-{label}-{design}"
        with zipfile.ZipFile(src / f"{parent}.docx") as package:
            parts = {p: package.read(p) for p in package.namelist()}
        xml = parts["word/document.xml"].decode()
        for old, new in changes:
            xml = replace(xml, old, new)
        parts["word/document.xml"] = xml.encode()
        if comment:
            ns = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            parts["word/comments.xml"] = (
                f'<w:comments xmlns:w="{ns}"><w:comment w:id="5" w:author="Ana">'
                '<w:p><w:r><w:t>More detail?</w:t></w:r></w:p></w:comment></w:comments>'
            ).encode()
            key = "word/_rels/document.xml.rels"
            ref = '<Relationship Id="reviewComment" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="comments.xml"/>'
            parts[key] = parts[key].replace(b"</Relationships>", ref.encode() + b"</Relationships>")
            key = "[Content_Types].xml"
            content = '<Override PartName="/word/comments.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"/>'
            parts[key] = parts[key].replace(b"</Types>", content.encode() + b"</Types>")
        chapters = deepcopy(cases[parent]["chapters"])
        if local:
            if local == "swap":
                chapters.reverse()
            elif local == "missing":
                chapters.pop()
            else:
                chapters[0]["markdown"] = replace(chapters[0]["markdown"], *local)
        output.append(dict(id=rid, chapters=chapters))
        with zipfile.ZipFile(dest / design / f"{rid}.docx", "x", compression=zipfile.ZIP_DEFLATED) as z:
            for path, data in parts.items():
                z.writestr(path, data)


def run(s, props=""):
    style = f"<w:rPr>{props}</w:rPr>" if props else ""
    return f'<w:r>{style}<w:t xml:space="preserve">{s}</w:t></w:r>'


prefix = ("# Dusk", "Preface 🦉.\n\n# Dusk")
for label, local in (("local", prefix), ("collision", ("small", "tiny")), ("same", ("small", "silver")),
                     ("suffix", ("garden", "meadow"))):
    example(label, "marks", [(">small<", ">silver<")], local)
example("two-changes", "marks", [(">small<", ">silver<"), (">Visit<", ">Read<")])
example("swap", "chapters", [("final page.", "last page.")], "swap")
example("missing", "chapters", [("final page.", "last page.")], "missing")
example("surrogate", "unicode", [("🦉", "🦊")])
example("combining", "unicode", [("Café", "thé")])
example("insert", "body", [("quiet room.", "very quiet room.")])
example("delete", "body", [("quiet room.", "room.")])
example("omit-bold", "marks", [(">small<", "><")])
example("pieces", "body", [(run("Another paragraph."), run("An") + run("other ") + run("paragraph."))])
example("break", "body", [(run("Another paragraph."), run("Another") + "<w:r><w:br/></w:r>" + run("paragraph."))])
example("paragraph", "body", [(run("Another paragraph."), run("Another") + "</w:p><w:p>" + run("paragraph."))])
example("punctuation", "body", [("quiet room.", "quiet room!")])
example("add-bold", "body", [(run("Another paragraph."), run("Another", "<w:b/>") + run(" paragraph."))])
example("add-italic", "body", [(run("Another paragraph."), run("Another ") + run("paragraph", "<w:i/>") + run("."))])
example("remove-bold", "marks", [("<w:b/><w:bCs/>", "")])
example("math", "formula", [(">2</m:t></m:r></m:sup>", ">3</m:t></m:r></m:sup>")])
example("math-format", "formula", [("<m:sSup><m:e><m:r>", '<m:sSup><m:e><m:r><m:rPr><m:sty m:val="i"/></m:rPr>')])
example("ref", "refs", [("chapter 1</w:t>", "chapter 8</w:t>")])
example("tracked", "body", [(run("Another paragraph."),
    '<w:del w:author="Ben" w:id="7"><w:r><w:delText>Another</w:delText></w:r></w:del>'
    '<w:ins w:author="Ben" w:id="8">' + run("The next") + "</w:ins>" + run(" paragraph."))])
example("comment", "body", [(run("Another paragraph."),
    '<w:commentRangeStart w:id="5"/>' + run("Another") + '<w:commentRangeEnd w:id="5"/>' + run(" paragraph."))],
    ("A quiet", "Before 🦉.\n\nA quiet"), comment=True)

for design in ("semantic", "formatted"):
    with (dest / design / "cases.ndjson").open("x", encoding="utf-8") as out:
        for row in output:
            if row["id"].endswith("-" + design):
                print(json.dumps(row, ensure_ascii=False), file=out)
