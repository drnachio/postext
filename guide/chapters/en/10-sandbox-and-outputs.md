:::part{number="IV" title="From screen to press" palette="band=#c0452f"}
10. The Sandbox and digital outputs
11. Prepress, finishes, and the 3D book
12. Professional workflows, automation, and community
:::

# The Sandbox and digital outputs {#output lead="The Sandbox brings manuscript, design controls, and six live previews into a single window. From that exact same geometric tree flow Postext's digital outputs: interactive Canvas, accessible HTML, tagged PDF with forms, and EPUB 3." summary="Sandbox workspace, the six live views, Canvas, HTML, PDF/UA, and EPUB 3"}

Even though Postext is a programmable engine built to embed inside applications or run headless on servers, the fastest way to learn it and design a book is the **Sandbox**:index{term="Sandbox"} at **postext.dev**. Nothing needs installing and no account is required: the entire engine runs locally in your browser, projects save on your own machine, and every keystroke updates the live typeset spread immediately.

Part IV moves from pure composition to finished delivery. We begin by touring the interactive Sandbox and the four digital outputs born from the same virtual tree—Canvas, accessible HTML, tagged PDF/UA with forms, and fixed or reflowable EPUB 3—before stepping onto the commercial printing press in Chapter 11.

## A visual tour of the Sandbox

As :ref{id="sandbox-ui"} illustrates, the workspace is organised into three tightly synchronised areas:

- **Activity bar (left):** houses seven focused panels—**Books** (project library, sample presets, and `.postext`, `.docx`, and `.idml` import), **Chapters** (outline and reordering), **Text** (Markdown editor with formatting toolbar, global search, and per-chapter undo), **Design** (over five hundred searchable layout controls), **Resources** (figures, tables, safe areas, and fonts), **Check** (continuous audit with one-click jump to every warning), and **Export** (single-click downloads and shareable links).
- **Synchronised editor (centre-left):** highlights Postext syntax, tracks the active chapter, and remembers caret position per file. Clicking any line in the live page preview jumps the editor caret straight to that exact sentence.
- **Six-tab viewer (right):** switches effortlessly between **Canvas**, **PDF**, **Folio 3D**, **HTML**, **EPUB 3**, and **SCORM** without losing your place in the chapter.

The viewer also offers two complementary interaction modes: **Content** mode (edit words, numbers, and references) and **Design** mode (click any heading, running head, callout box, or composed frame to open its exact settings or drag its geometry in millimetres). On phones and tablets, slide-over drawers let editors proof drafts from anywhere.

:::callout{type="concept" title="An embeddable component for your own app" placement="top"}
:index{term="postext-sandbox (React)"}The Sandbox is not a walled website: it ships as the React package `postext-sandbox`, enabling publishing portals, course platforms, and CMS tools to embed the complete visual editor with custom presets, themes, and locales without external servers.
:::

## Four digital outputs from one virtual tree (VDT)

The perennial headache of multi-channel publishing is keeping print, web, and e-book editions aligned after every last-minute edit. In Postext that divergence disappears because every renderer reads the exact same Virtual Document Tree (VDT), as :ref{id="output-targets"} summarises.

### Canvas: instant live editing

:index{term="Canvas renderer"}The **Canvas** renderer paints each page directly onto the browser canvas using exact VDT coordinates. It supports zooming up to 400%, facing-spread view, baseline-grid overlays, trim and bleed marks, and spot-ink separation previews. The same renderer generates crisp page textures for Folio 3D and renders JPEG or PNG page snapshots from automated scripts.

### HTML: frictionless web reading

:index{term="HTML renderer"}The **HTML** renderer emits clean semantic markup—encapsulated inside *Shadow DOM* when embedded in a host application—with two complementary reading modes: **page-faithful view** (preserving exact columns and spreads) and **adaptive continuous reading** (tailored to phones with reader-chosen font size and light or dark themes). In HTML, videos play inline, links work directly without generating print QR footnotes, and exercises grade interactively on the page.

### Accessible PDF (PDF/UA) and interactive forms

The `postext-pdf` package writes **PDF** binaries directly from exact VDT glyph metrics—never touching the browser's “Print to PDF” pipeline. That delivers complete control over embedded subsetted fonts (WOFF2/TrueType/OpenType to keep files lean), native SVG vectors, live internal TOC hyperlinks, PDF outline bookmarks, and sub-millimetre accuracy.

Every Postext PDF is also **accessible by default (PDF/UA-1)**:index{term="PDF!accessible (PDF/UA)"} it carries a full structure tree (`H1`–`H6`, `P`, `L`, `Table`, `Figure`), genuine reading order, document language, alt text on figures and formulas, and marks repeated running heads and TOC leader dots as artifacts so screen readers never stumble mid-sentence.

When a publication doubles as a form, lab worksheet, or exam, `:chip` marks carrying a `field` attribute compile into **native PDF AcroForm fields** (text inputs, numbers, checkboxes, dropdowns, and calculated fields that sum or average values automatically), styled identically to the book's typography.

### EPUB 3: fixed layout and reflowable e-books

