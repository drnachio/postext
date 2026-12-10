:::part{number="V" title="Integration and development" palette="band=#4a3b7c"}
13. Integrating Postext into your application
14. Geometry, anchors, marks, and on-page editing
15. Servers, pipelines, and going to production
:::

# Integrating Postext into your application {#integracion lead="Postext is not only a visual sandbox or command-line tool: it is a modular TypeScript engine built to embed genuine book pages inside editorial CMS platforms, reading apps, educational portals, and automated publishing pipelines." summary="Markdown and UTF-16 model, packages and entry points, loading books, Web Workers, and postext-viewer"}

:index{term="integration!architecture and viewer"}So far we have approached Postext as authors, book designers, and prepress specialists. Many teams, however, build their own products on top of the engine: an editorial CMS where authors and copyeditors proof live galleys, a digital library where readers highlight passages and keep notes intact across editions, or a learning platform rendering interactive textbooks straight from a database.

Part V is written for engineers building those systems. Over the next three chapters we walk through how the official packages fit together, how to load books and fonts without stalling the UI, how to map clicks back to exact text offsets, and how to ship to production with predictable performance and security budgets.

## Two product families and one crisp boundary

Although teams build remarkably varied applications on Postext, almost every integration falls into one of two profiles:

- **Editorial and review platforms.** A CMS or copyediting workbench where multiple roles draft, annotate, and approve manuscripts. Teams need real page proofs, text selection to leave margin notes or propose inline replacements, and annotations that survive chapter rewrites.
- **Reading and study apps.** A digital reader, online course portal, or library displaying finished editions. Readers toggle single-page and spread views, highlight passages in colour, keep a side notebook, and resume reading right where they left off.

Both product families share the exact same packages because the API keeps an intentionally crisp boundary of responsibility, mapped in :ref{id="dev-integration-arch"}. **Postext owns typesetting, geometry, and painting; your application retains complete ownership of business logic.**

You will never find user accounts, permission tables, approval states, or comment threads inside an official package. Your application persists domain records in its own database and translates them into four primitives the engine understands natively: a Markdown **range**, a context-carrying **anchor**, a visual **annotation**, and a text **edit**.

:::callout{type="concept" title="Two golden rules of the integration model"}
**1. Markdown is your source of truth.** Each chapter lives in your own storage alongside configuration, fonts, and resources. Every response from the engine maps back to that original string.

**2. Ranges are per-chapter UTF-16 offsets.** A range takes the form `{ start, end }` with `end` exclusive, zero-indexed, and counting front matter. Calling `markdown.slice(start, end)` always yields the exact characters. Always store the chapter ID alongside every range.
:::

## Packages, entry points, and installation

The core (`postext`) and the page viewer (`postext-viewer`) publish in lockstep on npm and on JSR (`@postext/postext` and `@postext/viewer`). Because the viewer declares `postext` as a peer dependency, install both together so your bundle resolves **one shared module instance** in memory.

That single-instance rule matters: `postext` holds its decoded image registry, font tracking, and caches per module instance. If a package manager duplicates `postext` under two paths, the viewer will not see images registered by your app code. With npm or Bun install from npm; Deno and pnpm resolve one copy cleanly from JSR, and on *esm.sh* append `?deps=postext@<version>` to the viewer import.

Each package exposes fine-grained entry points so you load only what you use, summarised in :ref{id="dev-entrypoints"}.

