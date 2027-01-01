"""Replay the visible Word edits in #2741 with the CLI and the public package.

Usage: python3 word-passages.py POSTEXT NEW_DIRECTORY
Then pass NEW_DIRECTORY to word-review.mjs for the installed editor API.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from xml.dom import minidom
from zipfile import ZipFile

W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
POEM = "End words of the prose that follow the poem.\n"
BOX = ':::callout{type="note"}\nBoxed words alone.\n:::\n'
# Change only the returned main story. Keep all source maps, bookmarks
# outside the selection, note stories, styles and document properties.
CASES = [
    ("Beta paragraph.\n\n**Delta bold.**\n\n*Epsilon italic.*\n", [
        ("remove", ["Delta", "Epsilon"], "Beta paragraph.\n"),
    ]),
    ("## Named heading {#named}\n\nGamma paragraph.\n", [
        ("remove", ["Named"], "Gamma paragraph.\n"),
        ("empty", ["Named"], "Gamma paragraph.\n"),
    ]),
    (":::verse\nFirst line\nSecond line\n\nNew stanza\nIts end\n:::\n\n" + POEM, [
        ("remove", ["First", "Second"], ":::verse\nNew stanza\nIts end\n:::\n\n" + POEM),
        ("remove", ["New stanza", "Its end"], ":::verse\nFirst line\nSecond line\n:::\n\n" + POEM),
        ("remove", ["First", "Second", "New stanza", "Its end"], POEM),
    ]),
    (":::verse\n  Indented first[^n]\n  Indented second[^m]\nThird line\n:::\n", [
        ("remove", ["Indented first"], ":::verse\n  Indented second[^m]\nThird line\n:::\n"),
    ]),
    (BOX, [
        ("remove", ["Boxed"], ""),
        ("insert", [], BOX + "\nTyped.\n"),
    ]),
    ("Alpha **bold** and *slanted* close.\n", [
        ("runs", ["Alpha", "bold"], " and *slanted* close.\n"),
        ("runs", ["bold", "and", "slanted"], "Alpha  close.\n"),
        ("runs", ["bold", "and"], "Alpha *slanted* close.\n"),
    ]),
]


def revise(data, operation, words):
    doc = minidom.parseString(data)
    body, = doc.getElementsByTagNameNS(W, "body")
    if operation == "insert":
        paragraph = doc.createElementNS(W, "w:p")
        run = paragraph.appendChild(doc.createElementNS(W, "w:r"))
        run.appendChild(doc.createElementNS(W, "w:t")).appendChild(doc.createTextNode("Typed."))
        footer = next((e for e in body.childNodes if e.localName == "sectPr"), None)
        body.insertBefore(paragraph, footer)
    else:
        matched = []
        for paragraph in body.getElementsByTagNameNS(W, "p"):
            runs = paragraph.getElementsByTagNameNS(W, "t")
            if operation == "runs":
                for run in runs:
                    if run.firstChild and run.firstChild.data.strip() in words:
                        matched.append(run.firstChild.data.strip())
                        run.removeChild(run.firstChild)
                continue
            content = "".join(t.firstChild.data for t in runs if t.firstChild)
            for word in words:
                if word not in content:
                    continue
                matched.append(word)
                if operation == "empty":
                    for run in runs:
                        if run.firstChild:
                            run.removeChild(run.firstChild)
                else:
                    paragraph.parentNode.removeChild(paragraph)
        assert matched == words, (operation, matched, words)
    return doc.toxml(encoding="UTF-8", standalone=True)


def check(cli, out, book):
    out.mkdir()
    manifest = dict(id="project", version=2, configVersion=29, name="Optical", locale="en",
                    chapters=[dict(title="Test", file="chapter.md")], config={})
    (book / "preset.json").write_text(json.dumps(manifest), encoding="utf-8")
    src = book / "chapter.md"
    original = out / "source.docx"
    count = 0
    with (out / "cases.ndjson").open("x", encoding="utf-8") as records:
        for variant in ["semantic", "formatted"]:
            for index, (before, edits) in enumerate(CASES):
                src.write_bytes(before.encode())
                subprocess.run([cli, "docx", book, "-o", original, "--variant", variant],
                               check=True, env={**os.environ, "SOURCE_DATE_EPOCH": "0"})
                with ZipFile(original) as proof:
                    for n, (op, words, expected) in enumerate(edits):
                        key = f"{variant}-{index}-{n}"
                        dest = out / (key + ".docx")
                        with ZipFile(dest, "x") as changed:
                            for entry in proof.infolist():
                                data = proof.read(entry)
                                if entry.filename == "word/document.xml":
                                    data = revise(data, op, words)
                                changed.writestr(entry.filename, data, compress_type=entry.compress_type)
                        src.write_bytes(before.encode())
                        subprocess.run([cli, "import-docx", dest, book], check=True)
                        assert src.read_bytes() == expected.encode(), (key, src.read_bytes(), expected)
                        chapter = dict(id=src.name, title="Test", markdown=before)
                        record = dict(id=key, title="Optical", config={}, chapters=[chapter],
                                      expected=[dict(chapter, markdown=expected)])
                        print(json.dumps(record), file=records)
                        count += 1
                original.unlink()
    print(f"{count} Word revisions returned the expected source")


def session_files():
    """Make deterministic copies of an editor export for cross-host replay."""
    from base64 import b64encode
    from io import BytesIO
    import re
    from zipfile import ZipInfo

    with ZipFile(BytesIO(sys.stdin.buffer.read())) as proof:
        edited = {name: proof.read(name) for name in proof.namelist()}
    name = "word/document.xml"
    edited[name] = revise(edited[name], "remove", ["Delta", "Epsilon"])
    swapped = edited.copy()
    props = "docProps/custom.xml"
    swapped[props], count = re.subn(rb"ptx-[0-9a-f]{16}", b"ptx-1111000011110000", edited[props])
    assert count == 1 and swapped[props] != edited[props]
    lost = {k: v for k, v in edited.items() if not k.startswith("customXml/")}
    for name in ["[Content_Types].xml", "word/_rels/document.xml.rels"]:
        lost[name] = re.sub(rb"<(?:Override|Relationship)\b[^>]*/customXml/[^>]*/>", b"", edited[name])

    # Keep the export properties even when the editor strips every mark.
    unmarked = lost.copy()
    story = "word/document.xml"
    unmarked[story], count = re.subn(rb"<w:bookmark(?:Start|End)\b[^>]*/>", b"", lost[story])
    assert count and b"<w:bookmark" not in unmarked[story]

    def encode(files):
        buf = BytesIO()
        with ZipFile(buf, "w") as archive:
            for name, body in sorted(files.items()):
                # Fixed timestamp, attributes and stored bytes for a second machine.
                info = ZipInfo(name)
                info.create_system = 3
                archive.writestr(info, body)
        return b64encode(buf.getvalue()).decode("ascii")

    print(json.dumps({key: encode(value) for key, value in [
        ("returned", edited), ("swapped", swapped), ("lost", lost), ("unmarked", unmarked)
    ]}))


if __name__ == "__main__":
    if sys.argv[1:] == ["--session"]:
        session_files()
        sys.exit()
    with tempfile.TemporaryDirectory() as work:
        check(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(work))
