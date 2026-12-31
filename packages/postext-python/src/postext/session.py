"""Direct, in-process bindings to the Postext session library.

Supply an explicit shared library. All source and publication bytes stay
in memory. A session is local to the thread that opened it. Close it
with a context manager before releasing the owning thread.
"""

from __future__ import annotations

import ctypes as c
import json
import os
import threading
import weakref
from typing import Any, Mapping, Optional, Union

Path = Union[str, os.PathLike[str]]
Record = dict[str, Any]
PROTOCOL = 1
_MAX_U32 = 0xFFFFFFFF


class SessionError(Exception):
    """A stable error code and a message returned by the library."""

    def __init__(self, code: str, message: str) -> None:
        super().__init__(message)
        self.code = code


class Library:
    """Load a trusted postext_session library once and start independent sessions."""

    def __init__(self, path: Path) -> None:
        dll = c.CDLL(os.path.abspath(os.fspath(path)))
        for name, count, result in (
            ("px_version", 0, c.c_uint32),
            ("px_new", 0, c.c_uint32),
            ("px_prepare", 2, c.c_void_p),
            ("px_call", 2, c.c_uint32),
            ("px_data", 1, c.c_void_p),
            ("px_len", 1, c.c_uint32),
            ("px_close", 1, c.c_uint32),
        ):
            fn = getattr(dll, name)
            fn.argtypes = [c.c_uint32] * count
            fn.restype = result
        if dll.px_version() != PROTOCOL:
            raise SessionError("version", "incompatible Postext session library")
        self._dll = dll

    def session(self) -> Session:
        """Create a session with no implicit fonts, downloads or input files."""
        return Session(self)