:::callout{type="syntax" title="Minimal bootstrap with fonts and viewer"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## Loading books, fonts, and images

:index{term="VDT (Virtual Document Tree)"}Every geometry query, annotation pass, and renderer consumes the `VDTDocument` from `buildDocument()`. The call is synchronous and resilient: whenever a citation is broken or a font is absent it applies a safe fallback and records a structured warning on `doc.contentWarnings` with kind, page number, and Markdown offsets.

For `.postext` archives, the `postext/bundle` module handles the complete lifecycle. Calling `openBundle()` unpacks the ZIP, runs `migrateConfig()` if the manifest comes from an older schema, and returns chapters, configuration, resources, files, and locale. Next, `loadBundleFonts()` and `registerBundleImages()` prepare fonts and artwork, and `buildBundle()` composes all chapters in sequence. In reverse, `createBundle()` packs your database records into a valid `.postext`.

### Fonts ready before measurement and image registration

During layout, Postext measures words against whichever font faces are loaded right now; if a typeface is still downloading, it measures with a system fallback and produces wrong line breaks. Call `prepareFonts()` with a `resolve` loader—fetching only the families, weights, and `unicode-range` subsets actually needed—or use `buildDocumentWithFonts()`, which resolves fonts and re-typesets automatically if a missing face is discovered. Subscribe to `onFontsChanged()` to catch late-arriving faces.

During layout, images only need their declared pixel dimensions; when painting to canvas, register decoded assets via `registerResourceImage()` or `registerSvgImage()`. If an image finishes loading after first paint, call `viewer.repaint()`.

### Chaining chapters and laying out in a Web Worker

:index{term="Web Worker"}In multi-chapter books, avoid re-typesetting every chapter after an edit: lay out only the active chapter while passing `continuation` (prior page count, parity, and counters) plus the book's `outline` (headings and TOC targets). That keeps folios, running heads, and cross-references accurate without paying full-book layout cost. Whenever the active chapter keeps its page count unchanged, downstream chapters never even need to rebuild—saving hundreds of milliseconds on book-length manuscripts while preserving exact spread symmetry.

To keep the main thread responsive on long chapters, `postext/worker` ships `createLayoutWorker()`, moving layout off-thread with two key optimisations built for long books:

- **LRU cache via `cacheKey`:** retains the eight most recently built chapters so jumping back between sections is instantaneous.
- **Per-paragraph tapes via `tapesKey`:** caches paragraph measurement tapes and returns identical page object references for untouched pages, speeding up viewer repaints dramatically.

Remember that a Web Worker cannot read fonts loaded on the main page: transfer font faces explicitly via the worker's own `prepareFonts()` or `registerFonts()`. Images are only needed during canvas painting and never need sending to the worker.

:::callout{type="note" title="Never normalise Markdown behind the engine's back"}
Every offset counts UTF-16 code units against the exact string passed to the engine, including `\r` carriage returns and non-BMP characters (two units each). If your backend rewrites line endings or applies Unicode normalisation on save, stored anchors will drift: normalise once on ingest.
:::

## The page viewer (`postext-viewer`)

The `postext-viewer` package mounts an accessible, scrollable book viewer inside any HTML container carrying an explicit height (such as `height: 80vh`, or `flex: 1; min-height: 0` inside Flex or Grid). So a 600-page volume uses the same RAM as a six-page chapter, it paints only visible pages plus an `overscan` buffer above and below (two pages by default), freeing canvases as sheets scroll out of view.

Display options update live by calling `setOptions()` without recreating the viewer: `zoom` (`'fit-width'`, `'fit-page'`, or a numeric factor), `trim: true` (hides bleed and crop marks while preserving coordinates), `spread: 'facing'` (paired book spreads respecting binding side), and `labels` (localised accessible UI strings).

When a fresh layout arrives, `setDocument()` diffs pages one by one: unchanged pages never flicker or unmount overlays, while changed pages paint off-screen onto a staging canvas and swap cleanly without nudging scroll position.

### Events, custom layers, and framework wrappers

Subscribing via `viewer.on()` delivers each gesture mapped cleanly to Markdown ranges. Two selection events serve separate roles: `selectionchange` fires while dragging (handy for toolbar buttons), while `select` fires once on release or double click (ideal for popovers). Set `controlledSelection` to `true`, or call `preventDefault()` on `selectionrequest`, to clamp or reject any selection. Other core events include `click`, `hover`, `annotationclick`, `pagechange`, `zoomchange`, and `documentchange`.

With `addLayer()`, you attach custom per-page canvas drawing (`paint`) or DOM overlays (`mount` and `update`) that mount and clean up automatically alongside the sliding painted window. For React, `postext-viewer/react` exports `<PostextViewer>`, synchronising props and listeners without tearing down the viewer instance; in Vue, Svelte, or Angular simply mount onto a ref element and call `destroy()` on unmount.

## Building reading and study apps

Teams building digital readers or study platforms assemble these same primitives into three clean patterns:

1. **Snap to whole words.** Inside `select`, expand ranges via `wordRangeAt()`—with full Chinese and Japanese word segmentation—and skip events tagged `source === 'api'` so programmatic updates never loop.
2. **Floating highlight bar and notebook.** Combine `rangeRects()` with `pageToClient()` to anchor a colour toolbar beside the chosen passage, repositioning it on `scroll` and `zoomchange`. From a side notebook, call `revealAnnotation()` to scroll smoothly to any note while reading `pageLabel` for the true printed folio (including Roman numerals).
3. **Resilient reading position.** In static editions, store `scrollPosition` (`pageIndex` and `fraction`). When positions must survive revised text, pair `caretNear()` with an empty anchor and restore via `revealOffset()`.

If your application paints its own pages or needs full revision-resilient marks and on-page editing, Chapter 14 dives into geometry, anchors, annotations, and the turnkey page editor.
