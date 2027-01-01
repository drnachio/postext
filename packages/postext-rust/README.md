# postext for Rust

Use the in-process SDK to compose Markdown and `.postext` projects,
query page and glyph geometry, edit a revision or publish the result.
The command builders remain available for existing applications.

## Native integration

The in-process API starts with version 2.0. The 1.x command builders
are also available. To embed the engine with its bundled fonts and
EPUB writer, use this dependency in your application's `Cargo.toml`.

```toml
[dependencies]
postext = { version = "2", default-features = false, features = ["publication", "bundled-fonts"] }
```

To try an unreleased checkout, replace `version = "2"` with
`path = "packages/postext-rust"`, adjusting the path relative to the
application's manifest. The registry package includes the engine sources.

```rust
use postext::{Edit, Engine, Format};
use postext::engine::{Affinity, Position, Result};

fn publish() -> Result<Vec<u8>> {
    let engine = Engine::with_bundled_fonts()?;
    let doc = engine.open("A calm sea.".as_bytes())?;
    let mut session = engine.session(doc)?;
    let first = session.compose()?;
    let caret = first.caret(Position::new(0, 2), Affinity::Downstream);
    assert!(caret.is_some());

    let edit = Edit::new(&first, 0, 2..6, "blue");
    let update = session.edit(edit)?;
    let page = update.snapshot.page(0).unwrap();
    assert!(page.bounds.width > 0.0);
    Ok(update.snapshot.export(Format::Epub)?.bytes)
}
```