class Session:
    """One document and its latest composed revision. Use as a context manager."""

    def __init__(self, library: Union[Library, Path]) -> None:
        self._library = library if isinstance(library, Library) else Library(library)
        dll = self._library._dll
        self._thread = threading.get_ident()
        self._id = dll.px_new()
        if not self._id:
            raise SessionError("limit", "session handles exhausted")
        self._release = weakref.finalize(self, dll.px_close, self._id)
        self._revision = 0
        self._busy = False

    @property
    def revision(self) -> int:
        """The last committed revision. Previews never change it."""
        return self._revision

    def _check(self) -> None:
        if not self._release.alive:
            raise SessionError("closed", "Postext session is closed")
        if threading.get_ident() != self._thread:
            raise SessionError("thread", "use a separate session on this thread")
        if self._busy:
            raise SessionError("busy", "a session request is already in progress")

    def __enter__(self) -> Session:
        self._check()
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()

    def close(self) -> None:
        """Release retained pages, fonts, buffers and document resources."""
        if self._release.alive:
            self._check()
            self._release()

    def request(self, op: str, data: bytes = b"", **fields: Any) -> Any:
        """Run a protocol 1 operation, returning a JSON value or independent bytes.

        Operations use zero-based indexes, physical page pixels and explicit
        UTF-8 byte or UTF-16 code-unit offsets. The session README describes
        the geometry, inspection and publication commands.
        """
        self._check()
        if not isinstance(data, bytes):
            raise TypeError("session payload must be bytes")
        header = json.dumps({**fields, "op": op, "version": PROTOCOL}, separators=(",", ":"), allow_nan=False).encode()
        total = len(header) + len(data)
        if total > _MAX_U32:
            raise SessionError("limit", "message exceeds the protocol length")
        dll = self._library._dll
        self._busy = True
        try:
            ptr = dll.px_prepare(self._id, total)
            if not ptr:
                raise SessionError("limit", "session could not reserve an input buffer")
            c.memmove(ptr, header, len(header))
            if data:
                c.memmove(ptr + len(header), data, len(data))
            status = dll.px_call(self._id, len(header))
            if status not in (0, 1, 2):
                raise SessionError("invalid", "invalid Postext session or input buffer")
            size = dll.px_len(self._id)
            result = dll.px_data(self._id)
            if size and not result:
                raise SessionError("invalid", "missing Postext response buffer")
            raw = c.string_at(result, size) if size else b""
            if status == 1:
                return raw
            value = json.loads(raw)
            if status == 2:
                raise SessionError(value["code"], value["message"])
            if op in ("open", "compose", "edit", "placeInBook", "nextHtmlVersion"):
                self._revision = value["revision"]
            return value
        finally:
            self._busy = False

    def capabilities(self) -> Record:
        """List the formats and assets compiled into the supplied library."""
        return self.request("capabilities")

    def open_compact(self, data: bytes) -> Record:
        """Retain a PVDT v1 document and return counts and its session-local archive number."""
        return self.request("openCompact", data)

    def compact_info(self, archive: int) -> Record:
        """Get the current counts or fail if the archive has been replaced."""
        return self.request("compactInfo", archive=archive)

    def compact_page(self, page: int, archive: int) -> bytes:
        """Read a single zero-based page as a PVDT v1 value frame."""
        return self.request("compactPage", page=page, archive=archive)

    def compact_block(self, block: int, archive: int) -> bytes:
        """Read one block as a PVDT v1 value frame."""
        return self.request("compactBlock", block=block, archive=archive)

    def compact_field(self, field: str, archive: int) -> bytes:
        """Read one top-level field as a PVDT v1 value frame."""
        return self.request("compactField", field=field, archive=archive)

    def compact_document(self, archive: int) -> bytes:
        """Rebuild the complete PVDT v1 document with a new checksum."""
        return self.request("compactDocument", archive=archive)

    def close_compact(self, archive: int) -> None:
        """Release the archive without touching the live editing session."""
        self.request("closeCompact", archive=archive)

    def document_tree(self) -> bytes:
        """The composed book as the document tree of 1.x, in a PVDT v1 frame."""
        return self.request("documentTree", revision=self.revision)

    def page_tree(self, page: int) -> bytes:
        """One zero-based page of the document tree, in a PVDT v1 frame."""
        return self.request("pageTree", page=page, revision=self.revision)

    def tree_changes(self, since: Optional[int] = None) -> bytes:
        """The document tree without the pages that are as in revision since."""
        return self.request("treeChanges", since=since, revision=self.revision)

    def close_document(self) -> None:
        """Close the open document. The registered fonts stay for the next one."""
        self.request("closeDocument")

    def register_font(self, data: bytes, **descriptor: Any) -> int:
        """Register a font for this session before opening a document."""
        return self.request("font", data, **descriptor)

    def open(self, source: Union[str, bytes], **options: Any) -> Record:
        """Open Markdown text or bytes of a .postext archive, without path resolution."""
        return self.request("open", source.encode() if isinstance(source, str) else source, **options)

    def idml_members(self, data: bytes) -> Record:
        """List IDML, INDD and font members without changing the open document."""
        return self.request("idmlMembers", data)

    def open_idml(self, data: bytes, files: Optional[Mapping[str, bytes]] = None, **options: Any) -> Record:
        """Adopt a selected IDML. Supply links/name and fonts/name as raw bytes."""
        for name, payload in (files or {}).items():
            self.request("file", payload, name=name)
        return self.request("open", data, kind="idml", **options)

    def open_project(self, files: Mapping[str, bytes], **options: Any) -> Record:
        """Open a virtual project containing preset.json and its dependencies.

        Use bundleMedia=True for compact declarations if the library
        advertises this capability. Leave it off for expanded editor data.
        """
        for name, data in files.items():
            self.request("file", data, name=name)
        return self.request("open", kind="project", **options)

    def next_html_version(self) -> Record:
        """Retain this snapshot and open the next requested HTML version. Compose it before export."""
        return self.request("nextHtmlVersion", revision=self.revision)

    def place_in_book(self, start: Optional[Record] = None, book: bytes = b"") -> Record:
        """Replace the chapter start and book.json bytes. Omit both to clear its book context."""
        return self.request("placeInBook", book, start=start, revision=self.revision)

    def compose(self) -> Record:
        """Compose and retain a VDT. Return page count, revision and work statistics."""
        return self.request("compose")

    def page(self, index: int, *, glyphs: bool = False, designs: bool = False) -> Record:
        """Return one page. Glyph runs and design details are independent options."""
        if designs:
            return self.request("page", page=index, glyphs=glyphs, designs=True, revision=self.revision)
        return self.request("page", page=index, glyphs=glyphs)

    def page_design(
        self, index: int, *, glyphs: bool = False, revision: Optional[int] = None
    ) -> Record:
        """Read design roles and optional full-page picture geometry without the body."""
        return self.request(
            "pageDesign", page=index, glyphs=glyphs, revision=self.revision if revision is None else revision
        )

    def content_in_config(
        self, config: Optional[Record] = None, *, metadata: Optional[Record] = None
    ) -> list[Record]:
        """Review supplied settings or read the current composed revision's findings."""
        if config is not None:
            if metadata is not None:
                return self.request("contentInConfig", config=config, metadata=metadata)
            return self.request("contentInConfig", config=config)
        if metadata is not None:
            raise ValueError("metadata requires a configuration")
        return self.request("contentInConfig", revision=self.revision)

    def module(self, page: int, name: str, *, revision: Optional[int] = None) -> Optional[Record]:
        """Read a placed or waiting module by name, or None when absent."""
        if revision is None:
            return self.request("module", page=page, name=name)
        return self.request("module", page=page, name=name, revision=revision)

    def frame_text_at(
        self, page: int, name: str, x: float, y: float, *, revision: Optional[int] = None
    ) -> Optional[Record]:
        """Test the label or title on a named frame in physical page coordinates."""
        if revision is None:
            return self.request("frameTextAt", page=page, name=name, x=x, y=y)
        return self.request("frameTextAt", page=page, name=name, x=x, y=y, revision=revision)

    def hit(self, page: int, x: float, y: float) -> Optional[Record]:
        """Test the topmost object or line at a physical page point."""
        return self.request("hit", page=page, x=x, y=y)

    def caret_at(self, page: int, x: float, y: float, *, revision: Optional[int] = None) -> Optional[Record]:
        """Place the cursor on the clicked line, or return None outside editable blocks."""
        return self.request("caretAt", page=page, x=x, y=y, revision=self.revision if revision is None else revision)

    def caret(self, chapter: int, offset: int, *, unit: str = "utf8", affinity: str = "downstream") -> Optional[Record]:
        """Find the caret associated with a source offset in the original chapter."""
        if unit not in ("utf8", "utf16"):
            raise ValueError("specify utf8 or utf16")
        return self.request("caret", chapter=chapter, affinity=affinity, **{unit: offset})

    def edit(
        self,
        chapter: int,
        start: int,
        end: int,
        replacement: str,
        *,
        unit: str = "utf8",
        revision: Optional[int] = None,
    ) -> Record:
        """Replace an exclusive-ended byte or code-unit range in the given revision."""
        return self.request(
            "edit", replacement.encode(), chapter=chapter, start=start, end=end, unit=unit,
            revision=self.revision if revision is None else revision,
        )

    def preview(
        self,
        chapter: int,
        start: int,
        end: int,
        replacement: str,
        *,
        unit: str = "utf8",
        revision: Optional[int] = None,
        glyphs: bool = False,
    ) -> Optional[Record]:
        """Predict without committing. Return None when the edit needs wider context.

        With the previewGlyphs capability, glyphs=True includes positioned
        runs relative to each proposed line's aligned origin.
        """
        return self.request(
            "preview", replacement.encode(), chapter=chapter, start=start, end=end, unit=unit,
            revision=self.revision if revision is None else revision,
            **({"glyphs": True} if glyphs else {}),
        )

    def export(self, format: str, **options: Any) -> bytes:
        """Return publication bytes from the current revision.

        Use "docx" for book styles, "docx-semantic" for neutral styles
        or "docx-facsimile" for composed pages. Word files include the
        original Markdown unless word={"includeSource": False} is set.

        Use "idml" after compose(). Choose idml={"images": "link"}
        for separate pictures or embedFonts=True for redistributable
        font files. Read these with companions() and companion(index).
        """
        return self.request("export", format=format, **options)

    def unknown_config_keys(self, config: Optional[Record] = None) -> list[Record]:
        """Review settings before opening or read the selected edition's cached key findings."""
        if config is not None:
            return self.request("unknownConfigKeys", config=config)
        return self.request("unknownConfigKeys", revision=self.revision)

    def line_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Faults between the lines of a paragraph.

        Check capabilities().get("textNotices") before use.
        """
        return self.request("lineNotices", revision=self.revision if revision is None else revision)

    def name_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Names that the book does not have, and notes and captions out of place.

        Check capabilities().get("textNotices") before use.
        """
        return self.request("nameNotices", revision=self.revision if revision is None else revision)

    def written_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Converted forms and marks of listings without their item.

        Check capabilities().get("textNotices") before use.
        """
        return self.request("writtenNotices", revision=self.revision if revision is None else revision)

    def contents_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Groups of the contents parted between columns.

        Check capabilities().get("textNotices") before use.
        """
        return self.request("contentsNotices", revision=self.revision if revision is None else revision)

    def setting_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Settings that the layout reads in another way.

        Check capabilities().get("textNotices") before use.
        """
        return self.request("settingNotices", revision=self.revision if revision is None else revision)

    def markup_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Review apparent directives printed as prose in this revision.

        Check capabilities().get("markupNotices") before requesting these
        trimmed source lines. Both offsets refer to the original chapter.
        """
        return self.request("markupNotices", revision=self.revision if revision is None else revision)

    def column_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Review unknown column flows and narrow slots in a retained revision.

        Check capabilities().get("columnGroups") before use. The source
        covers the opening fence. The first page may be absent.
        """
        return self.request("columnNotices", revision=self.revision if revision is None else revision)

    def slice_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Review the nine-slice pictures whose insets do not fit in their box.

        Check capabilities().get("sliceNotices") before use.
        """
        return self.request("sliceNotices", revision=self.revision if revision is None else revision)

    def furniture_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """List composed pages without a folio or running head their siblings draw.

        Check capabilities().get("furnitureNotices") before use.
        """
        return self.request("furnitureNotices", revision=self.revision if revision is None else revision)

    def overlap_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """List overlaps on composed pages, with the changes that clear them.

        Check capabilities().get("overlapNotices") before use.
        """
        return self.request("overlapNotices", revision=self.revision if revision is None else revision)

    def content_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Read Markdown conversions and empty captions on a retained revision.

        Check capabilities().get("contentNotices") before use. The media
        inventory also includes empty captions.
        """
        return self.request("contentNotices", revision=self.revision if revision is None else revision)

    def media_notices(self, *, revision: Optional[int] = None) -> list[Record]:
        """Review retained media without loading their files.

        Check capabilities().get("mediaNotices") before use. A move
        points to the vacated sheet. An unplaced mention can have no page.
        """
        return self.request("mediaNotices", revision=self.revision if revision is None else revision)

    def diagnostics(self) -> list[Record]:
        """Return source-addressed editorial findings.

        With capabilities().get("calloutOverflow"), a calloutOverflow
        includes columnIndex and overflowPx on its last fragment.
        """
        return self.request("diagnostics")

    def diagnostic(self, index: int, *, revision: Optional[int] = None) -> Optional[Record]:
        """Read one zero-based finding with its line, or None past the end."""
        return self.request("diagnostic", index=index, revision=self.revision if revision is None else revision)

    def print_checks(self, scope: str, *, profile_file: Optional[str] = None) -> Record:
        """Check the printed revision for office, press or cmyk output without copying its page tree."""
        fields = {} if profile_file is None else {"profileFile": profile_file}
        return self.request("printChecks", scope=scope, revision=self.revision, **fields)

    def preflight(self, *, include_content: bool = False) -> Record:
        """Run press checks and optionally return editorial findings under content."""
        if include_content:
            return self.request("preflight", includeContent=True)
        return self.request("preflight")

    def review(self) -> Record:
        """Inspect contrast, references and reading order."""
        return self.request("review")

    def summary(self) -> Record:
        """Get revision, pagination and work counts without copying the tree."""
        return self.request("summary")

    def block(self, chapter: int, block: int) -> Record:
        """Look up a logical block, its source and all of its page fragments."""
        return self.request("block", chapter=chapter, block=block)

    def target(self, key: str, *, placement: bool = False) -> Optional[Record]:
        """Resolve a name, optionally returning its page, fragment and printed folio.

        With referencePlacement support, an unplaced target has null location
        and pageLabel. A missing target returns None.
        """
        if placement:
            return self.request("target", key=key, placement=True)
        return self.request("target", key=key)

    def opening(self, page: int, fragment: int, *, revision: Optional[int] = None) -> Optional[Record]:
        """Read a paragraph's opening. The letter and hanging mark index the fragment's lines."""
        if revision is None:
            return self.request("opening", page=page, fragment=fragment)
        return self.request("opening", page=page, fragment=fragment, revision=revision)

    def video(self, page: int, fragment: int, *, revision: Optional[int] = None) -> Optional[Record]:
        """Get one video's playback targets and poster-relative controls. Requires videoArtwork."""
        return self.request(
            "video", page=page, fragment=fragment,
            revision=self.revision if revision is None else revision,
        )

    def fragment(self, page: int, fragment: int, *, glyphs: bool = False) -> Record:
        """Read one placed fragment including its text lines and any object."""
        return self.request("fragment", page=page, fragment=fragment, glyphs=glyphs)

    def line(self, page: int, fragment: int, line: int, *, glyphs: bool = False) -> Record:
        """Read one placed line and optionally its runs and glyph positions."""
        return self.request("line", page=page, fragment=fragment, line=line, glyphs=glyphs)

    def readings(self, page: int, fragment: int, line: int, *, revision: Optional[int] = None) -> list[Record]:
        """Get the positioned pronunciations on a line. Requires the rubyReadings capability."""
        return self.request(
            "readings", page=page, fragment=fragment, line=line,
            revision=self.revision if revision is None else revision,
        )

    def tabs(self, page: int, fragment: int, line: int, *, revision: Optional[int] = None) -> list[Record]:
        """Get the aligned fields of one line in reading order. Requires the tabStops capability."""
        return self.request(
            "tabs", page=page, fragment=fragment, line=line,
            revision=self.revision if revision is None else revision,
        )

    def equation(
        self, page: int, fragment: int, line: int, run: int, *, revision: Optional[int] = None
    ) -> Record:
        """Read a single equation with MathML, guarded by its page revision."""
        return self.request(
            "equation", page=page, fragment=fragment, line=line, run=run,
            revision=self.revision if revision is None else revision,
        )

    def offset(self, chapter: int, offset: int, *, unit: str = "utf8") -> Record:
        """Return UTF-8 bytes and UTF-16 code units at the same scalar boundary."""
        if unit not in ("utf8", "utf16"):
            raise ValueError("specify utf8 or utf16")
        return self.request("offset", chapter=chapter, **{unit: offset})

    def nearest(self, page: int, x: float, y: float) -> Optional[Record]:
        """Get the closest text caret to a page point, including on surrounding whitespace."""
        return self.request("nearest", page=page, x=x, y=y)

    def select(
        self, selections: list[Record], *, from_page: Optional[int] = None, to_page: Optional[int] = None,
    ) -> list[Record]:
        """Project anchor/focus pairs into a half-open range of visible pages."""
        bounds = {}
        if from_page is not None:
            bounds["fromPage"] = from_page
        if to_page is not None:
            bounds["toPage"] = to_page
        return self.request("select", selections=selections, **bounds)

    def source(self, chapter: int, start: int = 0, end: Optional[int] = None) -> bytes:
        """Read the UTF-8 bytes in a chapter or a byte range."""
        bounds = {} if end is None else {"end": end}
        return self.request("source", chapter=chapter, start=start, **bounds)

    def bundle(self) -> bytes:
        """Save the current document to a .postext archive in memory."""
        return self.request("bundle")

    def export_diagnostics(self) -> list[Record]:
        """Findings from the last successful export of this revision."""
        return self.request("exportDiagnostics")

    def companions(self) -> list[Record]:
        """List sidecars retained by the last successful export until the next edit."""
        return self.request("companions")

    def companion(self, index: int) -> bytes:
        """Read one sidecar by its index in companions()."""
        return self.request("companion", index=index)
