:::part{number="I" title="Foundations" palette="band=#2b4acb"}
1. What Postext is and why it exists
2. How the engine thinks
3. Writing in editorial Markdown
:::

# What Postext is and why it exists {#por-que lead="Print typography spent five centuries perfecting the craft of readable pages, whereas the web evolved to build responsive interfaces. Postext bridges both worlds: it turns enriched Markdown into books, magazines, and manuals set to true editorial standards." summary="The divide between web interfaces and print pages, and how Postext bridges it"}

Postext is an **open-source editorial layout engine** that brings the classic craft of book typography directly to the browser and the command line. Its core premise is simple and liberating: you write your content in enriched Markdown:index{term="enriched Markdown"}, describe the visual design through a declarative configuration:index{term="configuration"} object, and let the engine compute the exact geometry of every page in real physical units—millimetres and typographic points.

From that single layout calculation, Postext produces four coherent outputs: a live interactive canvas preview, a semantic HTML edition for web reading, a press-ready PDF, and an EPUB 3 e-book. What you inspect on screen while editing matches line for line, break for break, and margin for margin what goes to the printing press.

This guide is its own live demonstration. Nobody dragged a figure into a corner by hand or typed page numbers into the table of contents. The five-colour part dividers, the drop caps opening every chapter, the running heads, the vector diagrams, the lettered comic strip, the engraved musical score, and the interactive exercises all flow from one self-contained `.postext` archive.

:::callout{type="try" placement="top"}
Open the **Text** panel in the Sandbox, choose this first chapter, and add or delete a sentence in this paragraph. Watch the page re-typeset in milliseconds, the facing columns level themselves again at the foot, and every folio in the table of contents update automatically without manual intervention.
:::

If you prefer a quick visual overview before diving into the details, :ref{id="postext-showreel"} walks through how the engine works and what it produces in two minutes. In the Folio 3D view the video plays directly on the page itself; in print, scanning the QR code opens it immediately.

Everything you will encounter across these pages — from a quiet paperback novel to illustrated manuals, magazines, comics, and interactive courses — obeys the same clear discipline: clean semantic text on one side, declarative typographic rules on the other.

## Two different crafts: building interfaces and setting pages

:index{term="CSS and editorial layout"}Modern CSS is extraordinary for building web applications. Flexbox, Grid, and container queries give developers remarkable control over dashboards, forms, and fluid layouts that adapt gracefully to any screen size. Yet designing an interactive interface and typesetting a book are fundamentally different problems, as :ref{id="web-vs-editorial"} illustrates at a glance.

In a web interface, the viewport rules: the reader scrolls through an unbounded stream and each component reacts locally to its parent container. In an editorial publication, by contrast, **the page has fixed physical boundaries**. Every sheet carries a strict trim size, margins that respect the spine and outer trim edge, and a sequence of columns where running prose, illustrations, tables, and footnotes must coexist cleanly without colliding.

:::callout{type="concept" title="The golden rule of editorial layout"}
Inside a book, no layout decision is ever local. Shifting a figure down by three lines alters column balance, moves a footnote, changes a page break, and updates an entry in the analytical index twenty sheets earlier.
:::

When teams attempt to typeset books, technical manuals, or long reports using CSS alone, they run into structural limitations that :ref{id="feature-comparison"} summarises side by side:

1. **Content-aware balanced columns.** CSS multi-column rules split text mechanically without knowing whether a heading sits stranded at the foot, a floating figure is waiting for a slot, or space above a subheading could absorb a fraction of a line so facing columns finish level.
2. **Whole-paragraph line breaking.** Browsers break lines greedily: they pack as many words as fit on the first line, stretch its word spaces, and move on without looking back. A skilled typesetter weighs the entire paragraph at once to keep spacing even and prevent distracting white rivers.
3. **Real control over orphans, widows, and runts.** Leaving the opening or closing line of a paragraph stranded across a column break disrupts reading rhythm, and leaving a lone short word dangling on the final line (a *runt*) spoils the visual weight of the paragraph.
4. **A shared baseline grid.** In any well-made publication, lines in the left and right columns sit at the exact same vertical height, locking both sides of the gutter—and both sides of the printed sheet—into calm visual register.
5. **Complete book apparatus.** Running heads that update automatically with each chapter, folios in Roman or Arabic sequences, parity-aware chapter openings on odd or even pages, footnotes anchored to the citing column, and self-numbering tables of contents. Even when you insert an entire new chapter near the front of a manuscript, every folio, header, cross-reference, and index entry recalculates immediately with zero manual repagination.

:::callout{type="quote" placement="top"}
_Editorial typography is a global constraint-satisfaction problem. Browsers were given a superb language to style individual boxes, but never an engine to balance an entire book._
:::

## How Postext compares with traditional publishing tools

