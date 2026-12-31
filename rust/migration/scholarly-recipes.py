#!/usr/bin/env python3
"""Check the nine Cookbook sources in #2793 with a built CLI and local DTDs."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[2]
RECIPES = ROOT / "apps/web/public/cookbook"
BOOKS = (
    "process-manual-mermaid-diagrams", "school-atlas-labelled-maps",
    "markdown-from-other-tools", "variable-font-axes", "course-notes-accessible-maths",
    "chapter-opener-bleed-band", "teacher-and-student-textbook",
    "glossary-definitions-in-margin", "asciidoc-callouts-port",
)
SCHEMAS = {
    "archiving": "JATS-archivearticle1-4-mathml3.dtd",
    "publishing": "JATS-journalpublishing1-4-mathml3.dtd",
    "bits": "BITS-book2-2.dtd",
}


def article(source, output, language, caption=False):
    """Supply the fixture journal in a temporary copy. Keep the book's numbering."""
    fixture = (ROOT / "packages/postext/src/jats/__fixtures__/article.md").read_text(encoding="utf-8")
    journal = "article:\n  journal:" + fixture.split("  journal:", 1)[1].split("  volume:", 1)[0]
    with ZipFile(source) as book, ZipFile(output, "x", ZIP_DEFLATED) as dest:
        metadata = json.loads(book.read("preset.json"))
        chapters = metadata["chapters"]
        if isinstance(chapters, dict):
            chapters = chapters[language]
        first = chapters[0]["file"]
        metadata["config"].setdefault("numbering", {})["scope"] = "chapter"
        for name in book.namelist():
            data = book.read(name)
            if name == "preset.json":
                data = json.dumps(metadata, ensure_ascii=False).encode()
            if name == first:
                text = data.decode("utf-8-sig")
                text = "---\n" + journal + (text[4:] if text.startswith("---\n") else "---\n\n" + text)
                if caption:
                    text, n = re.subn(r"(?m)^(::alt\[.*\])$", r"\1\n::caption[Atlas caption control.]", text, count=1)
                    assert n == 1
                data = text.encode()
            dest.writestr(name, data)


