# postext

**A programmable typesetter for the web.**

Postext typesets enriched Markdown and referenced resources. The web
package runs the Rust engine in WebAssembly, with OpenType shaping,
Knuth–Plass line breaking, TeX/Liang hyphenation, bidirectional text and
CJK composition. The native CLI and Rust library can set a book without
a browser. Use the same fonts, configuration and media on each host.

**Website:** [postext.dev](https://postext.dev/)

## Install

```bash
npm install postext
```

The main entry has no framework dependency. React (>= 18, a peer dependency) is used only by the `postext/react` subpath. The Rust session exports PDF and EPUB directly. For a supplied visual document tree, the companion packages are [`postext-pdf`](https://www.npmjs.com/package/postext-pdf) and [`postext-epub`](https://www.npmjs.com/package/postext-epub).

From a CDN, import it as a module — no build step:

```js
import { buildDocument, renderPage } from 'https://esm.sh/postext';
```

## Retained sessions

The `postext/session` entry keeps the document in Rust between edits.
In the 2.x package, use the installed engine directly. The first call
to `loadWriters()` loads the matching publication code into the same
instance. It can wait until the user chooses to export.

```ts
import { SessionLibrary } from 'postext/session';

async function publish(markdown: string) {
  const session = (await SessionLibrary.fromPackage()).session();
  try {
    session.bundledFonts();
    session.open(markdown);
    session.compose();
    await session.loadWriters();
    return session.export('pdf');
  } finally {
    session.close();
  }
}
```

In the installed web build, a layout worker can also publish the source
of a book or one chapter. The worker uses the fonts you register with it.
It leaves any current edit session open. The publication code loads on the
first export.

```ts
import { createLayoutWorker } from 'postext/worker';

async function printBook(signal: AbortSignal) {
  const worker = createLayoutWorker();
  try {
    if (!worker.printPdf) throw new Error('This worker cannot print a project');
    const { bytes, pages, diagnostics, exportDiagnostics } = await worker.printPdf({
      source: { chapters: [
        { id: 'one', title: 'One', markdown: '# One\n\nThe first chapter.' },
        { id: 'two', title: 'Two', markdown: '# Two\n\nThe second chapter.' },
      ] },
      metadata: { title: 'Two chapters' },
    }, { signal });
    return { bytes, pages, diagnostics, exportDiagnostics };
  } finally {
    worker.dispose();
  }
}
```

For one chapter use `source: { content }` with the same content and
continuation as a layout call. Supply images as a `resourceBytes` map
keyed by file ID and an ICC profile as `outputProfile` when needed. By
default only the file, page count and findings return. Ask for
`document: true` to include the composed pages. With `document: 'deferred'`
call `result.readDocument()` when needed to decode that same revision.

Use `worker.publish()` to write the same source as `'epub'` (reflowable),
`'epub-fixed'`, `'scorm'`, `'html'`, `'html-flow'`, `'idml'` or `'pdf'`. A publication opens its own session on the
worker. The result includes `epubReport` for EPUB. Its total byte count,
delivery estimate and image changes describe the returned file.

```ts
if (!worker.publish) throw new Error('This worker cannot publish a project');
const result = await worker.publish({
  format: 'epub-fixed',
  source: { chapters: [{ id: 'one', title: 'One', markdown: '# One' }] },
  metadata: { title: 'One' },
  cover: coverBytes,
});
```

Give `cover` the original image bytes. For custom fonts, list only
families licensed for redistribution in `redistributableFamilies`.
A permitted replacement in `replacements` must match the fallback
declared for the private family. Permissions last for this job only.

For an EPUB whose cover depends on the number of pages, omit `cover` and
pass `provideCover` in the second argument. That callback receives the
page count and `firstPage()`, which decodes just one page on demand. The
worker can lay out a jacket while the book waits. Return `undefined` to
use the project's usual cover, `{ bytes }` for a jacket, or
`{ bytes, showsFirstPage: true }` for an image painted from page one.
The latter keeps the catalogue image without repeating the first page
in a fixed EPUB.

For a standalone HTML reader use `format: 'html'` for fixed pages or
`'html-flow'` for reflowable text. If your project declares variants,
pass `versions: ['teacher', 'student']` to give readers a selector.
The first version opens initially. It supplies `pages` and the optional
`document`. With no `versions` the worker writes the current edition
alone. `html: { sideBySide: true }` permits multiple fixed pages per row.

For SCORM, send the complete source and select the learning units
separately. Chapter indices start at zero. A range uses UTF-16 offsets
in the original Markdown, including front matter. Omit `end` for the
rest of that chapter. A group has `children` instead of a `doc`.

```ts
if (!worker.publish) throw new Error('This worker cannot publish a course');
const course = await worker.publish({
  format: 'scorm',
  source: { chapters: [{ id: 'one', title: 'Plants', markdown: '# Plants\n\n## Roots\n\nRoots anchor the plant.' }] },
  metadata: { title: 'Botany' },
  scorm: {
    version: '1.2', layout: 'reflowable', passingScore: 60,
    items: [{ title: 'Plants', children: [{ title: 'Roots', doc: 0, range: { start: 10 } }] }],
  },
});
```

An IDML job can deliver a folder of linked pictures and editable fonts
alongside the main file. Keep the relative names in `companions` when
writing the delivery. Allow only faces you have permission to share.
The writer checks the font's embedding rights as well. Use `conditions:
'active'` (the default) for the current edition or `'all'` to include
alternate text and the condition sets for switching versions.

```ts
if (!worker.publish) throw new Error('This worker cannot publish an IDML file');
const delivery = await worker.publish({
  format: 'idml',
  source: { chapters: [{ id: 'one', title: 'Plants', markdown: '# Plants\n\nRoots anchor the plant.' }] },
  idml: { text: 'thread', lineBreaks: 'keep', images: 'link' },
  conditions: 'all', embedFonts: true, redistributableFamilies: ['Source Serif 4'],
});
const { bytes, companions, exportDiagnostics } = delivery;
```

For an application that supplies its own module, use `fromWasm`.
See [building and embedding the session adapters](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md)
for Node, browsers, workers and the current migration limits.

```ts
import { SessionLibrary } from 'postext/session';

async function firstPage(module: WebAssembly.Module, book: Uint8Array) {
  const library = await SessionLibrary.fromWasm(module);
  const session = library.session();
  try {
    session.open(book);
    session.compose();
    return session.page(0, true);
  } finally {
    session.close();
  }
}
```

When `session.capabilities().pageDesigns` is true, use
`session.pageDesign(index, false, revision)` to read section and
part ownership, artwork and reading order without requesting the body.
`session.page(index, true, true)` includes glyphs and the same design
under `page.design`. The optional `role` property gives the effective
role for running elements, including custom template names. An element's
`ordinal` points into the original slot, including any skipped siblings.
For a dedicated picture, `design.plate` gives the reserved frame,
visible `image.bounds`, final fractional `image.crop`, scale and
optional caption band. A template role alone has no picture.
With `contentInConfig`, inspect a proposed design
using `session.contentInConfig(config, metadata)` or call
`session.contentInConfig()` after composition for the active revision.

When `session.capabilities().wordDivisions` is true, use
`session.diagnostic(index, revision)` to read one finding or
`session.preflight({includeContent: true})` for the whole content
review alongside the press checks. For an insertion point within
a text block, check `session.capabilities().caretAt` and call
`session.caretAt(page, x, y, revision)`. See [interactive review](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#word-divisions-and-interactive-review).

For a compact preset, check `session.capabilities().bundleMedia` and
pass `{ bundleMedia: true }` to `open` for an archive or `openProject`
for staged files. This checks required pictures and resolves optional
video files. Leave it off for expanded editor objects.

When `session.capabilities().videoArtwork` is true,
`session.video(page, fragment, revision)` returns one video's landing
address, optional player URL, policy and poster-relative artwork.
A different kind of fragment returns null. The regular page and
fragment replies leave the QR matrix in the engine.

When `session.capabilities().markupNotices` is true, call
`session.markupNotices()` after composition for unknown fences and
apparent embeds that print as prose. Use `source.start` and `source.end`
for the original trimmed line. The method checks the current revision.

With `session.capabilities().textNotices`, `session.lineNotices()`,
`nameNotices()`, `writtenNotices()`, `contentsNotices()` and
`settingNotices()` give what a proof reader looks for: words stacked at
the edge of two lines, names that the book does not declare, converted
Markdown, parted groups of the contents and settings read in another
way.

With `session.capabilities().contentNotices`, call
`session.contentNotices()` for Markdown object conversions
and empty captions. The latter also appear in `mediaNotices()`.
With `session.capabilities().calloutOverflow` the diagnostic
`calloutOverflow` includes the last fragment's `columnIndex`
and `overflowPx`. Fix overflowing text before publication.

When `session.capabilities().mediaNotices` is true, call
`session.mediaNotices()` after composition or an edit. Each item
has a resource id and an exact source in both encodings. An inline
move reports the sheet with space left behind and how much was
unused. An unplaced mention can have a null page. See the
[media query](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#media-notices).

When `session.capabilities().referencePlacement` is true,
`session.target('fig:map', true)` adds a `location` pair and
`pageLabel` to the logical record. Use that page and fragment
to navigate to the figure, even if it shares a block with its
citation. The pair is null for a known unplaced figure. An
unknown key returns null for the whole record.

When `session.capabilities().previewGlyphs` is true,
`session.preview(edit, true)` requests the proposed lines' runs and
glyphs before a commit. Keep the second argument omitted for the
lighter metric response. Either call can return null. See the
[coordinate guide](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#preview-positioned-glyphs)
for vertical cells, baselines, inline code and proposed source ranges.

When `session.capabilities().rubyReadings` is true,
`session.readings(page, fragment, line, revision)` returns the
[line’s ruby annotations](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#reading-a-pronunciation)
with source spans, ink bounds and shaped glyphs. Read `source`
to select a base. The glyph offsets are local to the pronunciation.

When `session.capabilities().tabStops` is true,
`session.tabs(page, fragment, line, revision)` returns the
[line’s aligned fields](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#reading-aligned-fields)
with source spans, leader geometry and visual positions.

For a detached initial check `session.capabilities().paragraphOpenings`.
Read `session.opening(page, index, revision)` for the first word,
the letter and hanging line indices and any fallback notice.
The [opening guide](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#reading-or-editing-a-paragraph-initial)
explains source ranges and previews.

When `session.capabilities().contentsEntries` is true, a generated
contents row in `session.fragment(page, index)` exposes its heading
and current destination. Read `row.contents?.destination` to navigate
and `row.contents?.source` to edit the heading. Re-query after an edit.
See [contents geometry](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#following-a-contents-entry).

When `session.capabilities().composedModules` is true,
`session.module(0, 'card[2]', session.revision)` returns one module
and its source coordinates. A pending instance has no rectangle.
See [module and mark geometry](https://github.com/drnachio/postext/blob/develop/rust/crates/session/README.md#read-an-instance-or-continuation-mark).

If `session.capabilities().idmlImport` is true, use
`session.idmlMembers(bytes)` to list a delivery and
`session.openIdml(bytes, { document: 'Shop/Title.idml' })` to open a
selected book directly. Omit the options for a single document.
Review `result.idml.report` before accepting the conversion.

After composition, `session.export('idml')` returns editable InDesign
pages as a `Uint8Array`. Set `{ idml: { images: 'link' } }` to collect
pictures separately. Read their relative names with `session.companions()`
and retrieve the bytes with `session.companion(index)`.

## Starting the 2.x web engine

On a browser main thread, await `initLineBreaker()` once before using
`buildDocument`, `hyphenateText` or `hyphenateByDictionary` synchronously.
The returned boolean indicates whether the engine started. Keep the
packaged `postext.wasm` asset available beside its loader. The asynchronous
`buildDocumentAsync` starts the engine on demand.

`loadWordLists()` prepares Thai, Lao, Khmer and Myanmar segmentation.
Await it before calling `wordListBreaks` for final results. During browser
startup that function may return provisional `Intl.Segmenter` boundaries.
The returned positions are UTF-16 offsets. Dictionary overrides on the
standalone API do not affect a retained document session.

After a build, standalone hyphenation uses that document's dictionary,
exceptions and limits. To reuse layout while returning independent pages,
pass the same `createMeasurementCache()` result as the third argument of
`buildDocument`. Call `clearMeasurementCache()` to invalidate the measurements.
For an editor, pass `{ tapes: createLayoutTapes() }` once and reuse the options
object on successive calls. Treat the returned pages as immutable and
replace the resource list when the assets change. One foreground session
is retained, with an active editor taking priority over cache-only calls.

## Quick Example

```ts
import { buildDocument, registerResourceImage, renderPage } from 'postext';
import type { PostextConfig, PostextContent } from 'postext';

const content: PostextContent = {
  markdown: '# My Article\n\nThe harbour, shown in :ref{id="harbour"}, was rebuilt in 1854.',
  resources: [
    {
      id: 'harbour',
      typeId: 'figure',
      kind: 'bitmap',
      caption: 'The harbour at dawn.',
      altText: 'Fishing boats moored in a small harbour',
      createdAt: 0,
      updatedAt: 0,
      bitmap: { fileId: 'harbour.jpg', format: 'jpeg', width: 1600, height: 1000 },
    },
  ],
};

const config: PostextConfig = {
  page: { sizePreset: '17x24', dpi: 150 },
  layout: { layoutType: 'double', gutterWidth: { value: 0.75, unit: 'cm' } },
  bodyText: { fontFamily: 'EB Garamond', fontSize: { value: 9, unit: 'pt' } },
  headings: { fontFamily: 'Open Sans' },
  locale: 'en-us',
};

// Fonts before layout: text measured with a fallback font breaks differently.
await Promise.all(['16px "EB Garamond"', 'bold 16px "Open Sans"'].map((f) => document.fonts.load(f)));

// Images are registered by `fileId`, out of band.
const img = new Image();
img.src = '/images/harbour.jpg';
await img.decode();
registerResourceImage('harbour.jpg', img);

const doc = buildDocument(content, config);
document.body.append(...doc.pages.map((page) => renderPage(page, doc)));
```

`buildDocument` returns the Virtual Document Tree (VDT): every page, column, line and figure with its coordinates. The renderers only paint it.

## API at a glance

| Export | What it does |
|---|---|
| `buildDocument(content, config?)` | Lays the content out and returns the VDT (`VDTDocument`). |
| `buildDocumentWithFonts(content, config?, options?)`, `prepareFonts(content, config?, options?)` | Load the faces the document sets, then lay it out (or only load them). See [Fonts](#fonts). |
| `renderPage(page, doc)`, `renderPageToCanvas(page, doc, canvas, { scale? })` | Paint one page on a canvas. |
| `renderToHtml(doc, options?)` | Absolutely positioned HTML for the pages. Pages are transparent unless you pass `background`. |
| `renderToPdf(doc, { fontProvider })` | From `postext-pdf`: a print-ready, tagged PDF. |
| `initMathEngine()` | Starts standalone formula conversion on the shared Rust module. Await it before `renderMath()` and `texToMathML()`. Before initialization `renderMath()` returns a placeholder. |
| `registerResourceImage(fileId, image)` | Supplies the decoded image of a bitmap or SVG resource to the canvas renderer. |
| `findLooseLines(doc)`, `drawLooseLines(ctx, page, doc)` | The loose justified lines, as data or painted over a page. |
| `openBundle`, `createBundle`, `buildBundle` | Read, write and lay out `.postext` books. |
| `mergeConfigLayers`, `leastConfigOverride`, `commonConfig` | A book in several languages: general settings plus a per-language override, merged field by field, and the override that keeps only what a language sets differently. |
| `attachExercises(root, options?)`, `EXERCISE_SCRIPT` | Make the `:::exercise` blocks of `renderToHtml`'s output answerable (Check, Show solution, Try again, answers kept per book), with `store` and `onResult` for a host that records the results. `EXERCISE_SCRIPT` is the same code as a standalone script. |
| `rangeRects`, `caretRect`, `caretAt`, `wordAt`, `blockAt` (`postext/geometry` adds the pieces) | A range of the Markdown on the pages as rotated rectangles, the caret of an offset, and the offset, word or block under a page point, on turned frames, right-to-left and vertical pages too. |
| `textAnchor`, `resolveAnchor`, `applyEdits`, `layoutAnnotations`, `paintAnnotations`, `annotationsSvg`, `annotationAt` (`postext/annotate`) | Anchors that survive revisions, edits that carry them along, and annotation marks laid out over the text, painted or written as SVG, and found under a point. |
| `createViewer(container, options)` | From [`postext-viewer`](https://www.npmjs.com/package/postext-viewer): an embeddable page viewer with selection as Markdown ranges, marks and host layers; `<PostextViewer>` in `postext-viewer/react`. |
| `renderToScorm(docs, options)` | From `postext-scorm`: a SCORM 1.2 or 2004 package for a learning platform, its exercises reporting their scores. |
| `createLayoutWorker()` (`postext/worker`) | Runs the layout in a Web Worker, with cancellation. Works from esm.sh too. |
| `createLayout(content, config?)` (`postext/react`) | A React component that lays the content out and shows its pages. |
| `readDocx`, `analyzeDocx`, `wordToPostext`, `wordStyleTracking`, `applyStyleTracking` (`postext/word`) | Read a Word `.docx` and report its quality, turn it into Markdown chapters with its styles mapped, and carry the character spacing of Word styles onto the book's styles. |
| `semanticDocx`, `facsimileDocx`, `planWordFonts`, `isExportedDocx`, `applyDocxEdits`, `rebuildExportMap` (`postext/word`) | Write a book as an editable Word file, with the content alone (`design: 'plain'`) or set in the book's design with its fonts embedded, or as a page facsimile whose text boxes match the PDF, and bring the corrections made in Word or Google Docs back into the Markdown and the resources. Google Docs saves the file without its export map: `rebuildExportMap` writes the map again from the book, and `applyDocxEdits` takes it as `rebuilt`. |
| `idmlDocument` | From [`postext-idml`](https://www.npmjs.com/package/postext-idml): write the laid-out pages as an InDesign (IDML) package: native page items, process swatches, one story per composed frame or chain of frames, form fields, pictures embedded or linked. |
| `postext/writer` | What a page-faithful writer outside the engine reads beside `pageDisplayList`: the styles a block was resolved with, colours and font strings as the engine reads them, picture sizes. `postext-idml` is written on it. |

The resolvers (`resolve*Config`), strippers (`strip*Defaults`), `DEFAULT_*` constants and every type are exported as well. The ICC output profiles of print production ship in the package as `postext/icc/<id>.icc`. See the [configuration reference](https://postext.dev/en/docs/configuration) and the [document format](https://postext.dev/en/docs/document-format).

## Content

`PostextContent` is the input:

| Field | Type | Description |
|---|---|---|
| `markdown` | `string` | Enriched markdown: headings, lists, code blocks, `[^id]` footnotes, `[@key]` citations, `:ref{id="…"}` references, `::resource{id="…"}` embeds, `:::callout`, `:::exercise`, `:::verse`, `:::part`, `:::toc`, `:::index`, `$…$` math, music fences, … |
| `resources?` | `Resource[]` | Bitmaps, SVGs, tables and videos, referenced by `id` from the markdown. Binary payloads (pictures, a video's poster and own file) are referenced by `fileId`; tables carry their model inline. |
| `metadata?` | `DocumentMetadata` | Title, author and dates (also read from the markdown's YAML frontmatter). |
| `continuation?` | `LayoutContinuation` | Counters, page numbering and parity carried over from the chapters before, for a book laid out chapter by chapter. |
| `outline?` | `OutlineEntry[]` | The book's outline, for a `:::toc` in a chapter laid out on its own. |
| `citations?` | `CitationContext` | The chapter's share of its book's citations, so a chapter laid out on its own numbers them as in the whole book. |
| `laterPageIds?` | `Record<string, number>` | The page fences of the chapters after this one, for a composed-page frame that continues its story there. |
| `notes?` | `PostextNote[]` | Accepted, but the engine does not read it: notes are written in the markdown (below). |

Footnotes are written in the markdown: a `[^id]` marker where the note is cited and a paragraph that opens with `[^id]:` for its text. Each note is set at the foot of the column that cites it; `footnotes.placement: 'chapterEnd'` gathers them after the chapter instead. See [Footnotes](https://postext.dev/en/docs/document-format-notes-references#footnotes).

External links (`[text](https://…)`) stay links in every output. On a printed page `links.print` shows where they lead: `'inline'` sets the address in parentheses after the link text, and `'notes'` adds a note, numbered and placed with the footnotes, that prints the address, a QR code that opens it, or both (`links.show`). See [Links in print](https://postext.dev/en/docs/configuration-notes-references#links-in-print).

## Fonts

postext measures text with the browser's canvas, so the document's web fonts must be loaded before layout. `await buildDocumentWithFonts(content, config)` does both: it loads every face the configuration and the text ask for, lays the document out, and lays it out again when the pages used a face that was missing. `await prepareFonts(content, config)` only loads them, before a `buildDocument` of your own. Both load the faces the page declares (an `@font-face` rule, a `FontFace` you added) and take a `resolve(family, weight, style)` option that hands over the files of the rest.

Measured widths follow the faces. When a face arrives after a build, the engine drops what it measured in that family and the next build measures it again, with no call from you; up to 1.24 that took `clearMeasurementCache()` and a second build. `doc.contentWarnings` lists a face that was measured with a fallback as `fontFallback`. A layout worker has its own font set; send it the font files with `registerFonts`.

## Bundles (`.postext` files)

A `.postext` file is a whole book (manifest, chapters, resources and fonts) in one zip: the format the [Sandbox](https://postext.dev/en/sandbox) exports and imports. Open one and render it, or write one from your own document:

```ts
import { openBundle, loadBundleFonts, registerBundleImages, buildBundle, renderPage, createBundle } from 'postext';

const bundle = await openBundle(await file.arrayBuffer());
await loadBundleFonts(bundle);
await registerBundleImages(bundle);
const docs = buildBundle(bundle);                 // one VDTDocument per chapter
const canvas = renderPage(docs[0].pages[0], docs[0]);

const { bytes } = await createBundle({ name: 'My Book', chapters: [{ markdown: '# One\n\n…' }], config });
```

See [Bundles](https://postext.dev/en/docs/configuration-bundles#bundles-postext-files) for the full API, the PDF adapters and live examples.

## Architecture & Dependencies

`postext` has **zero runtime npm dependencies**. Its core algorithms live in a unified Rust workspace compiled to WebAssembly (`postext-wasm`, bundled inside the package) with an optional native Rust N-API addon (`postext-native` + Rayon parallelism) on Node and the CLI:

- **OpenType shaping & font-file measurement** — `rustybuzz` + `ttf-parser` (`postext-shaping`, `measureWithFontFiles`) and built-in DOM-free text measurement (`postext-measure`).
- **Typography & script engines** — Knuth–Plass line breaking (`postext-linebreak`), TeX/Liang hyphenation (`postext-hyphen`), Southeast Asian word segmentation (`postext-wordseg`), Unicode 18 BiDi (`postext-bidi`), Arabic kashida (`postext-kashida`), and CJK horizontal/vertical composition.
- **Parsing, layout & codecs** — Enriched-Markdown parser (`postext-parse`), layout/VDT kernels (`postext-layout`), 3D CMYK color LUTs (`postext-colorlut`), DEFLATE/zlib/PKZIP (`postext-compress`), and pure-Rust WOFF2 decoding (`wuff` + `brotli-decompressor`).
- **Bundled / optional capabilities** — Rust TeX layout, SVG, MathML and editable Office Math, `harfbuzz-subset.wasm` (variable-font instancing), and optional peer dependencies for `react` (`postext/react`), `verovio` (music notation), and `speech-rule-engine` (accessible math speech).

## Full Documentation

Visit [postext.dev](https://postext.dev/) for the full documentation, project vision, architecture, and roadmap. For contributing guidelines, see the [GitHub repository](https://github.com/drnachio/postext).

## License

MIT. The Rust math engine uses data derived from [MathJax](https://github.com/mathjax/MathJax-src) and [mhchemParser](https://github.com/mhchem/mhchemParser) under the Apache License 2.0. Cyrillic outlines come from New Computer Modern under the GUST Font License. See `dist/math/THIRD_PARTY_LICENSES.txt` in the package for attribution and licence texts.
