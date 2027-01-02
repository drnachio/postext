# Changelog

## 2.2.0

- [#2675](https://github.com/drnachio/postext/issues/2675) adds text on
  paths for composed frames and figure labels. Use an SVG `path`,
  `pathAlign` and `pathFit` to place an editable name along a river or
  around a badge. Canvas, HTML and PDF share the same glyph positions.
  IDML page imports retain supported text paths on pages and masters.
  Thanks to @alber0905 for the examples and acceptance criteria.

## 2.1.0

- [#2560](https://github.com/drnachio/postext/issues/2560) is now checked
  on every release executable. For loose Markdown, the native CLI reports
  `bodyText.fontSzie` and `layout.guterWidth` once each, including the
  suggested spellings `fontSize` and `gutterWidth`. Run
  `postext check sample.md --config settings.json --offline --strict --json`
  to fail with exit code 3 on these warnings. The native fix shipped in
  2.0.0. Thanks to @alber0905 for the reproduction.
- The six executable builds run alongside the web package tests and
  showcase pagination. Publication verifies both results and sends the
  exact npm archives that passed the offline checks.

## 2.0.1

- The [French](https://postext.dev/fr/docs/skill) and
  [German](https://postext.dev/de/docs/skill) guides, video players and
  channel links now use [Postext Français](https://www.youtube.com/@postext_fr)
  and [Postext Deutsch](https://www.youtube.com/@postext_de). The clips keep
  their original start and end times and poster images.
- [Dependabot #2885](https://github.com/drnachio/postext/pull/2885) updates
  two development dependencies, `@isaacs/nonrecursive-glob-match` to
  1.1.15 and `ws` to 8.23.4. The workspace also updates `minimatch`
  to 11.0.33 for tools that use the newer glob API.
- The standalone HTML reader now restores shared images directly on
  cloned page elements when switching editions. It preserves literal text
  and links that happen to look like image references.
- Sessions check the interface of a supplied WebAssembly engine before
  starting it and verify that the publication module belongs to that
  build. Applications should load custom modules only from trusted sources.
- Incremental edits now follow only a record's own source positions.
  Checking long runs of colons for exercise fences takes linear time.
- Deno applications can start a JSR session without granting access to
  environment variables used by the Node.js add-on.

## 2.0.0

Postext now composes books in Rust. The web package runs the same engine
as WebAssembly. The desktop and server executables run it directly.
The 1.x TypeScript compositor is available in a source checkout for
comparison. It is absent from the npm packages, site build and native
executables. There is no runtime switch back to that compositor.

### Integrating Postext

- **Rust.** Use the [in-process SDK](packages/postext-rust/README.md)
  to open Markdown and `.postext` bytes, register resources, compose a
  book, query an immutable page tree, hit-test text, edit a revision
  and export the result. Callers may supply the fonts and keep all
  inputs and outputs in memory. Publication features are selectable.
- **JavaScript and TypeScript.** The [web API](packages/postext/README.md)
  and layout worker use a layout module and load additional writers as
  needed. The Sandbox keeps its editing surfaces and viewing modes,
  including Folio. UI, drawing and some adapters for caller-supplied
  pages and review files remain in TypeScript. The
  [mode report](rust/migration/sandbox/README.md#installed-modes-in-200)
  identifies which code runs at each step.
- **Command line and Python.** The [native command](packages/postext-cli/README.md)
  runs without an installed JavaScript runtime. Existing Rust command
  builders and Python convenience functions retain their executable
  interface. [Python sessions](packages/postext-python/README.md#in-process-sessions)
  can use a matching shared library in process.

### Changes you may see

- Text in linked frames continues across pages without losing the text
  after a manual break. A vertical frame with automatic height now fits
  the type size actually used. Markers in successive lists, spaces in
  search grids, and fallback glyphs have regression tests.
- [Anchored pictures](rust/migration/REVIEW.md#anchored-pictures-and-height-suggestions)
  use the available space after preceding text moves. Frame height
  suggestions account for centring, picture growth and exact millimetres.
- [Formula queries](rust/migration/FORMULAS.md) use the Rust module already
  used for book layout. Standalone SVG keeps letters without outlines and
  the selected foreground. Canvas draws those letters even when an equation
  consists entirely of them. A repeated label in a separate query can no
  longer invalidate the next preview. An inline request containing a
  numbered equation respects the column width supplied by the caller.
- [Standalone paragraph measurement](rust/migration/PARAGRAPHS.md)
  preserves inline notes, drawings and reference targets. It measures
  mixed-weight Arabic words and the last part of long divided words
  with their actual glyphs. Silent edge hyphens no longer add tracking.
  An overwide protected number in a CJK line now reports overflow.
  Korean words keep paired ellipses together when reusing saved breaks.
- [Book layout](rust/migration/EXIT.md#generated-books) keeps a repeated
  callout only where it was written. Figures and QR codes reserve room
  for notes. A citation in a hidden part no longer renumbers visible
  notes or adds a bibliography entry. The part title can still appear
  in an outline.
- Book previews discard obsolete results when the active book changes.
  SCORM activities keep answers with the corresponding LMS attempt.
- [Word review](rust/migration/WORD-REVIEW.md) reads large returned
  books in batches, including facsimiles with millions of XML nodes.
  It protects ambiguous fields, including unchanged line endings in
  fixed text boxes. IDML keeps editable text in narrow
  columns, including vertical Japanese. Paired classroom masters can
  switch answer marks and edition labels in InDesign. PDF print checks cover spot
  inks in SVG artwork and the placed revision of the book.
- Printed link notes in PDF keep the QR code with its text. Each code
  has its own [clickable area and accessible description](rust/migration/CONFORMANCE.md#links-on-printed-qr-codes-2878)
  when the selected profile permits links.
- The Braille text helpers and book downloads now share the Rust
  translator. French output preserves `æ` and corrects slashes, capitals
  and numbers. Spanish mixed identifiers distinguish successive letters
  from digits. [Transcription checks](rust/migration/CONFORMANCE.md#literary-braille-in-20)
  document the changes and the remaining Nemeth review.
- The [comparison with 1.x](rust/migration/REVIEW.md) records changes
  to line and page breaks, references, warnings and source positions.
  A saved pagination record from a different engine version can require
  a new layout.

### Upgrading from 1.x

1. Keep a copy of the original project, its resources and exact font
   files. Retain the source revision and resource catalogue associated
   with any outstanding Word reviews.
2. Update the Postext packages together. Deploy the web code, worker
   and WebAssembly assets from the same build. Invalidate old cached
   bundles and pagination results. For an embedded native application,
   enable the [features](packages/postext-rust/README.md#native-integration)
   needed by its output formats.
3. Compose again and check pagination, missing glyphs, preflight and
   the output in the intended reader or print workflow. Use the same
   inputs on every host. For projects that need the old output, pin the
   corresponding 1.x release and restore its assets together.

### Known limits

The [verification report](rust/migration/STATUS.md) lists unsupported
settings and the limits of each writer. In particular, check installed
font variants in InDesign. Use `--variant student --conditions active`
for a student delivery. Hidden answers remain in the master. Mixed-direction speech and joined table cells
need review with the target PDF reader. PEF schema checks and automated
Nemeth comparisons leave [certified transcription review](https://github.com/drnachio/postext/issues/2773)
outstanding.

See the [desktop checks](rust/migration/desktop/README.md) and
[performance measurements](rust/migration/BENCHMARKS.md) for the tested
applications, hardware, inputs and remaining exceptions.
