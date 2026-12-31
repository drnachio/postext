# postext for Python

Typeset books from Python with [Postext](https://postext.dev/): a print-ready
PDF, HTML pages, an EPUB, page images, a Word document or an InDesign package
from a `.postext` book, a book folder or loose Markdown files.

```bash
pip install postext
```

```python
import postext

report = postext.pdf("book.postext", out="book.pdf", set={"page.dpi": 300})
print(report.output.pages, "pages")
for warning in report.warnings:
    print(warning)            # warning missingFont (chapters/02.md:14): …

pdf = postext.pdf_bytes(open("book.postext", "rb").read())   # bytes in, bytes out
```

The command client drives the self-contained `postext` command line, the same
executable as `brew install drnachio/postext/postext` or `npx postext-cli`:
the layout is the Sandbox's, and the same book breaks into the same pages.
The wheel is pure Python with no dependencies. The executable of your
system is downloaded on first use
from the GitHub Release of the package's version, checked against the
release's `SHA256SUMS` and kept in the cache:

| System | Executable |
| --- | --- |
| macOS, Apple silicon / Intel | `postext-macos-arm64` / `postext-macos-x64` |
| Linux x86-64 / ARM64 (glibc) | `postext-linux-x64` / `postext-linux-arm64` |
| Linux x86-64, musl (Alpine) | `postext-linux-x64-musl` |
| Windows x64 (and ARM, emulated) | `postext-windows-x64.exe` |

| Environment variable | Effect |
| --- | --- |
| `POSTEXT_BIN` | Run this executable instead (Homebrew, Scoop, a local build); nothing is downloaded |
| `POSTEXT_CACHE_DIR` | Cache folder (default `~/.cache/postext`, `%LOCALAPPDATA%\postext\cache` on Windows); executables go in `bin/<version>/`, downloaded fonts in `fonts/` |
| `POSTEXT_RELEASE_URL` | Download from a mirror: a URL with `{version}` where the release's files are |

`python -m postext pdf book.postext -o book.pdf` runs the command line
itself.

## In-process sessions

`postext.session` uses an explicitly supplied Postext shared library. This
opt-in API does not download binaries or invoke a command. Build the matching
library using the [session guide](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md).
The wheel contains the Python adapter. The caller supplies the library, the
book and any additional fonts. Check `session.capabilities()` for export support.

```python
from postext.session import Library

def first_page(library_path, book_bytes):
    with Library(library_path).session() as session:
        session.open(book_bytes)
        session.compose()
        return session.page(0, glyphs=True), session.export("html")
```

When `session.capabilities().get("fontMatching")` is true, use
`session.open(book_bytes, fontMatching="css")` to match static cuts
as in the publication CLI. Omit the option for nearest weight.

When `session.capabilities().get("pageDesigns")` is true, call
`session.page_design(0, revision=session.revision)` to read a page's
design elements, section and part owners. Pass `designs=True` to
`session.page` for the same information under `page["design"]`.
Read `design.get("role")` for the effective page role, including
a template's custom name. Earlier libraries may omit that key.
Use `design.get("plate")` for a dedicated picture. Its `image`
includes the final visible bounds and crop relative to the source file.
The original slot index is available as `item["ordinal"]` for
each item in `design["running"]`. Combine the page request
with `glyphs=True` for positioned glyphs. With
`contentInConfig`, call `session.content_in_config(config, metadata=fields)`
to check a candidate configuration, or `session.content_in_config()`
after composition to read the current review.

If `session.capabilities().get("bundleMedia")` is true, use
`session.open(archive, bundleMedia=True)` or
`session.open_project(files, bundleMedia=True)` for compact presets.
Fix missing required pictures before composing. Expanded editor
resources keep their current behavior with the default settings.

With `session.capabilities().get("videoArtwork")`, use
`session.video(page, fragment, revision=revision)` for the landing
address, playback settings and printable controls on one poster.
A non-video fragment returns `None`. Passing the revision of the
page guards against reusing a fragment index after an edit.

With `session.capabilities().get("markupNotices")`, call
`session.markup_notices()` after composing. Each unknown directive
or malformed embed includes the original name and line range in
UTF-8 and UTF-16, with its zero-based page when available.

With `session.capabilities().get("textNotices")`, the methods
`line_notices()`, `name_notices()`, `written_notices()`,
`contents_notices()` and `setting_notices()` list faults between lines,
names that the book does not declare, converted Markdown, parted groups
of the contents and settings read in another way.

If `session.capabilities().get("sideColumns")` is true, the
`columns` on a one-and-a-half page include the reserved side slot.
Use `column.get("reservedForFloats", False)` to exclude it from
body flow. For `sideColumnPercentClamped`, a diagnostic's
`sideColumn` object gives the path, original value and reported
share as strings. Query the diagnostic again after an edit.

With `session.capabilities().get("columnGroups")`, read
`session.column_notices(revision=expected_revision)` after composing
to locate unknown flow values and narrow columns. A fragment's
`callout` can contain `groups` with a source range, dividers and
slot geometry. Each slot in `columns` gives `bounds` and a half-open
`children` range in the page's fragments. Refresh the ranges after
an edit.

With `session.capabilities().get("contentNotices")`, call
`session.content_notices()` for conversions of Markdown objects
and empty captions. The latter also appear in `media_notices()`.
With `session.capabilities().get("calloutOverflow")` the diagnostic
`calloutOverflow` includes `columnIndex` and `overflowPx` for
the last fragment. Fix overflowing text before publication.

With `session.capabilities().get("mediaNotices")`, call
`session.media_notices()` for first uses, caption checks and
inline moves in the current revision. A move gives the zero-based
page the object left and its unused column depth in `emptyMm`.
An unplaced first use can have `None` for its page. To reject a
stale result, pass `revision=expected_revision`.

`session.target("fig:map")` looks up a logical destination. With
`session.capabilities().get("referencePlacement")`, pass
`placement=True` to include `location` as a zero-based page and
fragment pair plus `pageLabel` as printed. A missing key returns
`None`. A known unplaced figure returns a record with `None` for
both placement fields.

With `session.capabilities().get("previewGlyphs")`, call
`session.preview(0, start, end, replacement, glyphs=True)` for the
positioned lines of an isolated paragraph before committing. The
default uses UTF-8 byte offsets. Pass `unit="utf16"` for code units.
The method returns `None` if a broader pass is needed. See the
[coordinate guide](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#preview-positioned-glyphs)
for local glyphs, upright cells and code frames.

Use `session.place_in_book(start, book_bytes)` after composition to
replace the chapter's start and book context when `placeInBook` is
available. Omit both to clear them. If `printChecks` is available,
`session.print_checks("office")` returns the margin checks and
`session.print_checks("press")` adds the press checks. For separations
use `session.print_checks("cmyk", profile_file="press.icc")` with an
optional ICC file in the project. Find the printed number of each
finding with `report["pageNumbers"][issue["pageIndex"] - report["pageIndexOffset"]]`.
These calls keep the page tree inside the session.

For switchable HTML, check `session.capabilities().get("htmlVersions")`,
then open a project with `htmlVersions=["teacher", "student"]`. After
composing the first version call `session.next_html_version()` and
`session.compose()` for each remaining one before `session.export("html")`.

When `session.capabilities().get("wordDivisions")` is true, read
a single finding with `session.diagnostic(index, revision=revision)`.
Use `session.preflight(include_content=True)` to include content
findings alongside print checks. For a text insertion point, check
`session.capabilities().get("caretAt")` and use
`session.caret_at(page, x, y, revision=revision)`. See
[interactive review](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#word-divisions-and-interactive-review).

When `session.capabilities().get("rubyReadings")` is true, use
`session.readings(page, fragment, line, revision=revision)` for a
[line’s ruby annotations](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#reading-a-pronunciation).
Use `item["source"]` when present to find the original base.
Each part’s glyph offsets belong to its own pronunciation text.

Check `session.capabilities().get("tabStops")` before calling
`session.tabs(page, fragment, line, revision=revision)`. It returns
[aligned fields](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#reading-aligned-fields)
in reading order, including visual positions and Markdown spans.

If `session.capabilities().get("paragraphOpenings")` is true, use
`session.opening(page, index, revision=revision)` to read a first
word and any notice. The letter and hanging mark refer to the lines of
`session.fragment(page, index)`. See the [opening guide](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#reading-or-editing-a-paragraph-initial).

When `session.capabilities().get("contentsEntries")` is true,
`entry = session.fragment(page, index).get("contents")` reads a
generated row. If present, `entry["source"]` locates the original
heading or part and `entry["destination"]` locates the target on
this revision. Request the row again after committing an edit.

When `session.capabilities().get("composedModules")` is true, call
`session.module(0, "card[2]", revision=session.revision)` to read
an instance and its source coordinates. An unknown name returns
`None`. A waiting module returns a record with `rect` set to `None`.

Call `session.capabilities()["manuscriptFormats"]` to discover outputs
available before composition. For example, `session.export("bits",
scholarly={"package": "zip"})` returns the complete archive. For XML,
omit `package`, then read `session.companions()` and fetch each file with
`session.companion(index)`. Check `session.export_diagnostics()` before
accepting the result. These calls use the loaded library in the same process.

For a library built with `idml-import`, check
`session.capabilities().get("idmlImport")`. Use `session.idml_members(data)`
to list documents in a delivery and
`session.open_idml(data, document="Shop/Title.idml")` to open one
directly from bytes. For a single IDML omit `document`. Supply extra
assets with `files={"links/sea.png": picture_bytes}`. Check the returned
`info["idml"]["report"]` for conversion losses.

After `session.compose()`, `session.export("idml")` returns editable
InDesign pages. With `idml={"images": "link", "text": "frames"}`, the
pictures appear in `session.companions()` and each block is independent.
Use `embedFonts=True` to collect eligible files for InDesign. Respect
the relative names of companions when saving them beside the archive.

Keep a session on the thread that opened it. Source offsets default to
UTF-8 bytes for edits. Use `unit="utf16"` when exchanging code units with
an editor. Pass the original revision on any delayed edit.

## Commands

Every command of the command line is a function. Each runs the command with
`--json` and returns its report.

| Function | Command | Returns |
| --- | --- | --- |
| `pdf(book, out=…, pdfx=…, profile=…, color_space=…)` | `postext pdf` | `Report` |
| `html(book, out=…, mode=…, assets=…)` | `postext html` | `Report` |
| `epub(book, out=…, layout=…, cover=…)` | `postext epub` | `Report` |
| `image(book, page="#1", out=…, dpi=…, format=…)` | `postext image` | `ImageReport` |
| `images(book, out="pages/", pages=…, pattern=…)` | `postext images` | `Report` |
| `docx(book, out=…, variant=…)` | `postext docx` | `Report` |
| `import_docx(docx, book=None, out=…, dry_run=…)` | `postext import-docx` | `ImportDocxReport` |
| `idml(book, out=…, images=…, lines=…, spreads=…, text=…, conditions=…, fonts=…)` | `postext idml` | `Report` |
| `import_idml(idml, out=…, layout=…, links=…, document=…)` | `postext import-idml` | `ImportIdmlReport` |
| `pack(book, out=…)` / `unpack(bundle, out=…)` | `postext pack` / `unpack` | `Report` / `UnpackReport` |
| `join(book, part or [parts], chapters=…, renames=…, dry_run=…)` | `postext join` | `JoinReport` |
| `design(book, out=…, parts=…, design_name=…)` | `postext design` | `DesignReport` |
| `info(book, pages=True)` | `postext info` | `InfoReport` |
| `check(book, strict=True)` | `postext check` | `CheckReport` |
| `build(book, pdf=…, html=…, epub=…, images=…, docx=…, idml=…)` | `postext build` | `Report` |

`book` is a path (a `.postext` file, a book folder, a Markdown file), a list
of Markdown files (the chapters, in order), or the bytes of a `.postext`
bundle. The commands that read a book take the book options:

```python
postext.pdf(
    ["01.md", "02.md"],
    out="notes.pdf",
    name="Notes",                      # --name
    config={"page": {"sizePreset": "A5"}},   # --config (a dict or a file)
    set={"bodyText.fontSize.value": 11},     # --set, one per key
    locale="es",                       # --locale
    chapters=range(1, 3),              # --chapters 1-2 (also 3, "1,3-5", [1, 3])
    resources="img/", fonts="fonts/",  # --resources, --fonts
    font_dirs=["~/Fonts"],             # --font-dir
    offline=True,                      # --offline: never download fonts
    design="novel.postext",            # --design: a design file (a path or bytes), or another book
    design_parts=["page", "text"],     # --design-parts page,text
    composition="auto",                # --composition: the composition rules of the book's language (or "es", "en-GB"…)
)
```

`design(book, out="novel.postext", parts=["page", "text", "headings"])`
takes a book's design into a design file, and `design=` puts it on any
other book. In `idml`, `fonts=True` is the switch that writes the font
files beside the package, not the book option. `import_idml` reads a bare
`.idml` or a zipped InDesign package, as a path or as bytes (then give
`out`, and `links` for the linked pictures).

### Reports and warnings

A `Report` has `ok`, `command`, `version`, `exit_code`, `pages`, `book`
(name, id, locale, chapters), `outputs` (`Output`: kind, path, size,
pages), `warnings` (`Diagnostic`: kind, message, severity, at, page, data),
`timings` and `raw`, the whole JSON object. `InfoReport` adds `chapters`,
`resources` and `fonts`; `CheckReport` adds `passed`, `error_count`,
`warning_count`, `contrast`, `reflow` and `preflight`; `DesignReport` adds
`name` and `parts`; `ImportIdmlReport` adds `layout` (`pages` or `flow`),
`reason`, `chapters`, `quality` (the import report), `fonts`,
`missing_links` and `package`.

### Bytes out

`out="-"` (or `postext.STDOUT`) writes to stdout and returns the bytes in
`report.content`; `pdf_bytes`, `html_bytes`, `epub_bytes`, `image_bytes`,
`docx_bytes`, `idml_bytes`, `pack_bytes` and `design_bytes` return them
directly (`idml` with linked pictures or `fonts=True` needs a file). A book given as bytes
with no `out` comes back as bytes.

### Errors

| Exception | When |
| --- | --- |
| `PostextError` | The command failed (exit code 1); `err.report` and `err.stderr` say why |
| `UsageError` | A wrong option or value (exit code 2) |
| `ProblemsFound` | `check` found an error (any warning with `strict`), or `import_docx` could not apply an edit (exit code 3); `raise_on_problems=False` returns the report instead |
| `BinaryNotFound` | No executable for this system, a failed download or checksum, or a `POSTEXT_BIN` that is not a file |

### One executable, many runs

`postext.Postext(binary=None, cwd=None, env=None, timeout=None, offline=None, font_dirs=None)`
has the same methods with its own executable, folder, environment and
timeout. `Postext().run(["build", "book/", "--pdf", "b.pdf", "--watch"], capture=False)`
runs any command as typed.

Each call starts the executable again. A mode that keeps one engine
running between calls is planned.

## Docs

- Command line: https://postext.dev/en/docs/command-line#python
- Source: https://github.com/drnachio/postext/tree/main/packages/postext-python

MIT licence.