:index{term="InDesign (.idml)"}It is natural to ask why you would not simply reach for a word processor, Adobe InDesign, or LaTeX. Each of those tools excels within its own sphere, yet each was built for an earlier era under assumptions far removed from modern web workflows, as :ref{id="tools-comparison"} compares:

- **Word processors** make drafting approachable, but their typographic control is shallow and any significant edit to a chapter sends figures, tables, and page breaks drifting unpredictably across the document.
- **Adobe InDesign** remains the desktop benchmark for print studios, but it demands painstaking page-by-page manual touch-ups, locks content inside desktop binary or package files, and cannot be embedded inside a web application or driven cleanly from a modern codebase.
- **LaTeX** delivers unmatched academic and mathematical typesetting, yet its macro syntax is steep for non-technical authors, its toolchain lives outside the browser, and sharing or visualising custom editorial templates across teams remains cumbersome.

Postext bridges both traditions: it embeds the proven editorial rules that made TeX and professional desktop publishing enduring, packaged as a **lightweight JavaScript and WebAssembly library** that runs natively in the browser, in Node or Bun, or from a single standalone command-line binary.

## Five centuries of craft inside a modern engine

The rules Postext enforces are not arbitrary technical quirks; they distil centuries of reading ergonomics. The human eye tracks lines most comfortably between 45 and 75 characters—which is why this guide uses two columns rather than stretching sentences across the full 170-millimetre text area. Justified prose likewise needs an even typographic colour free of vertical cracks, and an illustration belongs *after* the sentence that introduces it, never awkwardly ahead of it.

For generations, compositors enforced those conventions by hand in the print shop. In 1978, Donald Knuth brought optimal whole-paragraph breaking into software with TeX. Postext carries that heritage forward across the entire book: from cross-references and multi-page split tables to comics, musical notation, interactive workbooks, and press-ready PDF/X production.

## How this guide is organised and who it serves

This guide unfolds in **five progressive parts** so you can read straight through or jump straight to your workflow:

- **Part I · Foundations** explains why Postext exists, how its deterministic pipeline operates, and how to author clean manuscripts in enriched Markdown. By the end of Chapter 3 you can write complete books.
- **Part II · The typographic craft** builds outward from small to large: line and paragraph composition, page grids and balanced columns, figures and callouts, and multilingual book architecture.
- **Part III · Beyond running text** demonstrates live composed pages driven by templates, engine-lettered comic strips, engraved musical scores, and self-grading exercises.
- **Part IV · From screen to press** covers the interactive Sandbox, digital outputs, professional PDF/X prepress, Folio 3D physical simulation, and automation with the CLI, Word, InDesign, and AI agents.
- **Part V · Integration and development** walks engineering teams through embedding `postext-viewer`, querying UTF-16 geometry, preserving anchors and annotations across revisions, on-page editing, and running in Node and production.

If you work in a **publishing house**, one source file produces press PDF/X, web reading, and EPUB 3 without parallel maintenance. If you write **courses or technical manuals**, formulas, highlighted code, tables, and exercises flow cleanly onto every page. If you are a **developer**, a few lines of TypeScript bring real book layout into your product. And if you are a **designer**, you declare the rules once and watch them hold consistently across hundreds of pages.

:::callout{type="note" title="What Postext is not trying to be"}
Postext does not replace CSS for application UIs, nor is it a freehand drawing canvas where every text frame is dragged manually. Its strength comes from keeping **content** (in Markdown) strictly separate from **form** (in configuration), so every edit or redesign propagates effortlessly through the entire book.
:::

## What you need to get started today

You do not need to install heavy desktop software or configure a complex build environment to typeset your first publication. Two immediate entry points fit whichever workflow you prefer:

- **In the browser:** open **postext.dev**, launch the Sandbox, and edit this very guide or start a blank project from the **Books** panel. Everything saves locally in your browser and exports to PDF, EPUB, or `.postext` with no sign-up required.
- **From your terminal:** install the standalone `postext` binary (or run `npx postext-cli`) to compile folders of Markdown chapters in under a second, watch live edits with `--watch`, or wire automated book builds directly into your Git repository.

Better still, any project started in the browser downloads as an open `.postext` archive, versions cleanly in Git inside your favourite code editor, and opens right back in the Sandbox whenever you want to refine the visual design.

## What you will master by the end of this guide

By the final page you will know how to draft clean enriched Markdown manuscripts, choose balanced page geometry, govern floating figures, split tables, composed pages, comics, and exercises, and deliver validated files for both digital reading (HTML and EPUB 3) and professional offset press (PDF/X).

If you are also embedding Postext inside a web application or server pipeline, you will master the interactive viewer, bidirectional UTF-16-to-pixel geometry, revision-resilient anchors, live on-page editing, and production performance and security budgets.

In the next chapter we lift the hood of the engine to trace step by step how plain text and declarative configuration become a deterministic geometric tree feeding screen, web, and print with identical precision.