def content(body, key, language, version, kind):
    """Check editorial content independently of schema validity."""
    tag = (key, language, version, kind)
    text = " ".join("".join(body.itertext()).split())
    figures = body.findall(".//fig")
    if key == "process-manual-mermaid-diagrams":
        ids = {e.get("id") for e in figures}
        refs = body.findall(".//xref[@ref-type='fig']")
        assert len(figures) == 5 and len(refs) == 4 and all(e.get("rid") in ids for e in refs), tag
        assert all(e.findtext("preformat") and e.findtext("caption/p") for e in figures), tag
    elif key == "school-atlas-labelled-maps":
        assert len(figures) == 3 and all(e.findtext(".//alt-text") for e in figures), tag
    elif key == "markdown-from-other-tools":
        assert len(body.findall(".//table")) == 2 and len(body.findall(".//ext-link")) == 3, tag
    elif key == "variable-font-axes":
        assert len(body.findall(".//table")) == 1, tag
    elif key == "course-notes-accessible-maths":
        assert len(body.findall(".//{*}math")) == 61, tag
        assert not any(e.get("mathcolor") == "red" for e in body.iter()), tag
    elif key == "chapter-opener-bleed-band":
        assert [e.findtext("label").split()[-1] for e in figures] == ["3.1", "4.1"], tag
    elif key == "teacher-and-student-textbook":
        course, student, teacher = {
            "en": ("Science 6", "Student's book", "Teacher's edition"),
            "es": ("Ciencias 6", "Libro del alumno", "Edición del profesor"),
        }[language]
        assert course in text and "[course]" not in text and "[edition]" not in text, tag
        for label, name in [(student, "student"), (teacher, "teacher")]:
            assert (label in text) == (version == name), tag
    elif key == "glossary-definitions-in-margin":
        term = {"en": "minerals", "es": "minerales"}[language]
        assert body.findtext(".//italic") == term, tag
    elif key == "asciidoc-callouts-port":
        listing = body.findtext(".//code[@language='python']")
        assert listing and "\\<1>" not in listing and "\\<2>" not in listing, tag
        if kind != "bits":
            assert "<1>" in listing and "<2>" in listing, tag
    else:
        raise AssertionError(tag)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", type=Path)
    parser.add_argument("dtds", type=Path)
    parser.add_argument("--installed", type=Path, help="also check a directory with the installed postext package")
    args = parser.parse_args()
    command = args.command.resolve(strict=True)
    dtds = {p.name: p.resolve() for p in args.dtds.rglob("*.dtd") if "__MACOSX" not in p.parts}
    counts = Counter()
    sources, expected = [], []

    def export(source, kind, expect_missing=False):
        with TemporaryDirectory() as work:
            writer = ["bits"] if kind == "bits" else ["jats", "--tag-set", kind]
            variant = ["--variant", version] if version else []
            run = subprocess.run([command, *writer, source, "-o", "out.xml", *variant],
                                 cwd=work, env={**os.environ, "PATH": ""}, capture_output=True)
            if run.returncode:
                raise RuntimeError(run.stderr.decode())
            xml = (Path(work) / "out.xml").read_bytes()
        result = subprocess.run(["xmllint", "--noout", "--nonet", "--dtdvalid", dtds[SCHEMAS[kind]], "-"],
                                input=xml, capture_output=True)
        if expect_missing:
            assert b"jats.missingIssn" in run.stderr, source
            errors = [line for line in result.stderr.splitlines() if b"validity error" in line]
            assert result.returncode and len(errors) == 1 and b"journal-meta" in errors[0], result.stderr
            counts["missing journal"] += 1
        elif result.returncode:
            raise RuntimeError(result.stderr.decode())
        else:
            counts[kind] += 1
        root = ET.fromstring(xml)
        body = root.find("book-body" if kind == "bits" else "body")
        content(body, key, language, version, kind)
        return body

    for key in BOOKS:
        files = sorted((RECIPES / key).glob("*/*.postext"))
        assert files, key
        for book in files:
            language = book.parent.name
            versions = ("teacher", "student") if key == "teacher-and-student-textbook" else (None,)
            for version in versions:
                bodies = {kind: export(book, kind, expect_missing=kind == "publishing") for kind in SCHEMAS}
                if args.installed:
                    sources.append(dict(file=str(book), locale=language, version=version))
                    expected.append({kind: ET.tostring(body) for kind, body in bodies.items()})
                original = bodies["publishing"]
                with TemporaryDirectory() as tmp:
                    copy = Path(tmp) / "journal.postext"
                    article(book, copy, language)
                    assert ET.tostring(original) == ET.tostring(export(copy, "publishing")), book
                    counts["identical bodies"] += 1
                    # The atlas has alt text but no caption in its manuscript.
                    if key == "school-atlas-labelled-maps" and language == "en":
                        control = Path(tmp) / "caption.postext"
                        article(book, control, language, caption=True)
                        for kind in SCHEMAS:
                            body = export(control, kind)
                            assert body.findtext(".//fig/caption/p") == "Atlas caption control.", kind
                            counts["caption"] += 1
    if args.installed:
        command = ["node", Path(__file__).with_suffix(".mjs"), args.installed.resolve(strict=True)]
        result = subprocess.run(command, input=json.dumps(sources).encode(), stdout=subprocess.PIPE, check=True)
        replies = [json.loads(line) for line in result.stdout.splitlines()]
        assert len(replies) == len(sources)
        for source, bodies, reply in zip(sources, expected, replies):
            for kind, body in bodies.items():
                root = ET.fromstring(reply[kind])
                actual = root.find("book-body" if kind == "bits" else "body")
                assert ET.tostring(actual) == body, (source, kind)
                counts["npm bodies"] += 1
    print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main()