Run the [complete in-memory example](https://github.com/drnachio/postext/blob/develop/packages/postext-rust/examples/native.rs) with
`cargo run --no-default-features --features publication,bundled-fonts --example native`
from the SDK directory. It round-trips the project, receives provisional
pages, previews an edit, asks for highlights, visits drawing commands,
checks the new revision and publishes EPUB and SVG. No external program,
font discovery, temporary directory or JavaScript runtime is needed.
`Engine::new()` starts without application fonts. Register owned bytes
or supply a project containing the required faces. Applications may use
`engine::ResourceProvider` for storage outside the filesystem.

Keep the engine alive to reuse faces and dictionaries. A `Session` owns
one mutable composition. A `Snapshot` is immutable and safe to retain
while another revision is in progress. Use zero-based pages and chapters,
UTF-8 byte positions on scalar boundaries, or `Edit::utf16` for a UTF-16
client. Use `edit_with` and `compose_with` to report progress and check a
`CancellationToken`. A stale edit or cancellation leaves the earlier
snapshot committed. Operations return `engine::Error`. They never invoke
a command as a fallback.

To navigate directly on the immutable tree, use
`snapshot.reference_location("fig:map")` for a page and fragment
address or `snapshot.reference_page("fig:map")` for a borrowed page.
`snapshot.reference_target("fig:map")` exposes the logical number
and label even for an unplaced resource.

| Feature | What it adds |
| --- | --- |
| `publication` (default) | Fixed and reflowable HTML and EPUB, SVG, BRF, PEF, JATS and BITS with citation support |
| `csl` | Citation and bibliography processing without the publication writers |
| `pdf` | In-memory PDF with embedded fonts, tagging, forms and archive profiles |
| `pdf-variations` | PDF with variable font instancing |
| `cli` | The in-process `postext-native` executable, including PDF, CPU image rendering, courses, fonts and press profiles |
| `bundled-fonts` (default) | Nine EB Garamond and Open Sans faces with the distribution's SIL Open Font License notices |
| `raster` | CPU image rendering, PNG, JPEG and WebP |
| `course` | SCORM 1.2 and 2004 with the playback assets needed by the exported course |
| `press-profiles` | Built-in CMYK profiles |
| `download` (default) | Downloads of font families (`FontCache`), and of the executable for the legacy builders |

The native types live in `postext::engine`. The top-level exports are
shortcuts. The 1.x command API and its JSON interchange keep their
existing contract. The native API is additive and under active
conformance testing. Persist Markdown, project archives and documented
interchange records. Rust memory layouts, compiler symbols, `Debug`
output, font indices and page handles are local to the build or snapshot.
Read the [native guide](https://github.com/drnachio/postext/blob/develop/rust/crates/engine/README.md)
and [coverage notes](https://github.com/drnachio/postext/blob/develop/rust/migration/CONFORMANCE.md)
before switching production jobs.

## Formats and features

A “Yes” means that the writer has tests for that feature. File contents
can differ across versions. See the [review against 1.x](https://github.com/drnachio/postext/blob/develop/rust/migration/REVIEW.md)
and [desktop checks](https://github.com/drnachio/postext/blob/develop/rust/migration/desktop/README.md)
for the inputs, consumer versions and remaining limits.

| Format or feature | 1.x | Native | Checked with | Limits of the native engine |
| --- | --- | --- | --- | --- |
| PDF, tagged, with links and outlines | Yes | Yes | Acrobat Pro, Poppler, PyMuPDF, veraPDF, Orca with Evince | [Mixed-direction speech and joined table cells](https://github.com/drnachio/postext/issues/2832) need review in the reader |
| PDF/A-1a, 1b, 2a, 2b, 2u, 3a, 3b, 3u, 4 and 4f | Yes | Yes | veraPDF passed all 591 public books in 2u and in 4 | The other profiles were checked on one small book |
| PDF/UA-1 and PDF/UA-2 | Yes | Yes | veraPDF passed all 591 books in each | A program cannot judge the reading order or the alternate texts |
| PDF/X-1a:2003 and PDF/X-4 | Yes | Yes | Project checker, Acrobat Pro Preflight on a PDF/X-4 sample | External check limited to X-4. Other PDF/X standards are refused |
| Marks, plates, special inks, ICC and preflight | Yes | Yes | Plates of one book separated with Ghostscript, stored ICC samples | |
| Print masters (a PDF in the place of a picture) | Yes | Yes | Tests | A master that is encrypted or cannot be read prints its preview, with a warning |
| PDF forms with calculations | Yes | Yes | Forms of 1.x | No scripts in PDF/A |
| `--validate` in the command | Yes | Yes | Tests | Requires a local veraPDF installation for validation |
| Print covers, jackets and endpapers | Yes | Yes | Stored covers of 1.x | |
| Pages as PNG, JPEG and WebP | Yes | Yes | Tests, and 3,144 pages compared as pictures with 1.x | WebP is lossless, without a quality setting |
| Pages as SVG, from the command | No, only diagrams | Yes | Tests | |
| HTML with fixed pages, also with several versions (`--switcher`) | Yes | Yes | The tests of the 1.x command | Each page is a drawing with its text over it, with the class names of 1.x and [other elements](https://github.com/drnachio/postext/blob/develop/rust/migration/DECISIONS.md#445-fixed-html-has-the-structure-of-1x-over-the-drawn-page) |
| HTML that reflows, from the command | No | Yes | Tests | |
| EPUB, fixed and reflowable | Yes | Yes | EPUBCheck: 591 of 591 books in each | Not tried on reading devices |
| Kindle panel view of comics | Option of the library | Option of the library | EPUBCheck | Not seen on a Kindle |
| Word: semantic, formatted and facsimile | Yes | Yes | LibreOffice, Microsoft Word for Windows on five files | A page over 22 inches gives a warning |
| Edits made in Word, back into the book | Yes | Yes | 248 unchanged books, random edits in 230 and a tracked change and comment in Word | Some edits of boxes, tables and stanzas give [another result](https://github.com/drnachio/postext/blob/develop/rust/migration/DECISIONS.md#403-the-import-of-a-word-file-changes-whole-paragraphs-of-the-source) |
| IDML for InDesign, with versions | Yes | Yes | 19 comparisons with 1.x, 13 round trips each in InDesign 21 and 22 including Arabic and vertical Japanese | Check [installed fonts](https://github.com/drnachio/postext/issues/2830). Export a separate [student edition](https://github.com/drnachio/postext/issues/2831) to hide answers |
| IDML import, as a new book | Yes | Yes | 168 cases equal to 1.x | INDD files are refused |
| JATS 1.3 and 1.4, BITS 2.1 and 2.2, with the PMC, SciELO, MECA and Crossref options | Yes | Yes | Official DTDs of JATS 1.4 and BITS 2.2 on the samples, and 1.x on 577 books | Comics and scores are left out, with a warning |
| SCORM 1.2 and 2004 | Library | Library and command | Schemas and four activities in [Moodle 4.5](https://github.com/drnachio/postext/blob/develop/rust/migration/sandbox/README.md#checking-attempts-in-moodle-2823) | Includes scoring, retry and resume. Full 2004 sequencing remains unverified |
| Exercises answered on screen (HTML, EPUB, SCORM) | Yes | Yes | Tests | |
| Braille, BRF and PEF: UEB, Spanish and French | Yes | Yes | 3,240 translations agree with the installed module, [36 reviewed changes from 1.x](https://github.com/drnachio/postext/blob/develop/rust/migration/CONFORMANCE.md#literary-braille-in-20), [PEF validation](https://github.com/drnachio/postext/blob/develop/rust/migration/CONFORMANCE.md#pef-schema-and-page-limits) on 591 native and 67 web editions | Comics and scores are left out, with a warning |
| Formulas in Nemeth braille | Yes, from a speech engine | Yes, from the code of 2022 | Every difference with 1.x has a rule | [No certified transcriber](https://github.com/drnachio/postext/issues/2773) has read the rules. A proof tree stays as TeX |
| Comics in facsimile Word and in IDML | No | Yes | Tests | Sound effects are upright in both, and have no halo in Word |
| SVG pictures with scripts | Written, without a notice | In PDF, images and fixed HTML | Tests | EPUB, courses and IDML stop with an error. Word leaves the picture out, with a warning |

**When a PDF profile cannot be met.** An unknown value of `--pdfa`, `--pdfua` or `--pdfx` ends the command with status 2
and no file. In the settings of the book, an unknown PDF/A or PDF/UA profile is left out with a warning, and an unknown
PDF/X standard stops the export. For two profiles that exclude each other, the file follows the nearest one and gives a
warning, as in 1.x. With `pdfGeneration.archive.onConflict` set to `"error"` the export stops in both cases.

[Every refusal, limit and warning](https://github.com/drnachio/postext/blob/develop/rust/migration/STATUS.md#limits-of-the-native-engine) is listed
with its message, and so are the
[differences with 1.x that are kept](https://github.com/drnachio/postext/blob/develop/rust/migration/STATUS.md#differences-with-1x-that-are-kept).

## Native executable

The optional `postext-native` binary uses the same public Rust API
in process. From the repository root, build and run it without the
download feature.

```sh
cargo build --manifest-path packages/postext-rust/Cargo.toml \
  --release --no-default-features --features cli --bin postext-native
native="$PWD/packages/postext-rust/target/release/postext-native"
"$native" info docs/examples/open-bundle/lantern.postext --pages --json
"$native" check docs/examples/open-bundle/lantern.postext --preflight
printf '# A story\n\nIt was raining.\n' | "$native" epub - --layout reflowable -o story.epub
```

For a compact project call `options.open(bytes)?.resolve_bundle_media()?`
or `options.from_directory(root)?.resolve_bundle_media()?`. The native
command applies this to publications from archives and folders.
A missing required picture fails before composition. A missing video
poster or playback file is a bundle warning. The lazy opening methods
remain available to editors and providers supplying their own data.

Use `snapshot.markup_notices()` for unknown directives and apparent
embeds printed as prose. The native `check` command reports these as
warnings with a file, line and chapter UTF-16 offset. The API also
returns the matching UTF-8 range.

The native `check` command includes resource moves, empty captions,
ignored vertical rotations and video address and poster warnings.
An empty caption is informational. A move reports `data.resourceId`
and `data.emptyMm` on the page the object left. A source at the end
of a chapter can have an `at` reference without a page. Use the
direct Rust `Snapshot::resource_review_with` method for typed
findings in both source encodings.

`check --report-format github|gitlab|sarif|junit|json` writes the findings
in the form that a continuous integration service reads, with the file and
line of each one. `--report-file` sends that report to a file and
`--path-prefix` places the book inside its repository. The kinds, messages
and places are those of the 1.x command. In Rust, `Snapshot::findings()`
returns the same list, and `Finding::message()` its text.

The paragraphs of a long book are set on several threads. The pages do
not depend on how many. `--threads 1` uses one, and in Rust the option is
`engine.options_mut().threads`.

The music scores of a book (ABC, MusicXML, MEI and Humdrum) are engraved
in the process by [Verovio](https://www.verovio.org), as in 1.x. In Rust
that is the feature `music`: `postext::music::compose(&mut session, …)`
composes a document with its notes, and `music::engrave` draws the ones
that an edit changed. Verovio is a WebAssembly module under the LGPL 3.0
that an interpreter runs, so nothing else is installed. The crate
`postext-verovio` has it, its source and how to replace it.
A notation that cannot be read leaves a blank room and the warning
`scoreError`.

With a release containing this feature use
`cargo install postext --no-default-features --features cli --bin postext-native`.
The binary reads a project folder, ZIP, ordered Markdown sources or stdin.
It sets text with the two bundled font families, project faces,
explicit `--font-dir` directories and the families in the font cache that
it shares with the 1.x command. A family that is in none of them is downloaded from Google Fonts or
Fontsource to that cache, once, as in 1.x. `--offline` uses the cache
alone, and a download that fails is a `fontDownload` warning: the book is
set in another face. Google Fonts and Fontsource carry families with an open
licence, so EPUB, HTML and Word files get their faces, as in 1.x. A face from
`--font-dir` or `--system-fonts` goes with them when the file itself names the
SIL Open Font License, Apache 2.0 or the Ubuntu licence. Otherwise it is
left out with a `font-withheld` warning, like any family that `customFonts`
marks with `"redistributable": false`. `postext-native fonts Alegreya` or
`postext-native fonts book.postext` fills the cache before a build
without network access. A build without the `download` feature never uses
the network. Use `--fonts` to include additional faces
in a new book only when you have distribution rights. Use trusted, stable
local directories. The command refuses symlinks inside unpacked projects,
and only discovers relative pictures below each Markdown file's directory.
Use a project and a resource provider for other access policies.

The executable uses the CSS weight order for registered static faces.
Set `engine.set_font_matching(postext::engine::FontMatching::Css)`
to use that order through Cargo. The library default remains nearest
weight. Supply `--cache-dir <root>` or `POSTEXT_CACHE_DIR` to consult an
offline catalogue at `<root>/fonts/<family-slug>/meta.json` for fallback
diagnostics. An available but unloaded variant gives `faceNotLoaded`
and a strict font warning. A missing listing or an explicitly absent
cut gives `faceSubstituted`. Metadata cannot add a face or change
geometry. Without an explicit root the executable skips this check.

The commands are `info`, `check`, `config`, `design`, `build`, `diff`,
`diagram`, `fonts`, `join`, `pack`, `unpack`, `image`, `images`, `pdf`,
`html`, `epub`, `cover`, `scorm`, `jats`, `bits`, `docx`, `import-docx`,
`idml`, `import-idml`, `brf` and `pef`. Single pages support SVG, PNG, JPEG
and lossless WebP. HTML and EPUB default to fixed pages. SCORM defaults
to reflowable 2004. See `--help` for options. The 24 commands of
1.x are here, and `scorm` and `pef` besides. Passing `--validate` explicitly asks the CLI to check the
finished PDF with a local veraPDF installation. The CLI reports a missing
validator or a missing conformance target and keeps the file. The library
and ordinary CLI exports never need the validator. The command rejects
unknown options with exit status 2. A failed operation returns 1. A problem selected by `--strict` or
`--fail-on` returns 3 and retains the output. For machine use, `--json`
prints the command report. When combined with `-o -`, the report follows
the raw bytes, as required by the existing clients. Omit `--json` when
piping an artifact directly to a file.

Use `postext-native idml book.postext -o book.idml` to publish the
current composition. The writer normally keeps measured lines and
threads running text across columns. Select `--text frames` for
independent blocks, `--lines reflow` to let the receiving application
break the lines or `--spreads single` to disable facing pages. Images
are embedded by default. Give a filename when requesting linked pictures
with `--images link` or redistributable font companions with `--fonts`.
Use `--font-dir` to supply additional faces for composition. A book
with conditional text carries every version in the document, as InDesign
conditions, condition sets and text variables. Give `--conditions active`
to write only the version of the settings. `build` takes the same choice
as `--idml-conditions`.

For a classroom book, give learners only the student delivery. With
a variant named `student`, use `--variant student --conditions active`.
An all-conditions master may contain hidden answers. The
`exercise.hiddenAnswers` warning identifies switchable answer objects.
If you see `exercise.byAudience` or `variable.byAxis`, check the active
edition and export each version separately. InDesign cannot switch
the affected marks or values in that file.

Use `postext-native import-idml book.idml -o book.postext --report` to
create an editable project. Give a directory instead of a .postext path
to get loose chapters, the preset and companion files. Existing folders
with content require `--force`. Disable the optional JPEG cover with
`--no-auto-thumbnail`. For a delivery with several IDML documents, give
the exact path within the ZIP, for example
`--document "Book Folder/Book.idml"`. The command lists choices on
ambiguous input. Native INDD files require conversion by the author.

Use `--layout auto|pages|flow`, `--conditions when|visible|all`,
`--changes accept|reject`, `--no-masters`, `--hidden`, `--pasteboard`
and `--non-printing` to choose how to convert the material. The JSON
report includes the selected layout and reason, losses, approximations,
required fonts, missing links and details of a selected delivery.
A successful save can still contain losses. Review the report before
publication.

Supply a picture directory with `--links`. Embedded assets take priority.
External links check that directory, then the delivery, then the input
directory and its Links child. Only local regular files with simple
image names are eligible. Use `-` for stdin to disable automatic adjacent
lookup. Use trusted, unchanging input directories. The command never
opens a URI. For deliveries, `--font-dir` can supply matching faces
ahead of packaged fonts. For a bare document it supplies faces for
rendering the preview. The library's `publication::idml` module also
accepts application-provided buffers directly, without local paths.

Use `postext-native docx book.postext --variant formatted -o book.docx` for
an editable book. `semantic` uses neutral styles. `facsimile` first
composes the pages and places editable objects on them. Only this last
design reports a layout stage. By default a review copy includes original
chapter sources and resource descriptions, including nonprinting text.
Use `--no-include-source` when distributing a reading copy. This does
not remove visible text or document properties. Use `--no-embed-fonts`
to omit font binaries. Semantic files never embed them. The other
designs use permitted static TrueType faces available to the session.
See the [in-memory Word API](https://github.com/drnachio/postext/blob/develop/rust/crates/engine/README.md#select-word-fonts-in-memory)
for the two permission checks.

Use `postext-native import-docx manuscript.docx -o book.postext --report`
to create a project from its visible content. A directory output
creates individual files. Use `--no-split` for one chapter,
`--template` for a version 1 mapping, `--config` for editorial settings
and `--no-auto-thumbnail` to skip composition of the first page.

For a returned review, name its original project as the second input.
Start with `postext-native import-docx returned.docx book.postext --dry-run`.
Review the unified diff and any conflicts. Omit `--dry-run` to write the
accepted edits in place. The command stages replacements beside their
originals and rechecks file contents before renaming. Each rename is
atomic. Separate chapter files do not form one filesystem transaction.
Exit 3 indicates unresolved edits and may accompany other accepted
changes. A missing or unreadable review map fails closed.

A correction in a figure caption, note, alternative or table cell is
addressed by `resourceId` and `field` in the report. The CLI writes
the owning resource specification, including per-language overrides.
For loose Markdown pass `--resources DIR` with its existing
`resources.json`. Edits to generated labels or unknown fields require
manual review.

Use `postext-native pdf book.postext --pdfa 2u --pdfua 1 -o book.pdf`
or, with the MathML of the formulas, `--pdfua 2 --formula-mathml structure`,
or supply press settings with `--pdfx x4 --profile fogra39`. The latter
also accepts a local ICC file. Set `SOURCE_DATE_EPOCH` to supply a
reproducible UTC modification time. The writer defaults to the Unix
epoch. For in-process PDF, enable the SDK feature `pdf` and call
`view.export(Format::Pdf)?`. Choose `pdf-variations` for instantiation
of variable fonts, `raster` for illustrated pages and `press-profiles`
to embed the profile catalog. The optional CLI enables all three.
Use `--no-viewer-actions` to disable generated interactive field actions.
See the [PDF coverage report](https://github.com/drnachio/postext/blob/develop/rust/migration/CONFORMANCE.md#rust-pdf-writer)
for the scope of the independent validation.

Use `postext-native jats article.md --resources figures -o paper.xml` or
`postext-native bits book.postext --package zip -o book.zip` to publish
from logical chapters. Add `--with-pdf` to include a typeset copy in the
package or beside an XML file. For a single stdout stream, choose a package
to receive both documents. Loose XML has companion files relative to the XML,
or to the current directory when piping the result. JATS also accepts
`--package pmc` or `--package meca`. Use `--profile pmc` for the additional
checks and PNG figure conversion. Use `--figures original` to retain the
original files. A separate `--crossref deposit.xml` requires the DOI in the
article and the depositor and registrant flags in `--help`. The command
writes the file locally. Choose `--timestamp YYYYMMDDhhmmss` or set
`SOURCE_DATE_EPOCH` for a reproducible deposit. The CLI uses UTC now if
both values are omitted. The command applies the edition's CSL citation
settings by default, including citation markers in figure captions. Pass
`--citation-style numbered` to request first-use numbering and plain
bibliographic entries. `--references` independently selects element,
mixed or both XML representations.

The `brf` command also accepts `--format pef` or an output ending in
`.pef`. Both braille formats use the logical source without print fonts
or pagination. Select a code with `--code ueb|es|fr`, `--grade 1|2`,
`--cells N`, `--lines N` and `--math-code nemeth|latex`. PEF accepts
`--duplex` and uses `--date YYYY-MM-DD` only when supplied. This differs
from the older CLI, which puts the current date in PEF. Check the report
for transcriber warnings before distributing an edition.

### Several books, versions and files

```sh
postext-native build book --pdf out/book.pdf --epub out/book.epub --html out/site --watch
postext-native pdf book --all-variants --jobs 4 -o out/book.pdf
postext-native diff main branch --images changed --summary changes.md --fail-on-change
postext-native join book chapter.postext 07-rivers.md --dry-run
postext-native design book --parts text,page -o house.design.postext
postext-native config book --effective --section bodyText
```

`build` composes the book once and writes every target from that
composition. `--watch` writes them again when a source changes. An option
of one target takes its name in front, as in `--idml-lines` or
`--docx-variant`.

`--all-variants` and `--variants a,b` run `build`, `pdf`, `html`, `epub`,
`jats` and `bits` for each version that the book declares. The variant
goes before the extension, or where `{variant}` stands in the path or in
`--out-pattern`.

`html --switcher` writes the versions in one page with a list to choose
from. It opens with the one that `--variant` or the address
(`?version=teacher`) names, and has each picture and font once. From Rust
use `Document::with_variant` and `publication::HtmlVersion::publish`.

`--answer-key FILE` writes the answers of the exercises beside an HTML page
or an EPUB, to correct them on a server. `--exercise-keys omit` leaves them
out of the page itself.

`--mode single` puts the pages of an HTML file in one column. The default,
`--mode multi`, sets them side by side in rows as wide as the window.

`diff --comment gitlab|bitbucket|azure` puts the summary on the request that
the CI job runs for, and later runs edit the same note. `--artifacts-url`
adds a link to the pictures. The token comes from `POSTEXT_GITLAB_TOKEN`,
`POSTEXT_BITBUCKET_TOKEN` (with `POSTEXT_BITBUCKET_USER` for an API token)
or `SYSTEM_ACCESSTOKEN`. A note that cannot be written is a warning and does
not change the exit code.

`diff` compares two builds page by page and says which pages changed,
moved, came or went. `--images` shows each one before, after and with the
changes in red. `--fail-on-change` exits with status 3.

`join` adds the chapters of other books and loose Markdown files to a
book, or replaces the ones with the same number. It renames resources and
files that clash. Use `--dry-run` to see the plan and `--chapters` to
change it. From Rust use `postext::engine::join::Join`.

`html` writes one file when the output ends in `.html`. Any other path is
a folder with the page in `index.html` and its pictures and fonts in
`assets`.

### Print covers

```sh
postext-native cover book -o out/cover.pdf
postext-native cover book --print-version boards --sheet jacket -o out/jacket.pdf
postext-native cover book --zone front --dpi 150 -o out/front.png
postext-native cover book --guides --bleed-guide -o out/proof.png
```

`cover` writes the sheet of one of the versions in `production.versions`,
with the spine worked out from its pages. `--sheet` takes `cover`,
`jacket`, `endpaper-front` or `endpaper-back`. The PDF options are those
of `pdf`. A picture shows one panel, the front unless `--zone` names
another, and `--zone sheet` shows them all. `--guides` draws the trim,
the folds and the safe areas over the sheet. An unknown version, sheet or
panel is an error. From Rust use `Snapshot::cover`.

`--print-preview` paints an `image`, `images`, a `diff` or a cover with
the colours of its print, on the white of the paper. From Rust set
`ExportOptions::print_preview`. `images` paints its pages in `--jobs`
workers, and `pdf --die-line none` leaves the plate of the die out.

An `epub` ends with its weight, its heaviest files and the fee that a
Kindle store keeps for its delivery (`--marketplace com|co.uk|de|...`).
`--optimize-images` reduces the pictures to `--max-image-side` and writes
them again at `--image-quality`, and `--convert-webp` turns WebP into JPEG
or PNG. The settings are those of `epubGeneration`. From Rust read
`Publication::weight`.

A book with either `--marketplace` or `--convert-webp` is taken as one for
Kindle. The Arabic letters of its fixed pages are then outlines, which take
more room. Without them they are shown by styles that Kindle and readers
based on old Adobe software do not have, and the command says so.

Use `Postext::with_binary(path)` or set `POSTEXT_BIN` to exercise this
executable with the compatible command clients. Their default is
still the 1.x command. The 116 tests of that command that can run on
another program pass on this one.
Native publication and quality coverage are recorded in the
[conformance log](https://github.com/drnachio/postext/blob/develop/rust/migration/CONFORMANCE.md).

## Command compatibility

Install the released client with Cargo.

```bash
cargo add postext
```

```rust
let report = postext::pdf("book.postext").out("book.pdf").set("page.dpi", 300).run()?;
println!("{} pages", report.output().and_then(|o| o.pages).unwrap_or(0));
for warning in &report.warnings {
    eprintln!("{warning}"); // warning missingFont (chapters/02.md:14): …
}

let pdf: Vec<u8> = postext::pdf(std::fs::read("book.postext")?).bytes()?; // bytes in, bytes out
```

These builders drive the self-contained `postext` command line, the same
executable as `brew install drnachio/postext/postext`, `npx postext-cli` or
`pip install postext`: the layout is the Sandbox's, and the same book breaks
into the same pages. The executable of your system (185 to 230 MB, too large
for a crate) is downloaded on first use from the GitHub Release of the
crate's version, checked against the release's `SHA256SUMS` and kept in the
cache. Nothing is downloaded at build time, so offline builds and docs.rs
work.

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

The Python package uses the same cache, so the two share one download.
`postext::Download` fetches an executable ahead of time (in a Docker build
step, say). Without the default feature `download`, the crate never
downloads: it runs `POSTEXT_BIN` or an executable already in the cache.

## Commands

Every command of the command line is a builder: a function of the same name
makes it, its options are methods, `.run()` runs it with `--json` and
returns its report, and `.bytes()` returns the file instead.

| Function | Command | Report |
| --- | --- | --- |
| `pdf(book)` `.out` `.pdfx` `.profile` `.color_space` `.accessible` | `postext pdf` | `Report` |
| `html(book)` `.out` `.mode` `.assets` | `postext html` | `Report` |
| `epub(book)` `.out` `.layout` `.cover` | `postext epub` | `Report` |
| `image(book, "#1")` `.out` `.dpi` `.format` `.quality` | `postext image` | `ImageReport` |
| `images(book)` `.out` `.pages` `.pattern` `.dpi` | `postext images` | `Report` |
| `docx(book)` `.out` `.variant` `.embed_fonts` | `postext docx` | `Report` |
| `import_docx(docx)` `.out` `.into_book` `.dry_run` | `postext import-docx` | `ImportDocxReport` |
| `idml(book)` `.out` `.images` `.lines` `.spreads` `.text` `.conditions` `.fonts` | `postext idml` | `Report` |
| `import_idml(idml)` `.out` `.layout` `.links` `.document` | `postext import-idml` | `ImportIdmlReport` |
| `pack(book)` `.out` / `unpack(bundle)` `.out` | `postext pack` / `unpack` | `Report` / `UnpackReport` |
| `join(book, part)` `.part` `.chapters` `.rename` `.dry_run` `.out` | `postext join` | `JoinReport` |
| `design(book)` `.out` `.parts` `.design_name` | `postext design` | `DesignReport` |
| `info(book)` `.pages` | `postext info` | `InfoReport` |
| `check(book)` `.strict` `.preflight` `.allow_problems` | `postext check` | `CheckReport` |
| `build(book)` `.pdf` `.html` `.epub` `.images` `.docx` `.idml` | `postext build` | `Report` |

A book is a path (a `.postext` file, a book folder, a Markdown file), a list
of Markdown files (the chapters, in order), or the bytes of a `.postext`
bundle. The commands that read a book take the book options:

```rust
use serde_json::json;

postext::pdf(["01.md", "02.md"])
    .out("notes.pdf")
    .name("Notes")                                       // --name
    .config_json(&json!({"page": {"sizePreset": "A5"}})) // --config (or .config("config.json"))
    .set("bodyText.fontSize.value", 11)                  // --set, one per key
    .locale("es")                                        // --locale
    .chapters(1..=2)                                     // --chapters 1-2 (also 3, "1,3-5", [1, 3])
    .resources("img/")                                   // --resources
    .fonts("fonts/")                                     // --fonts
    .font_dir("/Library/Fonts")                          // --font-dir
    .offline(true)                                       // --offline: never download fonts
    .design("novel.postext")                             // --design: a design file (a path or bytes), or another book
    .design_parts(["page", "text"])                      // --design-parts page,text
    .composition("auto")                                 // --composition: the book's language's rules (or "es", "en-GB"…)
    .run()?;
```

`design(book).out("novel.postext").parts(["page", "text", "headings"])`
takes a book's design into a design file, and `.design(…)` puts it on any
other book. In `idml`, `.fonts(true)` is the switch that writes the font
files beside the package, not the book option.

### Reports and warnings

A `Report` has `ok`, `command`, `version`, `exit_code`, `pages`, `book`
(name, id, locale, chapters), `outputs` (`Output`: kind, path, size, pages),
`warnings` (`Diagnostic`: kind, message, severity, at, page, data),
`timings` and `raw`, the whole JSON object. `InfoReport` adds `chapters`,
`resources` and `fonts`; `CheckReport` adds `passed`, `error_count`,
`warning_count`, `contrast`, `reflow` and `preflight`; `DesignReport` adds
`name` and `parts`; `ImportIdmlReport` adds `layout`, `reason`, `chapters`,
`quality`, `fonts`, `missing_links` and `package`. Each of them dereferences
to `Report`.

### Bytes out

`.out("-")` (or `postext::STDOUT`) writes to stdout and returns the bytes in
`report.content`; `.bytes()` returns them directly (`idml` with linked
pictures or `.fonts(true)` needs a file). A book given as bytes with no
`out` comes back as bytes.

### Errors

| `postext::Error` | When |
| --- | --- |
| `Failed` | The command failed (exit code 1); `err.report()` and the failure's `stderr` say why |
| `Usage` | A wrong option or value (exit code 2) |
| `ProblemsFound` | `check` found an error (any warning with `strict`), or `import_docx` could not apply an edit (exit code 3); `.allow_problems()` returns the report instead |
| `BinaryNotFound` | No executable for this system, a failed download or checksum, or a `POSTEXT_BIN` that is not a file |
| `InvalidArgument` | Found before the run: a book given as bytes to a command that needs `out`, an empty range of chapters |
| `Timeout` | The run took longer than the client's timeout |
| `Io` | Starting the executable or writing a temporary file failed |

### One executable, many runs

`postext::Postext::new()` (or `Postext::with_binary(path)`) has the same
methods with its own executable, folder (`.cwd`), environment (`.env`),
timeout (`.timeout`) and defaults (`.offline`, `.font_dir`).
`Postext::new().run_inherit(["build", "book/", "--pdf", "b.pdf", "--watch"])`
runs any command as typed, its output on the terminal.

Each call starts the executable again.

## Docs

- API: https://docs.rs/postext
- Command line: https://postext.dev/en/docs/command-line#rust
- Source: https://github.com/drnachio/postext/tree/main/packages/postext-rust

MIT licence.
