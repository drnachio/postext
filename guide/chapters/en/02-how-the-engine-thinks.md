# How the engine thinks {#engine lead="Enriched Markdown and a declarative design configuration go in; a virtual document tree where every glyph, figure, and rule carries exact millimetre coordinates comes out. In between sits a fast pipeline that measures without touching the DOM and converges in milliseconds." summary="From inputs to four outputs: parsing, DOM-free measurement, WASM, and convergence"}

To get the most out of any tool, it helps to understand how it thinks internally. Even though Postext resolves intricate typographic constraints, its internal architecture is remarkably clean: it operates as a **deterministic pipeline** free of hidden side effects, illustrated in :ref{id="pipeline-architecture"}. Feed it the same Markdown, configuration, and fonts, and it will generate the exact same pages today, tomorrow, on your laptop, or inside a cloud build server.

That determinism transforms how teams publish. There is no opaque binary project file waiting to corrupt, and no mysterious drift between what you proof on screen and what lands at the print shop. Everything springs from a single source of truth and always flows through the same four inspectable stages: semantic parsing, exact measurement, iterative layout, and rendering.

## Separating what from how: content and configuration

The pipeline accepts three independent inputs that are never tangled together:

1. **Enriched Markdown content.** Declares structure and meaning: chapters, headings, paragraphs, lists, equations, figure citations, footnotes, index entries, exercises, and composed page blocks. Optional YAML front matter in the opening chapter provides book-level metadata such as title, subtitle, and author.
2. **Design configuration (`config`).** Encodes every visual rule of the publication: trim size, mirrored margins, font families, leading, heading and callout styles, colour palette, running heads, composed page templates, and print or Folio 3D parameters.
3. **Resources and fonts.** Vector diagrams, photographs, structured table models, videos, and font files (`.woff2`, `.ttf`, or `.otf`) that guarantee identical glyph metrics across every machine and operating system.

Keeping these three planes apart means one manuscript can become a single-column pocket paperback, a one-and-a-half-column scientific textbook, or a two-column illustrated magazine simply by swapping the configuration—without touching a single word of the prose.

:::callout{type="concept" title="An unbreakable rule of the engine"}
Every word meant for the reader lives strictly in the chapters or in resources (captions and SVG labels); the configuration holds exclusively form and layout rules. Fixing a typo or translating a book into another language therefore never touches the design.
:::

## Step 1: Semantic parsing of the manuscript

:index{term="parser (AST)"}When a chapter enters the pipeline, the **parser** walks the enriched Markdown and builds a structured flat list of blocks: headings with their attributes, paragraphs containing typed inline runs (bold, italic, code, math, chips), fenced containers (`:::callout`, `:::exercise`, `::::page`), block directives (`:::toc`, `:::index`), display equations, and footnotes.

At the same time it performs initial integrity checks: verifying that every `:ref{id="…"}` points to a declared resource or heading anchor (`{#engine}`), collecting cross-reference targets, and pairing footnote calls with their definitions. Any issue discovered never crashes composition; instead, it is logged with its exact file and line offset so the **Check** panel can jump straight to the problem.

## Step 2: Measuring text without touching the DOM

:index{term="DOM-free measurement"}Before the engine can decide where a line breaks or how many lines fit in a column, it must know the physical width of every word. In a browser, the naive approach inserts hidden text into the DOM and reads back its bounding box—triggering expensive style recalculations and layout *reflows* that stall the main thread for hundreds of milliseconds on long documents.

Postext bypasses the DOM entirely, as :ref{id="measurement-speed"} makes clear. Instead, it queries glyph metrics directly on a lightweight canvas context—the browser's own canvas or a Skia canvas library in Node and the CLI—and caches the exact advance width of every word, syllable, and space for each combination of typeface, weight, and size.

Measuring with pure arithmetic over cached metrics runs **300 to 600 times faster** than querying the DOM. It also enforces strict font readiness: if a Google Fonts family or bundled `.woff2` file has not finished loading yet, the engine waits or invalidates its cache the instant the real face arrives, eliminating deceptive late-loading shifts.

## Step 3: Optimal line breaking in WebAssembly

:index{term="WebAssembly (WASM)"}The most arithmetically intensive stage of the engine is the **optimal line breaker** (the Knuth–Plass algorithm explored in Chapter 4). While a bit-identical TypeScript implementation stands ready as an instant fallback, the core runs inside a **Rust-compiled WebAssembly module** weighing barely thirty kilobytes.

The WebAssembly module compiles asynchronously without blocking first paint and accelerates whole-paragraph breaking by two to three times, choosing the exact same break points character for character across every platform. Every broken paragraph is cached under a composite key covering its text, fonts, measure, and typographic settings, so typing inside one paragraph re-breaks only that paragraph rather than the whole chapter.

:::callout{type="figures" title="The engine in figures" placement="top"}
:::columns{count=3 breaks="2,4"}
**300–600× faster**
Measuring via canvas metrics and pure arithmetic eliminates DOM reflows and lets whole chapters typeset between two keystrokes.

**7 passes in a loop**
Structuring, measurement, line breaking, columns, floats, balancing, and vertical rhythm converge within at most five passes.

**30 KB WebAssembly**
The Rust Knuth–Plass line breaker runs at near-native speed and yields identical breaks bit for bit across all environments.

