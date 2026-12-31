"""Exercise the actual shared library, without the command runner or a PATH."""

import io
import json
import os
import subprocess
import threading
import zipfile
from pathlib import Path

import pytest

from postext.session import Library, SessionError

ROOT = Path(__file__).resolve().parents[3]
BOOK = ROOT / "docs/examples/open-bundle/lantern.postext"
FONT = ROOT / "packages/postext-cli/fonts/EBGaramond-400.ttf"


@pytest.fixture
def library(monkeypatch):
    path = os.environ.get("POSTEXT_SESSION_LIBRARY")
    if not path:
        pytest.skip("set POSTEXT_SESSION_LIBRARY to the compiled session library")

    def unexpected(*args, **kwargs):
        pytest.fail("the native binding attempted to start a subprocess")

    monkeypatch.setattr(subprocess, "Popen", unexpected)
    monkeypatch.setenv("PATH", "")
    return Library(path)


def test_archive_query_and_export_are_independent_of_the_session(library):
    with library.session() as s:
        assert s.open(BOOK.read_bytes())["chapters"] == 2
        assert s.compose()["pages"] == 2
        assert s.diagnostics() == []
        assert not s.preflight()["critical"]
        assert "contrast" in s.review()
        first = s.page(0, glyphs=True)["fragments"][0]["lines"][0]
        assert first["text"] == "Chapter 1 Dusk"
        assert len(first["glyphs"]) == first["glyphCount"] > 0
        assert "glyphs" not in s.page(0)["fragments"][0]["lines"][0]
        epub = s.export("epub")
        assert "epub" in s.capabilities()["formats"]
        assert s.export("svg", page=0).find(b"<svg") >= 0
    s.close()
    with pytest.raises(SessionError, match="closed"):
        s.compose()
    with zipfile.ZipFile(io.BytesIO(epub)) as package:
        assert package.testzip() is None
        assert package.read("mimetype") == b"application/epub+zip"


def test_edit_preview_hit_and_stale_request(library):
    with library.session() as s:
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("One word here.\n\nA naïve example with 🦉.", config={"layout": {"layoutType": "single"}})
        s.compose()
        edge = s.caret(0, 1)
        assert s.hit(0, *edge["start"])["target"]["kind"] == "text"
        assert s.preview(0, 0, 3, "Café")["preservesFlow"]
        assert s.revision == 0
        update = s.edit(0, 0, 3, "Café")
        assert update["reflow"] == "paragraph"
        assert update["after"]["end"] == {"utf8": 5, "utf16": 4}
        assert s.revision == 1
        with pytest.raises(SessionError) as error:
            s.edit(0, 0, 1, "x", revision=0)
        assert error.value.code == "stale-revision"
        assert s.request("source", chapter=0).startswith("Café".encode())
        assert s.edit(0, 0, 4, "Two", unit="utf16")["revision"] == 2