The `postext-epub` package generates valid, verified **EPUB 3**:index{term="EPUB 3"} files in two complementary renditions compared in :ref{id="epub-renditions"}:

- :index{term="EPUB 3!fixed layout"}**Fixed Layout:** preserves every page, column, figure, facing spread, and comic balloon exactly as printed. Ideal for illustrated manuals, template-composed textbooks, magazines, children's albums, and comics (with panel-by-panel Guided View).
- :index{term="EPUB 3!reflowable"}**Reflowable:** emits clean semantic XHTML so readers can pick typeface, size, margins, and night mode on any e-ink reader while keeping pop-up footnotes, tables, vector maths, interactive contents, and self-grading exercises intact.

:::callout{type="try"}
Click the **EPUB 3** tab at the top of the Sandbox to inspect this guide side by side in *Fixed Layout* and *Reflowable* modes. Then open **Export** to see how every output—including the open `.postext` bundle—downloads in a single click.
:::

## Interactive forms and calculated PDF fields

:index{term="PDF forms"}Technical manuals, laboratory notebooks, administrative dossiers, and exams frequently need fields readers can complete directly on screen. With Postext you never open Acrobat after export to draw boxes manually: any `:chip` with a `field` attribute compiles directly into a native PDF AcroForm widget.

```markdown {title="form.md"}
Name: :chip[ ]{field="name"}
Units: :chip[0]{field="qty"}
Price: :chip[12]{field="price"}
Total: :chip[0]{calc="qty*price"}
```

Fields cover free text, numeric entries, checkboxes, option lists, and live calculations (`sum`, `avg`, `min`, `max`, or arithmetic expressions) that recompute automatically inside Acrobat, Firefox, and modern PDF viewers—drawn in the book's own typefaces and palette.

## Genuine accessibility with zero manual remediation

:index{term="accessibility (EAA)"}Meeting the European Accessibility Act (EAA) and **PDF/UA-1** usually consumes hours of post-export manual tagging in desktop tools. In Postext, compliance flows naturally from the semantic document model:

- Every heading level emits both its structural `H1`–`H6` tag and its matching PDF outline bookmark.
- Lists, header-scoped tables, footnotes, callouts, and figures carry native structural tags alongside their `altText`.
- Mathematical formulas and musical scores carry readable descriptions, while repeated running heads, folios, and leader dots are marked as artifacts so assistive technology reads seamlessly aloud.

## Embedding the Sandbox or viewer in your app

If you build a web platform—an editorial CMS, a technical documentation hub, or a learning portal—you can embed either the lightweight page viewer (`postext-viewer`) or the full visual editor (`postext-sandbox`) with a single React component:

```tsx {title="Editor.tsx"}
import { PostextSandbox }
  from 'postext-sandbox';

export function BookEditor() {
  return (
    <PostextSandbox
      locale="en"
      initialMarkdown={chapter}
    />
  );
}
```

The component runs entirely in the user's browser, respects the chosen locale, and lets you inject corporate presets, custom font packs, and persistence hooks into your own backend.

## Sharing live proofs and scripting page images

Beyond embedding the full Sandbox, the ecosystem provides lightweight utilities for everyday web workflows:

- **Permalinks and shared proofs:** the Sandbox opens any preset and language directly via URL hash parameters (`#preset=my-book&lang=en`), allowing editors to email a live, inspectable proof as a single link with zero file uploads.
- **Scripted page renders:** any Node, Bun, or Deno job can render covers, catalogue thumbnails, or sample spreads as JPEG or PNG at custom DPI via `postext images` or by calling `renderPage()` against a server canvas—ideal for generating bookstore previews and social cards automatically on every single release build.

:::callout{type="concept" title="Identical geometry on screen, server, and press"}
The web viewer, server rendering script, and press exporter all read the exact same VDT: a cover thumbnail rendered on your backend matches Page 1 of the printed PDF down to the pixel.
:::

## Pre-store validation before digital release

Archives built with `postext epub` include compliant OPF 3.0 manifests, XHTML navigation, accessibility metadata, and cleanly subsetted fonts ready to pass **EPUBCheck** on the first try across bookstores and libraries. Before publishing, open the generated EPUB on at least two distinct devices (a tablet and an e-ink reader) and verify zero missing `altText` or contrast alerts in the **Check** panel.

## Choosing the right output for each audience

Because all digital targets spring from the exact same layout pass, teams rarely have to pick only one format—yet knowing each target's natural sweet spot helps you deliver the best reading experience everywhere:

- **Use interactive HTML** for living documentation portals, online textbooks, and courses where readers expect instant search, clickable links, inline video playback, and live exercise grading.
- **Use tagged PDF/UA** for downloadable handbooks, regulatory reports, printable worksheets with fillable AcroForm fields, and archived documents where exact pagination and screen-reader compliance both matter.
- **Use Fixed-Layout EPUB 3** for illustrated guides, comics with Guided View, and composed textbooks on tablets, and pair it with **Reflowable EPUB 3** for prose-heavy reading on phones or e-ink screens.

Chapter 11 next crosses into physical print: PDF/X prepress, metallic spot inks, die-cuts, auto spines, and Folio 3D.