**4 outputs from 1 tree**
Canvas, HTML, PDF/X, and EPUB 3 all read the exact same coordinates from one Virtual Document Tree (VDT).

**Incremental edits**
Editing a paragraph re-typesets only its chapter and updates subsequent folios without rebuilding the entire book.

**100% deterministic**
Zero hidden state and zero viewport dependence: identical inputs always produce identical pages line for line.
:::
:::

## Step 4: Seven passes and a convergence loop

:index{term="convergence loop"}Once words and lines are measured, layout itself executes as **seven chained passes**:

1. **Content structuring:** sequences headings, paragraphs, containers, and resource references into the logical flow of the chapter.
2. **Measurement and line breaking:** breaks each paragraph into optimal lines fitted to the exact column or frame measure.
3. **Page and column assignment:** distributes blocks across pages and columns respecting margins, openers, and parity breaks.
4. **Float placement:** positions every referenced figure, table, video, or floating callout into the first eligible slot after its citation.
5. **Constraint resolution:** keeps headings attached to opening lines, removes orphans and widows, and anchors footnotes at the foot of their citing column.
6. **Column balancing:** levels facing columns using controlled stretch above headings, around blocks, and within paragraph spacing.
7. **Vertical rhythm:** snaps subsequent prose back onto the shared baseline grid after any element of non-standard height.

These passes influence one another cyclically: rescuing an orphaned heading can push a figure onto the next page, which in turn changes column balance. Postext resolves that cycle through the **convergence loop** shown in :ref{id="convergence-loop"}: place, check for conflicts, apply the lowest-cost fix, and iterate until nothing moves—capped at five passes, always retaining the lowest-penalty layout discovered.

## What happens on a single keystroke

:index{term="Web Worker"}When you type in the Sandbox, the engine never throws the entire book away. It re-parses and re-measures only the paragraph you edited, re-typesets the active chapter inside a *Web Worker* to keep the interface responsive at 60 frames per second, and updates folios, running heads, and indexes for downstream chapters only if the edited chapter's page count actually changed.

:index{term="incremental layout"}If another keystroke arrives before the previous layout finishes, the worker cancels the stale pass cooperatively and immediately processes the latest text. For long chapters, the worker also caches per-paragraph measurement tapes (`tapesKey`) and returns identical object references for untouched pages, allowing richly illustrated manuals to feel like a plain text editor without visual flicker. Whenever the edited chapter keeps its page count unchanged, downstream chapters are never even touched, keeping typing fast even in multi-hundred-page books.

## The Virtual Document Tree (VDT)

:index{term="source map"}The final output of the pipeline is the **Virtual Document Tree** (:index{term="VDT (Virtual Document Tree)"}VDT): an immutable structure of pages, columns, blocks, lines, positioned glyphs, figures, tables, decorations, and exact coordinates expressed in real physical units across the entire book. Every line also retains a source map pointing back to its exact UTF-16 character range in the Markdown; clicking any word in the live preview jumps the editor caret directly to that exact spot.

The VDT knows nothing about HTML, Canvas, or PDF. That strict neutrality guarantees that every renderer—from the browser preview and Folio 3D to the press PDF/X writer—draws the exact same book with zero export drift. Because the VDT is a plain, serialisable object, teams can inspect it in unit tests, cache it across runs, or diff it page by page in Git to catch layout regressions automatically. Any custom viewer, headless Node script, or server exporter can consume the exact same JSON tree without ever coupling itself to browser DOM APIs or headless browsers.

:::callout{type="syntax" title="Calling the engine from code"}
In any JavaScript or TypeScript application, four lines are enough to lay out a document and render a PDF identical to the Sandbox:

```js {title="typeset.js"}
import { buildDocument } from 'postext';
import { renderPdf } from 'postext-pdf';

const vdt = await buildDocument(
  markdown,
  config,
);
const pdf = await renderPdf(vdt, config);
```
:::

## Inspecting and debugging layout decisions

:index{term="debugging (check --json)"}One of the greatest advantages of an explicit virtual tree is that you can **audit every decision the engine made**. Running `postext check --json` or opening the Sandbox's **Check** panel pinpoints by page and source line whether a float drifted, a code block overflowed its box, a glyph is missing from a font, or two frames overlapped.

The VDT also exposes convergence metadata (`converged: true`), violation scores, and exact Markdown source spans, making it straightforward to run automated layout checks in CI before publishing and block any build containing overflows or broken references.

:::callout{type="try"}
Open the **Check** panel in the Sandbox and intentionally break a `:ref{id="…"}` citation in this chapter: the engine flags the error immediately and jumps straight back to the offending line in one click.
:::

That transparency sets Postext apart from black-box layout tools: every diagnostic carries its page number, severity, category, and exact Markdown offset, so editorial checks run in continuous integration just like software unit tests. Whenever an edit or translation pushes a table out of bounds, creates a loose line, or breaks a margin, the engine catches it long before it reaches a reader or the press. Teams can even gate pull requests on zero warnings so layout regressions never slip into production silently.

With the internal pipeline clear—Markdown, configuration, DOM-free measurement, optimal breaking, and the VDT—the next chapter teaches the complete vocabulary for writing clean, expressive, reusable chapters in editorial Markdown.