def test_bundle_media_option_allows_a_repaired_preset_after_failed_open(library):
    with library.session() as s:
        assert s.capabilities()["bundleMedia"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        spec = {
            "id": "p", "name": "Book", "version": 1, "locale": "en", "configVersion": 29,
            "markdown": "one.md", "resources": [{
                "id": "clip", "kind": "video", "typeId": "figure", "poster": "still.png", "caption": "Lamp.",
                "video": {"source": "file", "url": "https://example.org/movie.mp4"},
            }],
        }
        files = {"preset.json": json.dumps(spec).encode(), "one.md": b'Lamp.\n\n::resource{id="clip"}'}
        missing = dict(spec, resources=[{"id": "clip", "kind": "bitmap", "typeId": "figure", "file": "missing.png"}])
        with pytest.raises(SessionError) as error:
            s.open_project({**files, "preset.json": json.dumps(missing).encode()}, bundleMedia=True)
        assert error.value.code == "resource"
        s.open_project(files, bundleMedia=True)
        s.compose()
        assert [x["kind"] for x in s.media_notices()] == ["videoWithoutPoster"]
        assert s.capabilities()["videoArtwork"]
        sheet = s.page(0)
        index = next(i for i, f in enumerate(sheet["fragments"]) if f.get("object"))
        assert "video" not in sheet["fragments"][index]["object"]
        video = s.video(0, index)
        assert video["qr"]["text"] == video["link"] == "https://example.org/movie.mp4"
        assert video["mimeType"] == "video/mp4"
        assert video["playMark"]["shape"] == "circle"
        assert s.video(0, 0) is None
        with pytest.raises(SessionError) as error:
            s.video(0, 998)
        assert error.value.code == "invalid-position"
        s.edit(0, 0, 4, "Lights")
        with pytest.raises(SessionError) as error:
            s.video(0, index, revision=0)
        assert error.value.code == "stale-revision"


def test_directive_locations_are_revision_scoped(library):
    with library.session() as s:
        assert s.capabilities()["markupNotices"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("Luz\n\n:::zona\n::figure{x}")
        s.compose()
        initial = s.markup_notices()
        assert [x["kind"] for x in initial] == ["unknownDirective", "malformedEmbed"]
        assert [x["name"] for x in initial] == ["zona", "figure"]
        assert all(x["page"] == 0 for x in initial)
        s.edit(0, 0, 3, "Café 🦉")
        with pytest.raises(SessionError) as error:
            s.markup_notices(revision=0)
        assert error.value.code == "stale-revision"
        assert initial[0]["source"]["start"] == {"utf8": 5, "utf16": 5}
        assert s.markup_notices()[0]["source"]["start"] == {"utf8": 12, "utf16": 9}


def test_findings_of_the_text_and_the_settings(library):
    with library.session() as s:
        assert s.capabilities()["textNotices"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("Luz :span[mar]{style=ola} y :ref{id='isla'}.\n\n* * *\n\nSur.", config={"bodyText": {"stacks": "warm"}})
        s.compose()
        names = s.name_notices()
        assert [(x["kind"], x["name"]) for x in names] == [("unknownCharacterStyle", "ola"), ("unknownResourceId", "isla")]
        assert [x["kind"] for x in s.written_notices()] == ["sectionBreak"]
        assert s.line_notices() == s.contents_notices() == []
        assert "bodyText.stacks" in [x["path"] for x in s.setting_notices()]


def test_reserved_side_slot_and_warning_survive_an_edit(library):
    def pt(value):
        return {"value": value, "unit": "pt"}

    with library.session() as s:
        assert s.capabilities()["sideColumns"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("Marée.\n\nCape.", config={
            "page": {"width": pt(540), "height": pt(162), "dpi": 72,
                     "margins": {k: pt(20) for k in ("top", "bottom", "left", "right")}},
            "layout": {"layoutType": "oneAndHalf", "sideColumnRole": "floats",
                       "sideColumnSide": "left", "sideColumnPercent": "wide", "gutterWidth": pt(12)},
        })
        s.compose()
        for revision in range(2):
            if revision:
                s.edit(0, 0, 0, "New context.\n\n")
            main, side = s.page(0)["columns"]
            assert main["flow"] == [197, 20, 323, 122] and "reservedForFloats" not in main
            assert side["flow"] == [20, 20, 165, 122]
            assert side["reservedForFloats"] and side["used"] == 0 and not side["fragments"]
            i = next(i for i, d in enumerate(s.diagnostics()) if d["code"] == "sideColumnPercentClamped")
            assert s.diagnostic(i, revision=revision)["sideColumn"] == {
                "path": "layout.sideColumnPercent", "value": "wide", "used": "33",
            }


def test_column_groups_are_scoped_to_the_current_revision(library):
    attrs = "count=6 flow=zigzag"
    chapter = f"Marée.\n\n:::columns{{{attrs} rule}}\nA.\n\nB.\n\nC.\n\nD.\n\nE.\n\nF.\n:::\n\nAfter."
    with library.session() as s:
        assert s.capabilities()["columnGroups"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(chapter, config={"layout": {"layoutType": "single"}, "page": {
            "width": {"value": 240, "unit": "pt"},
            "margins": {side: {"value": 20, "unit": "pt"} for side in ("left", "right", "top", "bottom")},
        }})
        s.compose()
        initial, = s.fragment(0, 1)["callout"]["groups"]
        assert len(initial["columns"]) == 6 and len(initial["rules"]) == 5
        assert initial["source"]["start"] == {"utf16": 8, "utf8": 9}
        assert initial["source"]["end"]["utf16"] == chapter.rindex(":::") + 3
        unknown, narrow = s.column_notices()
        assert unknown["kind"] == "columnsFlowUnknown" and unknown["value"] == "zigzag"
        assert narrow["kind"] == "columnsTooNarrow" and narrow["columns"] == 6
        assert narrow["widthPx"] == initial["columns"][0]["bounds"][2]
        assert narrow["source"] == unknown["source"]
        assert narrow["source"]["end"]["utf16"] == chapter.index("}") + 1
        start = chapter.index(attrs)
        s.edit(0, start, start + len(attrs), "count=2 flow=snake", unit="utf16")
        with pytest.raises(SessionError) as error:
            s.column_notices(revision=0)
        assert error.value.code == "stale-revision"
        assert s.column_notices() == []
        current, = s.fragment(0, 1)["callout"]["groups"]
        assert [c["children"] for c in current["columns"]] == [[2, 5], [5, 8]]


def test_content_and_callout_reports_in_an_edited_revision(library):
    case = json.loads((ROOT / "rust/migration/openers/callout-warning.json").read_text(encoding="utf-8"))
    with library.session() as s:
        assert s.capabilities()["contentNotices"]
        assert s.capabilities()["calloutOverflow"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(case["markdown"], config=case["config"], locale="en")
        s.compose()
        initial, = s.content_notices()
        assert initial["resourceId"] == "gfm-table-f8ff80642b"
        assert initial["kind"] == "gfmConverted" and initial["construct"] == "table"
        assert initial["source"]["start"]["utf16"] == case["markdown"].index("| East")
        overflow, = s.diagnostics()
        assert overflow["code"] == "calloutOverflow"
        assert (overflow["page"], overflow["columnIndex"], overflow["overflowPx"]) == (1, 0, 4)
        assert s.diagnostic(0) == dict(overflow, line=None)
        assert s.preflight(include_content=True)["content"] == [overflow]
        at = case["markdown"].index("Three.")
        s.edit(0, at, at, case["insert"], unit="utf16")
        with pytest.raises(SessionError) as error:
            s.content_notices(revision=0)
        assert error.value.code == "stale-revision"
        new, = s.content_notices()
        assert new["source"]["start"]["utf16"] == initial["source"]["start"]["utf16"] + len(case["insert"])
        assert not s.diagnostics()


def test_media_first_use_survives_an_edit_and_rejects_stale_queries(library):
    with library.session() as s:
        assert s.capabilities()["mediaNotices"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        preset = {
            "id": "media", "name": "Media", "version": 1, "locale": "es",
            "markdown": "body.md", "configVersion": 29,
            "resources": [{
                "id": "clip", "typeId": "figure", "kind": "video", "caption": "Luz.",
                "placement": {"position": "top"}, "video": {"source": "file"},
            }],
        }
        s.open_project({"preset.json": json.dumps(preset).encode(), "body.md": b"Luz :ref{id=clip}."})
        s.compose()
        initial = s.media_notices()
        assert [x["kind"] for x in initial] == ["videoWithoutPoster", "videoWithoutUrl"]
        assert all(x["resourceId"] == "clip" and x["page"] == 0 for x in initial)
        s.edit(0, 0, 3, "Café 🦉")
        with pytest.raises(SessionError) as error:
            s.media_notices(revision=0)
        assert error.value.code == "stale-revision"
        assert initial[0]["source"]["start"] == {"utf8": 4, "utf16": 4}
        assert s.media_notices()[0]["source"]["start"] == {"utf8": 11, "utf16": 8}


def test_virtual_project_and_worker_isolation(library):
    with library.session() as main:
        main.register_font(FONT.read_bytes(), family="EB Garamond")
        files = {
            "preset.json": b'{"version":2,"name":"X","id":"x","chapters":[{"file":"chapter.md","title":"Test"}]}',
            "chapter.md": b"Small example.",
        }
        assert main.open_project(files)["name"] == "X"
        results = []

        def compose_in_worker():
            try:
                main.compose()
            except SessionError as exc:
                results.append(exc.code)
            with library.session() as worker:
                worker.open(BOOK.read_bytes())
                results.append(worker.compose()["pages"])

        thread = threading.Thread(target=compose_in_worker)
        thread.start()
        thread.join()
        assert results == ["thread", 2]
        assert main.compose()["pages"] == 1


def test_retain_source_and_visual_fragments_across_calls(library):
    with library.session() as s:
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("Café run.", config={"layout": {"layoutType": "single"}})
        assert s.compose() == s.summary()
        assert s.source(0, 3, 5) == "é".encode()
        assert s.offset(0, 4, unit="utf16") == {"utf8": 5, "utf16": 4}
        assert s.block(0, 0)["locations"] == [[0, 0]]
        line = s.fragment(0, 0, glyphs=True)["lines"][0]
        assert s.line(0, 0, 0, glyphs=True) == line
        assert s.nearest(0, *line["origin"])["page"] == 0
        spans = [{"anchor": {"chapter": 0, "utf8": 0}, "focus": {"chapter": 0, "utf16": 4}}]
        assert s.select(spans, from_page=0, to_page=1)[0]["source"]["end"]["utf8"] == 5
        assert s.select(spans, to_page=0) == []
        assert s.companions() == []
        assert s.bundle().startswith(b"PK")


def test_scholarly_files_and_package_without_layout(library):
    with library.session() as s:
        s.open(BOOK.read_bytes())
        assert "bits" in s.capabilities()["manuscriptFormats"]
        xml = s.export("bits", scholarly={"assetDir": "media"})
        assert b'xlink:href="media/lantern.svg"' in xml
        info = s.companions()
        assert info[0]["name"] == "media/lantern.svg"
        svg = s.companion(0)
        assert info[0]["size"] == len(svg)
        with pytest.raises(SessionError):
            s.export("jats", scholarly={"profile": "unsupported"})
        assert s.companion(0) == svg
        data = s.export("jats", scholarly={"package": "meca", "packageName": "example"})
        with zipfile.ZipFile(io.BytesIO(data)) as package:
            assert package.read("content/lantern.svg") == svg
            assert b"content/example.xml" in package.read("manifest.xml")
        assert s.companions() == []
        assert any(d["code"] == "noArticleMetadata" for d in s.export_diagnostics())


def test_pdf_and_meca_are_returned_as_bytes_from_the_same_snapshot(library):
    with library.session() as s:
        if "pdf" not in s.capabilities()["formats"]:
            pytest.skip("This library was compiled without PDF")
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("A leaf.", config={"page": {"cutLines": True}})
        s.compose()
        page = s.page(0)
        assert page["trim"] != page["bleed"]
        assert len(page["cropMarks"]) == 8
        options = {"conformance": ["pdfa-2u", "pdfua-1"], "viewerActions": False}
        expected = s.export("pdf", pdf=options)
        assert expected.startswith(b"%PDF-1.7") and expected.endswith(b"%%EOF\n")
        meca = s.export("jats", pdf=options, scholarly={"package": "meca", "withPdf": True})
    with zipfile.ZipFile(io.BytesIO(meca)) as package:
        assert package.testzip() is None
        [pdf] = [n for n in package.namelist() if n.endswith(".pdf")]
        assert package.read(pdf) == expected


def test_word_review_and_distribution_copies(library):
    with library.session() as s:
        formats = s.capabilities()["manuscriptFormats"]
        assert {"docx", "docx-semantic"}.issubset(formats)
        assert "docx-facsimile" not in formats
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("One leaf.")
        before = s.export("docx", word={"exportId": "review-A"})
        with pytest.raises(SessionError):
            s.export("docx-facsimile")
        with pytest.raises(SessionError):
            s.export("docx", word={"includeSouce": False})
        s.compose()
        assert s.export("docx", word={"exportId": "review-A"}) == before
        for design in ("docx", "docx-semantic", "docx-facsimile"):
            with zipfile.ZipFile(io.BytesIO(s.export(design))) as review:
                assert "customXml/item1.xml" in review.namelist()
                assert "docProps/custom.xml" in review.namelist()
            clean = s.export(design, word={"includeSource": False})
            with zipfile.ZipFile(io.BytesIO(clean)) as package:
                assert "docProps/custom.xml" not in package.namelist()
                assert not any(n.startswith("customXml/") for n in package.namelist())
                assert b"leaf" in package.read("word/document.xml")


def test_retained_math_in_a_paragraph_and_in_a_table_projection(library):
    with library.session() as s:
        src = "Été $x^2 + 1$ ici.\n\n| Item | Cost |\n| :--- | ---: |\n| Tea | 12 |"
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(src, config={"layout": {"layoutType": "single"}})
        s.compose()
        page = s.page(0, glyphs=True)
        line = page["fragments"][0]["lines"][0]
        run = next(i for i, r in enumerate(line["runs"]) if "equation" in r)
        eq = s.equation(0, 0, 0, run, revision=page["revision"])
        assert eq["source"]["start"] == {"utf8": 6, "utf16": 4}
        assert eq["tex"] == "x^2 + 1" and "<msup>" in eq["mathml"]
        assert "mathml" not in line["runs"][run]["equation"]
        cell = page["fragments"][1]["object"]["cells"][3]
        assert cell["sourceColumn"] == 1 and cell["alignment"] == "right"
        at = src.encode().index(b"1$")
        assert s.preview(0, at, at + 1, "2")["preservesFlow"]
        assert s.edit(0, at, at + 1, "2")["reflow"] == "paragraph"
        with pytest.raises(SessionError) as error:
            s.equation(0, 0, 0, run, revision=page["revision"])
        assert error.value.code == "stale-revision"
        assert s.equation(0, 0, 0, run)["tex"] == "x^2 + 2"

def test_document_tree_holds_every_page(library):
    with library.session() as s:
        assert s.capabilities()["documentTree"] is True
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("One paragraph.\n\n:::pagebreak\n\nAnother one.")
        s.compose()
        tree = s.document_tree()
        assert tree.startswith(b"PVDT")
        assert len(s.page_tree(1)) < len(tree)
        with pytest.raises(SessionError):
            s.page_tree(2)
        assert s.tree_changes() == tree
        since = s.revision
        s.edit(0, 0, 3, "This")
        assert len(s.tree_changes(since)) < len(tree)
        s.close_document()
        s.open("A second document.")
        s.compose()
        assert len(s.document_tree()) < len(tree)


def test_compact_archive_survives_independent_edits_and_rejects_stale_handles(library):
    frozen = (ROOT / "rust/crates/layout/tests/data/edge.pvdt").read_bytes()
    with library.session() as s:
        assert s.capabilities()["compactVdt"] == 1
        info = s.open_compact(frozen)
        archive = info["archive"]
        assert info["pages"] == 1 and info["blocks"] == 2
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("A separate revision.")
        s.compose()
        s.edit(0, 0, 1, "The")
        page = s.compact_page(0, archive)
        block = s.compact_block(1, archive)
        field = s.compact_field("_wire", archive)
        for part in (page, block, field):
            assert part.startswith(b"PVDT") and len(part) < len(frozen)
        assert s.compact_info(archive) == info
        with pytest.raises(SessionError, match="checksum"):
            s.open_compact(frozen[:-1])
        assert s.compact_document(archive) == frozen
        new = s.open_compact(frozen)["archive"]
        with pytest.raises(SessionError) as error:
            s.close_compact(archive)
        assert error.value.code == "archive"
        assert s.compact_page(0, new) == page
        s.close_compact(new)
        with pytest.raises(SessionError):
            s.compact_info(new)
        assert s.summary()["revision"] == s.revision == 1
    assert b"__proto__" in field


def test_idml_requires_the_current_pages_and_separates_fonts(library):
    with library.session() as s:
        assert "idml" in s.capabilities()["formats"]
        assert "idml" not in s.capabilities()["manuscriptFormats"]
        face = FONT.read_bytes()
        s.register_font(face, family="EB Garamond", redistributable=True)
        s.open("A leaf.\n\nThe next leaf.")
        with pytest.raises(SessionError):
            s.export("idml")
        s.compose()
        standard = s.export("idml")
        assert not s.companions()
        with zipfile.ZipFile(io.BytesIO(standard)) as pkg:
            assert pkg.namelist()[0] == "mimetype"
            assert pkg.read("mimetype") == b"application/vnd.adobe.indesign-idml-package"
            assert b"Stories/" in pkg.read("designmap.xml")
        policy = {"lineBreaks": "reflow", "text": "frames", "spreads": "facing"}
        other = s.export("idml", idml=policy, embedFonts=True)
        assert other != standard
        assert s.companions()[0]["name"].startswith("Document fonts/")
        assert s.companion(0) == face
        with pytest.raises(SessionError):
            s.export("idml", idml={"images": "external"})
        assert s.companion(0) == face
        assert standard == s.export("idml")
        assert not s.companions()


def test_idml_members_and_editable_delivery_are_offline(library):
    fixtures = ROOT / "packages/postext-idml/src/__fixtures__"
    assets = ROOT / "packages/postext-idml/corpus/pictures"
    story = (fixtures / "corpus/book-flow.idml").read_bytes()
    blob = io.BytesIO()
    with zipfile.ZipFile(blob, "w") as archive:
        archive.writestr("Book/Title.idml", story)
        archive.writestr("Other.idml", (fixtures / "reference.idml").read_bytes())
        archive.writestr("Book/Links/lamp.png", (assets / "lamp.png").read_bytes())
    data = blob.getvalue()
    with library.session() as s:
        if not s.capabilities().get("idmlImport"):
            with pytest.raises(SessionError):
                s.open_idml(story)
            return
        assert s.idml_members(data)["documents"] == ["Other.idml", "Book/Title.idml"]
        s.register_font(FONT.read_bytes(), family="Georgia")
        with pytest.raises(SessionError, match="document"):
            s.open_idml(data, files={"links/sea.png": (assets / "sea.png").read_bytes()})
        info = s.open_idml(data, document="Book/Title.idml", layout="flow")
        assert info["chapters"] == 6
        assert info["idml"]["package"]["links"] == ["lamp.png"]
        assert info["idml"]["missingLinks"] == []
        assert s.compose()["pages"] > 0
        with zipfile.ZipFile(io.BytesIO(s.bundle())) as result:
            assert result.read("resources/sea.png") == (assets / "sea.png").read_bytes()
            assert result.read("resources/lamp.png") == (assets / "lamp.png").read_bytes()


def test_module_coordinates_are_available_in_the_current_revision(library):
    settings = {
        "pageTemplates": [
            {"id": "p", "groups": [{"name": "cards", "kind": "stack", "modules": True}]},
            {"id": "card", "role": "module", "frames": [{"name": "body"}]},
        ],
        "header": {"elements": []}, "footer": {"elements": []},
        "bodyText": {"fontFamily": "EB Garamond"},
    }
    source = (
        '::::page{template=p}\n:::module{template=card name="tree" tab="Ash 🌲"}\n'
        ':::frame{slot=body}\nRiver.\n:::\n:::\n::::'
    )
    with library.session() as s:
        assert s.capabilities()["composedModules"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(source, config=settings)
        assert s.compose()["pages"] == 1
        tree = s.module(0, "tree", revision=0)
        assert tree == s.page(0)["composed"]["modules"][0]
        assert s.module(0, "missing") is None
        assert tree["rect"][2] > 0
        span = tree["attrSources"]["tab"]
        s.edit(0, span["start"]["utf8"], span["end"]["utf8"], "Lime")
        with pytest.raises(SessionError) as error:
            s.module(0, "tree", revision=0)
        assert error.value.code == "stale-revision"
        assert s.module(0, "tree")["attrs"]["tab"] == "Lime"
        assert tree["attrs"]["tab"] == "Ash 🌲"


def test_contents_fragment_follows_the_original_heading_after_an_edit(library):
    source = ':::toc{levels="1,2"}\n\n:::pagebreak\n\n# Dawn\n\n## Café'
    with library.session() as s:
        assert s.capabilities()["contentsEntries"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(source, config={"layout": {"layoutType": "single"}})
        s.compose()
        row = s.fragment(0, 1, glyphs=True)
        assert row == s.page(0, glyphs=True)["fragments"][1]
        entry = row["contents"]
        assert entry["title"] == "Café"
        assert entry["source"] == s.block(*entry["target"])["source"]
        dest = entry["destination"]
        assert s.fragment(dest["page"], dest["fragment"])["block"] == entry["target"]
        assert any(r.get("leader") for r in row["lines"][0]["runs"])
        s.edit(0, source.index("Café"), len(source.encode()), "Bank")
        changed = s.fragment(0, 1)
        assert changed["contents"]["title"] == "Bank"
        assert "glyphs" not in changed["lines"][0]
        assert entry["title"] == "Café"


def test_frame_lettering_returns_authored_text_and_design_defaults(library):
    settings = {
        "pageTemplates": [{"id": "p", "frames": [{"name": "body", "style": "box"}]}],
        "calloutStyles": [{"id": "box", "title": "Forest", "label": {"position": "top-left"}}],
        "header": {"elements": []}, "footer": {"elements": []},
        "bodyText": {"fontFamily": "EB Garamond"},
    }
    source = '::::page{template=p}\n:::frame{slot=body label="Été 🏞"}\nWater.\n:::\n::::'
    with library.session() as s:
        assert s.capabilities()["frameText"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(source, config=settings)
        assert s.compose()["pages"] == 1
        panel = s.page(0)["composed"]["frames"][0]["panel"]
        for field, line in [("title", panel["title"][0]), ("label", panel["label"])]:
            x = line["origin"][0] + line["advance"] / 2
            y = line["origin"][1] + line["bounds"][3] / 2
            hit = s.frame_text_at(0, "body", x, y, revision=0)
            assert hit["field"] == field and hit["line"] == 0
            assert s.frame_text_at(0, "missing", x, y) is None
            if field == "title":
                assert hit["source"] is None
            else:
                start, end = hit["source"]["start"], hit["source"]["end"]
                assert source.encode()[start["utf8"]:end["utf8"]].decode() == "Été 🏞"
                assert end["utf16"] - start["utf16"] == 6
                s.edit(0, start["utf8"], end["utf8"], "Lake")
                with pytest.raises(SessionError) as error:
                    s.frame_text_at(0, "body", x, y, revision=0)
                assert error.value.code == "stale-revision"
        assert s.frame_text_at(0, "body", 0, 0) is None
        assert s.page(0)["composed"]["frames"][0]["panel"]["label"]["text"] == "Lake"


@pytest.mark.parametrize(("mode", "face"), [("nearest", 0), ("css", 1)])
def test_requested_weight_and_physical_face_survive_edits(library, mode, face):
    config = {
        "bodyText": {"fontFamily": "Text", "fontWeight": 600},
        "header": {"elements": []}, "footer": {"elements": []},
    }
    with library.session() as s:
        assert s.capabilities()["fontMatching"]
        s.register_font(FONT.read_bytes(), family="Text", weight=500)
        s.register_font((FONT.parent / "EBGaramond-700.ttf").read_bytes(), family="Text", weight=700)
        with pytest.raises(SessionError) as error:
            s.open("Body.", config=config, fontMatching="invalid")
        assert error.value.code == "configuration"
        s.open("Body.", config=config, fontMatching=mode)
        s.compose()
        for revision in range(2):
            if revision:
                s.edit(0, 0, 1, "S", revision=0)
            runs = s.page(0, glyphs=True)["fragments"][0]["lines"][0]["runs"]
            assert runs and all(r["weight"] == 600 and r["font"] == face for r in runs)


def test_letter_and_hanging_punctuation_keep_their_own_source(library):
    source = ":::paragraphs{style=first}\n“Été enfin. The light came through the window.\n:::\n\nPlain."
    settings = {
        "bodyText": {"fontFamily": "EB Garamond"},
        "paragraphStyles": [{"id": "first", "dropCap": {"lines": 2, "punctuation": "hang"}}],
        "header": {"elements": []}, "footer": {"elements": []},
    }
    with library.session() as s:
        assert s.capabilities()["paragraphOpenings"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        with pytest.raises(SessionError) as error:
            s.open(source, config=settings, fontFallback="invalid")
        assert error.value.code == "configuration"
        s.open(source, config=settings, fontFallback="declared")
        s.compose()
        fragments = s.page(0)["fragments"]
        i = next(i for i, f in enumerate(fragments) if "opening" in f)
        before = s.opening(0, i, revision=0)
        assert before == fragments[i]["opening"] == s.fragment(0, i)["opening"]
        assert s.opening(0, len(fragments) - 1) is None
        cap = before["initial"]
        lines = fragments[i]["lines"]
        assert lines[cap["letter"]]["text"] == "É"
        assert lines[cap["hanging"]]["text"] == "“"
        span = lines[cap["letter"]]["source"]
        start, end = span["start"]["utf8"], span["end"]["utf8"]
        assert source.encode()[start:end].decode() == "É"
        edit = s.preview(0, start, end, "W")["opening"]["initial"]
        assert edit["letter"]["text"] == "W" and edit["hanging"]["text"] == "“"
        assert edit["source"] is None and s.opening(0, i) == before
        s.edit(0, start, end, "W")
        assert s.opening(0, i, revision=1)["initial"]["word"] == "“Wté"
        with pytest.raises(SessionError) as error:
            s.opening(0, i, revision=0)
        assert error.value.code == "stale-revision"


def test_retained_tab_stops_share_the_detail_and_edit_contract(library):
    source = "Café :tab{at=12em leader=.} 5\n\nPlain."
    settings = {
        "bodyText": {"fontFamily": "EB Garamond", "fontSize": {"value": 16, "unit": "px"}},
        "header": {"elements": []}, "footer": {"elements": []},
    }
    with library.session() as s:
        assert s.capabilities()["tabStops"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(source, config=settings)
        s.compose()
        before = s.tabs(0, 0, 0, revision=0)
        assert before == s.line(0, 0, 0, glyphs=True)["tabs"]
        assert "tabs" not in s.line(0, 0, 0)
        assert s.tabs(0, 1, 0) == []
        assert before[0]["leader"]["kind"] == "text"
        span = before[0]["source"]
        a, b = span["start"]["utf8"], span["end"]["utf8"]
        assert source.encode()[a:b].decode() == ":tab{at=12em leader=.}"
        assert span["start"]["utf16"] == a - 1
        new = ":tab{at=165px align=end leader=rule}"
        preview = s.preview(0, a, b, new)["lines"][0]["tabs"][0]
        assert preview["source"] is None and preview["leader"]["kind"] == "rule"
        assert s.tabs(0, 0, 0) == before
        s.edit(0, a, b, new)
        after = s.tabs(0, 0, 0)[0]
        assert after["at"] == 165 and after["source"]["end"]["utf8"] == a + len(new)
        assert {**after, "source": None} == preview
        with pytest.raises(SessionError) as error:
            s.tabs(0, 0, 0, revision=0)
        assert error.value.code == "stale-revision"
        with pytest.raises(SessionError) as error:
            s.tabs(0, 0, 999)
        assert error.value.code == "invalid-position"


@pytest.mark.parametrize("writing", ["horizontal-tb", "vertical-rl", "vertical-lr"])
def test_query_positions_of_a_reading_and_change_its_pronunciation(library, writing):
    source = "私の{先生|せん|せい}は本を見た。\n\n本。"
    book = json.loads((ROOT / "rust/migration/reading-book.json").read_text(encoding="utf-8"))
    settings = book["config"]
    settings["layout"]["writingMode"] = writing
    face = ROOT / "packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf"
    with library.session() as s:
        assert s.capabilities()["rubyReadings"]
        s.register_font(face.read_bytes(), family="Noto Serif JP")
        s.open(source, config=settings, locale="ja")
        s.compose()
        before = s.readings(0, 0, 0, revision=0)
        assert before == s.line(0, 0, 0, glyphs=True)["readings"]
        assert "readings" not in s.line(0, 0, 0)
        assert s.readings(0, 1, 0) == []
        assert [r["text"] for r in before] == ["せん", "せい"]
        assert before[0]["base"] == [2, 3]
        span = before[0]["source"]
        assert span["start"] == {"utf8": 7, "utf16": 3}
        assert source.encode()[7:span["end"]["utf8"]].decode() == "先"
        a = source.encode().index("せん".encode())
        b = a + len("せん".encode())
        trial = s.preview(0, a, b, "せ")["lines"][0]["readings"][0]
        assert trial["source"] is None and trial["text"] == "せ"
        assert s.readings(0, 0, 0) == before
        assert s.edit(0, a, b, "せ")["reflow"] == "paragraph"
        after = s.readings(0, 0, 0)
        assert {**after[0], "source": None} == trial
        assert after[1] == before[1]
        with pytest.raises(SessionError) as error:
            s.readings(0, 0, 0, revision=0)
        assert error.value.code == "stale-revision"
        with pytest.raises(SessionError) as error:
            s.readings(0, 0, 999)
        assert error.value.code == "invalid-position"


def test_a_word_finding_belongs_to_a_revision_and_is_separate_from_press_checks(library):
    case = json.loads((ROOT / "rust/migration/composed/word-cost.json").read_text())
    with library.session() as s:
        assert s.capabilities()["wordDivisions"]
        for weight in [400, 700]:
            s.register_font(FONT.with_name(f"EBGaramond-{weight}.ttf").read_bytes(),
                            family="EB Garamond", weight=weight)
        s.open(case["markdown"], config=case["config"], locale="en")
        assert s.compose()["diagnostics"] == 1
        first = s.diagnostic(0)
        assert first["line"] == {"page": 0, "fragment": 0, "line": 1}
        assert s.line(**first["line"])["wordDivided"] == "character"
        assert first["source"]["start"]["utf16"] == 7
        assert s.diagnostic(1) is None
        assert s.capabilities()["caretAt"]
        x, y = s.line(**first["line"])["origin"]
        assert s.caret_at(0, x + 1, y + 1)["offset"]["utf16"] == 7
        assert s.caret_at(0, 0, 0) is None
        trial = s.preview(0, 7, 13, "CLIMATE")
        assert trial["preservesFlow"]
        assert trial["lines"][1]["wordDivided"] == "syllable"
        assert s.diagnostic(0) == first
        change = s.edit(0, 7, 13, "CLIMATE")
        assert change["reflow"] == "paragraph"
        assert change["diagnostics"] == 2
        with pytest.raises(SessionError) as error:
            s.diagnostic(0, revision=0)
        assert error.value.code == "stale-revision"
        with pytest.raises(SessionError) as error:
            s.caret_at(0, x + 1, y + 1, revision=0)
        assert error.value.code == "stale-revision"
        assert s.diagnostic(0)["severity"] == "info"
        assert s.diagnostic(1)["severity"] == "warning"
        assert s.diagnostic(2) is None
        report = s.preflight(include_content=True)
        assert report.pop("content") == s.diagnostics()
        assert report == s.preflight()


def test_key_review_is_read_only_before_and_after_admission(library):
    case = {"diagrams": {"fontFamily": "Roman"}, "bodyText": {"fontSzie": 17, "undefinedKey": 1}}
    expected = [
        {"path": "diagrams.fontFamily", "key": "fontFamily", "suggestion": "font.family"},
        {"path": "bodyText.fontSzie", "key": "fontSzie", "suggestion": "fontSize"},
        {"path": "bodyText.undefinedKey", "key": "undefinedKey", "suggestion": None},
    ]
    with library.session() as s:
        assert s.capabilities()["unknownConfigKeys"]
        assert s.unknown_config_keys(case) == expected
        with pytest.raises(SessionError):
            s.unknown_config_keys()
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("Sample.", config=case)
        assert s.unknown_config_keys() == expected
        assert s.unknown_config_keys({}) == []
        assert s.compose()["diagnostics"] == len(expected)
        before = s.diagnostics()
        assert all(w["code"] == "unknownConfigKey" for w in before)
        s.edit(0, 0, 1, "s")
        assert s.unknown_config_keys() == expected
        assert s.preflight(include_content=True)["content"] == before


def test_section_designs_are_optional_and_current_after_a_source_edit(library):
    def element(text):
        return {
            "kind": "text", "id": text, "content": text,
            "fontFamily": "EB Garamond", "overflow": "wrap",
            "placement": {"anchor": {"to": "page", "edge": "top-left"}},
        }

    title, paragraph = "OCEAN", "Water makes a long journey"
    config = {"headingStyles": [{
        "id": "blue", "hidden": True, "header": {"elements": [element(title), element(paragraph)]},
    }]}
    with library.session() as s:
        assert s.capabilities()["pageDesigns"] and s.capabilities()["contentInConfig"]
        candidates = s.content_in_config(config)
        assert [f["ownerId"] for f in candidates] == ["blue"]
        assert s.content_in_config(config, metadata={"title": paragraph}) == []
        with pytest.raises(ValueError):
            s.content_in_config(metadata={})
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("# Ocean {style=blue}", config=config)
        s.compose()
        assert s.content_in_config() == candidates
        page = s.page(0, designs=True)
        design = page.pop("design")
        assert page == s.page(0)
        assert design == s.page_design(0)
        assert design["role"] == "opener"
        assert design["section"]["style"] == "blue"
        assert design["hidden"][0]["title"] == "Ocean"
        assert [r["content"]["text"] for r in design["running"] if r["content"]] == [title, paragraph]
        s.edit(0, 2, 7, "Rain")
        with pytest.raises(SessionError) as error:
            s.page_design(0, revision=0)
        assert error.value.code == "stale-revision"
        assert s.page_design(0)["hidden"][0]["title"] == "Rain"
        assert not any(r["content"] for r in s.page_design(0)["running"])


@pytest.mark.parametrize("writing", ["vertical-rl", "vertical-lr"])
def test_predicted_glyphs_stay_local_until_commit(library, writing):
    source = "本の！？本12本"
    settings = json.loads((ROOT / "rust/migration/reading-book.json").read_text(encoding="utf-8"))["config"]
    settings["layout"]["writingMode"] = writing
    face = ROOT / "packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf"
    with library.session() as s:
        assert s.capabilities()["previewGlyphs"]
        s.register_font(face.read_bytes(), family="Noto Serif JP")
        s.open(source, config=settings, locale="ja")
        s.compose()
        before = s.line(0, 0, 0, glyphs=True)
        light = s.preview(0, 6, 12, "？！")
        assert "runs" not in light["lines"][0]
        trial = s.preview(0, 2, 4, "？！", unit="utf16", glyphs=True)["lines"][0]
        assert [r["glyphs"] for r in trial["runs"] if r.get("combined")] == [[2, 4], [5, 7]]
        assert trial["writing"] == writing
        assert trial["alphabeticBaseline"] == pytest.approx(47.68)
        assert s.revision == 0 and s.line(0, 0, 0, glyphs=True) == before
        with pytest.raises(SessionError) as error:
            s.preview(0, 7, 12, "？！", glyphs=True)
        assert error.value.code == "invalid-position"
        assert s.edit(0, 6, 12, "？！")["reflow"] == "paragraph"
        after = s.line(0, 0, 0, glyphs=True)
        assert after["alphabeticBaseline"] - after["origin"][0] == pytest.approx(trial["alphabeticBaseline"])
        assert after["runs"] == trial["runs"] and after["glyphs"] == trial["glyphs"]
        with pytest.raises(SessionError) as error:
            s.preview(0, 6, 12, "！？", glyphs=True, revision=0)
        assert error.value.code == "stale-revision"


def test_predicted_and_committed_inline_targets_are_revision_local(library):
    source = "Café [prices](https://example.org/cafe) :chip[52.5]{field=price}."
    settings = {
        "bodyText": {"fontFamily": "EB Garamond"},
        "header": {"elements": []}, "footer": {"elements": []},
        "chipStyles": [{"id": "amount", "minWidth": {"value": 55, "unit": "pt"}}],
    }
    with library.session() as s:
        assert s.capabilities()["runLinks"] and s.capabilities()["accessibleObjects"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(source, config=settings)
        s.compose()
        old = s.line(0, 0, 0, glyphs=True)
        a = source.encode().index(b"/cafe")
        trial = s.preview(0, a, a + 5, "/coffee", glyphs=True)["lines"][0]
        assert [r["href"] for r in old["runs"] if "href" in r] == ["https://example.org/cafe"]
        assert [r["href"] for r in trial["runs"] if "href" in r] == ["https://example.org/coffee"]
        assert s.line(0, 0, 0, glyphs=True) == old
        assert s.edit(0, a, a + 5, "/coffee")["reflow"] == "paragraph"
        assert b"https://example.org/coffee" in s.export("html-flow", embedFonts=False)
        a = source.replace("/cafe", "/coffee").encode().index(b"52.5")
        preview = s.preview(0, a, a + 4, "107.50", glyphs=True)
        chip = next(r["chip"] for r in preview["lines"][0]["runs"] if "chip" in r)
        assert chip["field"] == "price" and chip["label"]["text"] == "107.50"
        assert chip["accessibleName"] == "107.50"
        assert old["accessibleText"] == "Café prices 52.5."
        assert preview["lines"][0]["accessibleText"] == "Café prices 107.50."
        assert "accessibleText" not in s.line(0, 0, 0)
        assert s.edit(0, a, a + 4, "107.50")["statistics"]["parsedBlocks"] == 1
        assert b"107.50" in s.export("html-flow", embedFonts=False)


def test_lookup_named_fragment_and_label(library):
    with library.session() as s:
        assert s.capabilities()["referencePlacement"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("Before.\n\n:::pagebreak\n\nThe [dock]{#port}.", config={"layout": {"layoutType": "single"}})
        s.compose()
        assert s.target("missing", placement=True) is None
        logical = s.target("port")
        assert logical["title"] == "dock"
        assert "location" not in logical
        assert s.target("#sec:port", placement=True) == {
            **logical, "location": [1, 0], "pageLabel": s.page(1)["label"]
        }


def test_callout_title_and_label_survive_a_revision_as_separate_lines(library):
    case = json.loads((ROOT / "rust/migration/openers/word-tabs.json").read_text(encoding="utf-8"))["both"]
    source = case["markdown"]
    start = len(source[:source.index("Plan A")].encode())
    with library.session() as s:
        assert s.capabilities()["calloutFields"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open(source, config=case["config"])
        assert s.compose()["pages"] == 1
        frame = s.fragment(0, 1)
        assert not frame["lines"]
        box = frame["callout"]
        assert box["title"] == "The coast" and box["header"][0]["role"] == "generated"
        assert box["titleField"]["direct"]
        title = s.line(0, 1, box["titleField"]["firstLine"])
        assert title["role"] == "calloutTitle" and title["source"] == box["titleField"]["source"]
        idx = box["label"]["line"]
        assert idx == 1 and s.tabs(0, 1, idx) == [] and s.readings(0, 1, idx) == []
        label = s.line(0, 1, idx)
        assert label == box["label"]["placed"]
        assert s.caret(0, start)["line"] == idx
        hit = s.hit(0, label["origin"][0] + label["advance"] / 2, label["baseline"] - 1)
        assert hit["target"]["caret"]["line"] == idx
        assert hit["source"]["start"]["utf8"] == start
        ranges = [{"anchor": {"chapter": 0, "utf8": start}, "focus": {"chapter": 0, "utf8": start + 6}}]
        cells = s.select(ranges, from_page=0, to_page=1)
        assert cells and all(c["fragment"] == 1 and c["line"] == idx for c in cells)
        s.edit(0, start, start + 6, "Carte 🦉")
        assert s.source(0) == source.replace("Plan A", "Carte 🦉").encode()
        assert s.line(0, 1, 0) == title
        assert s.line(0, 1, idx)["text"] == "Carte 🦉"
        assert label["text"] == "Plan A"


def test_print_findings_keep_the_placed_revision_and_printed_numbers(library):
    with library.session() as s:
        assert s.capabilities()["printChecks"]
        s.register_font(FONT.read_bytes(), family="EB Garamond")
        s.open("Árbol and **bold**.\n\n:::pagebreak\n\nLast.", config={
            "page": {"margins": {"top": {"value": 2, "unit": "mm"}}},
            "print": {"preflight": {"minOfficeMargin": {"value": 8, "unit": "mm"}}},
            "layout": {"layoutType": "single"},
        })
        assert s.compose()["pages"] == 2
        start = {"pageIndexOffset": 9, "pageNumbering": {"startAt": 12}}
        placed = s.request("placeInBook", start=start, revision=s.revision)
        assert s.revision == placed["revision"] == 1
        assert s.page_tree(0)
        office = s.print_checks("office")
        assert office["pageIndexOffset"] == 9
        assert office["pageNumbers"] == [12, 13]
        assert [i["pageIndex"] for i in office["issues"]] == [9, 10]
        assert all(i["kind"] == "officeMargin" for i in office["issues"])
        with pytest.raises(SessionError, match="profileFile"):
            s.print_checks("office", profile_file="input.icc")
        assert s.print_checks("office") == office
        restored = s.place_in_book()
        assert s.revision == restored["revision"] == 2
        assert s.print_checks("press")["pageNumbers"] == [1, 2]


def test_multiversion_html_uses_the_retained_snapshots(library):
    with library.session() as s:
        assert s.capabilities()["htmlVersions"]
        s.register_font(FONT.read_bytes(), family="EB Garamond", redistributable=True)
        s.open(":::when{paper}\nPAPERONLY\n:::\n\n:::when{screen}\nSCREENONLY\n:::\n",
               config={"conditions": {
                   "axes": {"edition": {"values": ["paper", "screen"]}},
                   "active": "paper",
                   "variants": {"paper": {"edition": "paper"}, "screen": {"edition": "screen"}},
               }}, htmlVersions=["screen", "paper"])
        s.compose()
        next_version = s.next_html_version()
        assert next_version["name"] == "paper"
        assert next_version["revision"] == s.revision
        s.compose()
        first, rest = s.export("html").split(b'<template data-pt-version="paper">', 1)
        assert b"SCREENONLY" in first and b"PAPERONLY" not in first
        assert b"PAPERONLY" in rest
