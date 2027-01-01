<p align="center">
  <a href="https://postext.dev/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="apps/web/public/brand/readme-banner-dark.png" />
      <source media="(prefers-color-scheme: light)" srcset="apps/web/public/brand/readme-banner-light.png" />
      <img src="apps/web/public/brand/readme-banner-dark.png" alt="Postext — Open-source typesetting engine: a programmable typesetter for the web and for print" width="100%" />
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://www.npmjs.com/package/postext"><img src="https://img.shields.io/npm/v/postext" alt="npm version" /></a>
  <a href="https://jsr.io/@postext/postext"><img src="https://img.shields.io/jsr/v/@postext/postext" alt="JSR" /></a>
  <a href="https://pypi.org/project/postext/"><img src="https://img.shields.io/pypi/v/postext" alt="PyPI" /></a>
  <a href="https://crates.io/crates/postext"><img src="https://img.shields.io/crates/v/postext" alt="crates.io" /></a>
  <a href="https://github.com/drnachio/postext/actions/workflows/ci.yml?query=branch%3Amain"><img src="https://img.shields.io/github/actions/workflow/status/drnachio/postext/ci.yml?branch=main&event=push&label=tests" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
</p>

<p align="center">
  <a href="https://postext.dev/">Website</a> ·
  <a href="https://postext.dev/en/docs">Documentation (12 languages)</a> ·
  <a href="https://postext.dev/en/sandbox">Live Sandbox</a> ·
  <a href="https://postext.dev/en/cookbook">Cookbook (232 recipes)</a> ·
  <a href="https://github.com/drnachio/postext/wiki">Wiki</a> ·
  <a href="https://discord.gg/CSzm6hr8YD">Discord</a>
</p>

Postext brings five centuries of print typesetting discipline to modern software. Hand it semantic Markdown (enriched Postext Markdown or standard GitHub-Flavoured Markdown), declared figures and tables, and a clean JSON design manifest — Postext applies Knuth–Plass justification, balanced columns, orphan/widow prevention, floating figures, running heads, footnotes, citations, and indexes to produce publication-grade **Canvas**, **HTML**, **PDF (PDF/UA & PDF/X)**, **EPUB 3**, **SCORM**, **Word (`.docx`)**, **InDesign (`.idml`)**, and **3D Folio** books.

**Postext 2.0 uses the same Rust engine in the browser, in workers, in the standalone CLI and in applications built with Cargo.** The web package runs as WebAssembly with no runtime npm dependencies. It shapes OpenType fonts with `rustybuzz` and `ttf-parser` and measures text from font files without a DOM or canvas. See the [release notes](CHANGELOG.md) for migration instructions and the [host comparisons](rust/migration/CONFORMANCE.md) for tested inputs.

<p align="center">
  <a href="https://postext.dev/en/sandbox">
    <img src="https://postext.dev/docs-shots/en/sandbox-layout.webp" alt="Postext Sandbox showing enriched Markdown on the left and a live double-page illustrated textbook spread on the right with Canvas, PDF, Folio, HTML, and EPUB 3 tabs" width="100%" />
  </a>
  <br />
  <em>Write semantic Markdown on the left; inspect live Canvas, PDF, 3D Folio, HTML, EPUB 3, and SCORM output on the right in the <a href="https://postext.dev/en/sandbox">Postext Sandbox</a>.</em>
</p>

---

## See What Postext Sets

Every page below is rendered directly by the Postext engine from Markdown + JSON configuration. Click any visual to inspect its complete code and live output in the [232-recipe Cookbook](https://postext.dev/en/cookbook).

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/magazine-feature-opener">
        <img src="https://postext.dev/cookbook/magazine-feature-opener/en/card.webp" alt="Two-column magazine feature opener with full-bleed photography, display title, deck, and balanced columns" width="100%" />
      </a>
      <br />
      <strong>Editorial magazines &amp; openers</strong><br />
      <sub>Balanced columns, full-bleed photography, baseline grids, and Knuth–Plass line breaking.</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/lists-of-figures-and-tables">
        <img src="https://postext.dev/cookbook/lists-of-figures-and-tables/en/card.webp" alt="Book spread showing generated List of figures and List of tables facing Chapter 1 with a numbered figure" width="100%" />
      </a>
      <br />
      <strong>Books, tables of contents &amp; lists of figures</strong><br />
      <sub>Cross-chapter pagination, <code>:::toc{of="figure"}</code>, footnotes, CSL citations, and back-of-book indexes.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/children-textbook-pages">
        <img src="https://postext.dev/cookbook/children-textbook-pages/en/card.webp" alt="Composed textbook double spread with full-bleed river landscape, anchored labels, callouts, and three-column cards" width="100%" />
      </a>
      <br />
      <strong>Composed pages &amp; illustrated textbooks</strong><br />
      <sub>Named frames, repeating grids, reusable modules, connectors, map labels, and overflow auto-proposals.</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/comic-double-spread">
        <img src="https://postext.dev/cookbook/comic-double-spread/en/card.webp" alt="Illustrated double-page comic spread with engine-lettered speech balloons, captions, and sound effects" width="100%" />
      </a>
      <br />
      <strong>Comics, manga &amp; multilingual lettering</strong><br />
      <sub>Split-expression panels and engine-lettered balloons so one set of art serves every language edition.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/arabic-novel-right-bound">
        <img src="https://postext.dev/cookbook/arabic-novel-right-bound/en/card.webp" alt="Right-bound Arabic novel spread with ornamental part opener and OpenType-shaped Arabic typography" width="100%" />
      </a>
      <br />
      <strong>Arabic RTL &amp; right-bound books</strong><br />
      <sub>BiDi layout, OpenType shaping (<code>rustybuzz</code>), kashida justification, vowel marks, Arabic-Indic numerals, and classical verse.</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/jukugo-furigana-textbook">
        <img src="https://postext.dev/cookbook/jukugo-furigana-textbook/en/card.webp" alt="Japanese textbook spread with jukugo furigana ruby annotations, yakumono spacing, and warm opener" width="100%" />
      </a>
      <br />
      <strong>Japanese, Chinese &amp; Cyrillic typography</strong><br />
      <sub>Vertical and horizontal CJK (JLReq, kinsoku, furigana, pinyin, warichu) plus 12 Cyrillic languages with GOST support.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/piano-score-from-musicxml">
        <img src="https://postext.dev/cookbook/piano-score-from-musicxml/en/card.webp" alt="Two-page engraved piano score (Menuet in G major) rendered as vector notation by Verovio inside Postext" width="100%" />
      </a>
      <br />
      <strong>Engraved music notation</strong><br />
      <sub>ABC, MusicXML, MEI, and Humdrum engraved by Verovio into vector systems that break cleanly across pages.</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/cover-foil-varnish-emboss">
        <img src="https://postext.dev/cookbook/cover-foil-varnish-emboss/en/card.webp" alt="Print cover wrap showing CMYK print preview, gold foil and gloss varnish spot plates, raking light, and emboss plate with ISBN barcode" width="100%" />
      </a>
      <br />
      <strong>Print production, covers &amp; special finishes</strong><br />
      <sub>PDF/X-1a &amp; PDF/X-4, ICC CMYK profiles, spot inks, gold foil, varnish, emboss, die-cuts, and KDP/IngramSpark/Lulu POD.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/cookbook/folio-book-on-a-desk">
        <img src="https://postext.dev/cookbook/folio-book-on-a-desk/en/card.webp" alt="Interactive 3D hardcover book rendered open on a wooden desk by postext-folio" width="100%" />
      </a>
      <br />
      <strong>Interactive 3D books (<code>postext-folio</code>)</strong><br />
      <sub>Three.js spreads with curling leaves, realistic shadows, custom paper stocks, and bound print covers.</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://postext.dev/en/sandbox">
        <img src="https://postext.dev/docs-shots/en/sandbox-modes.webp" alt="Postext Sandbox Design panel editing a bilingual composed-page book with live frame outlines and Checks" width="100%" />
      </a>
      <br />
      <strong>Visual Design panel &amp; preflight checks</strong><br />
      <sub>Edit every layout rule visually, switch editions side by side, and embed <code>&lt;PostextSandbox /&gt;</code> in your own app.</sub>
    </td>
  </tr>
</table>

---

## How It Works

```
  Semantic Input                  Postext Engine                     Outputs
  ──────────────────          ──────────────────────────          ─────────────────────────
  Enriched Markdown           ┌──────────────────────────┐      ┌─► Canvas / Page Images
  or standard GFM             │ 1. Parse & resolve       │      ├─► HTML (live & indexed)
  + Resources (SVG,      ───► │ 2. Measure font files    │ ─────┼─► PDF (PDF/UA & PDF/X)
    images, tables,           │    (Rust/WASM + rustybuzz)│     ├─► EPUB 3 (fixed & reflow)
    scores, videos)           │ 3. Knuth–Plass & flow    │      ├─► SCORM 1.2 / 2004
                              │ 4. Balance & converge    │      ├─► Word (.docx round-trip)
                              └──────────────────────────┘      ├─► InDesign (.idml round-trip)
                                           ▲                    └─► 3D Folio (three.js)
                                    Design Manifest
                               (columns, grids, styles,
                                general + locale layers)
```

1. **Content stays semantic.** Write enriched Postext Markdown or standard GitHub-Flavoured Markdown (pipe tables, block images, reference links, autolinks) alongside declared resources. Every word lives in the Markdown; form lives in the configuration.
2. **Font-file measurement without a DOM.** The Rust engine uses `rustybuzz` and `ttf-parser` for shaping and measurement. In the web package it runs as WebAssembly. Provide the same fonts with `measureWithFontFiles` to match line breaks across browser, worker and server.
3. **One geometry, every publishing format.** The engine computes a format-agnostic Virtual Document Tree (`VDTDocument`) with exact page, column, line, float, and anchor coordinates. Every renderer paints from that single source of truth.

---

## Choose Your Starting Point

| If you are… | Start here |
|---|---|
| **Publisher or editorial designer** | Open the [Live Sandbox](https://postext.dev/en/sandbox) and explore the 12 built-in showcase books (novels, magazines, textbooks, comics, vertical CJK, Arabic RTL, and the 12-language built-in Postext Guide). |
| **Author, educator, or researcher** | Read [Document Format](https://postext.dev/en/docs/document-format), [Exercises](https://postext.dev/en/docs/exercises) (12 interactive & printable kinds + SCORM), [Music Notation](https://postext.dev/en/docs/music), and [Notes & Citations](https://postext.dev/en/docs/document-format-notes-references). |
| **Developer or content platform** | Install `postext` from npm or JSR, embed `<PostextViewer>` / `<PageEditor>` (`postext-viewer`) or `<PostextSandbox>` (`postext-sandbox`), or automate pipelines with the CLI, Python (`pip install postext`), or Rust (`cargo add postext`). |
| **AI or multilingual publishing team** | Install the [`postext-port` skill](https://postext.dev/en/docs/skill) (`npx skills add drnachio/postext --skill postext-port`), drive the Sandbox through [WebMCP](https://postext.dev/en/docs/webmcp) (27 `sandbox_*` + 8 `site_*` tools), and manage multilingual editions with shared base designs + per-language overrides. |

---

## Core Capabilities

- **Editorial layout & Knuth–Plass justification** — Single, double, and column-and-a-half layouts (`sideColumnRole: 'floats'`), mirrored margins, baseline grid, column balancing with chapter-wise convergence, orphan/widow/runt control, Rust/WebAssembly optimal line breaker, and TeX-pattern hyphenation with **54 pattern sets**.
- **Enriched Markdown & GFM** — Directives (`:::columns`, `:::callout`, `:::verse`, `:::toc`, `:::toc{of="figure"}`, `:::index`, `:::exercise`, `:::pagebreak`, `:::paper`, `:::part`), inline chips and character/highlight styles, LaTeX math (Rust layout, SVG and MathML), plus GitHub-Flavoured Markdown support (pipe tables, block images, thematic breaks, reference links, autolinks, and one-click *Normalise to Postext*).
- **Resources, tables, video & clickable links** — Typed first-reference floats, safe-area cropping, multi-page split tables with repeated headers, rotated/transposed tables, single-ink SVG recoloring, video resources (poster + QR in print, players in HTML/EPUB), and clickable links on images, design elements, and `#toc` folios.
- **Composed pages, comics, music & exercises** — Fixed-page templates (`::::page`) with frames, repeating grids, nested modules, vector connectors, anchored map labels, and one-click overflow/overlap fixes; engine-lettered comics and manga; Verovio music engraving (ABC, MusicXML, MEI, Humdrum); 12 exercise types with solutions, teacher editions, interactive HTML/EPUB checking, and SCORM LMS reporting.
- **Global scripts & multilingual books** — Shared general config + per-language overrides in one `.postext` bundle, with first-class support for Latin, Greek, **12 Cyrillic languages**, **Chinese** (horizontal/vertical, pinyin/zhuyin, warichu), **Japanese** (JLReq, kinsoku, vertical/tate-chū-yoko, furigana, kanbun), and **Arabic** (Unicode 18 BiDi, `rustybuzz` OpenType shaping, kashida, right-bound spreads, vocalised verse).
- **Print production & round-trip interchange** — Tagged **PDF/UA-1** (veraPDF-checked), **PDF/X-1a / PDF/X-4** with bundled ICC profiles, CMYK separation, spot colours, foil/varnish/emboss/die-cuts, print covers with calculated spines and barcodes, KDP/IngramSpark/Lulu POD profiles, **EPUB 3** (fixed & reflowable, EPUBCheck-checked, KDP delivery-fee report), **Word (`.docx`)** semantic/formatted/facsimile round-trip with edit re-import, and **InDesign (`.idml`)** bidirectional import/export.
- **Native engine** — Compose and edit a book directly with the Rust SDK, use the self-contained command on macOS, Linux and Windows, or drive it through the Python client. The [2.0 notes](CHANGELOG.md) cover compatibility and the [verification report](rust/migration/STATUS.md) lists outstanding limits.
- **Website, Sandbox & Cookbook** — [postext.dev](https://postext.dev/) in **12 languages** built to **WCAG 2.2 AAA** with **804 localized SVG illustrations**, **232 copy-ready Cookbook recipes**, `.md` & `llms.txt` renditions for agents, and 35 consolidated WebMCP tools (27 Sandbox + 8 Site).

---

## Quick Start

### TypeScript / JavaScript (npm or JSR)

```bash
npm install postext
# Optional companion packages (all versioned together):
npm install postext-pdf postext-epub postext-scorm postext-folio postext-citeproc postext-idml postext-viewer postext-sandbox
```

Also available on [JSR](https://jsr.io/@postext) as `@postext/postext`, `@postext/pdf`, `@postext/epub`, `@postext/scorm`, `@postext/folio`, `@postext/citeproc`, `@postext/idml`, `@postext/viewer`, and `@postext/sandbox`.

```ts
import { buildDocument, renderToHtml } from 'postext';
import { renderToPdf } from 'postext-pdf';
import { renderToEpub } from 'postext-epub';

const doc = buildDocument(
  { markdown: '# Hello, Postext\n\nBalanced columns, hyphenated with Knuth–Plass.' },
  {
    page: { sizePreset: '17x24' },
    layout: { layoutType: 'double', gutterWidth: { value: 0.75, unit: 'cm' } },
    bodyText: { fontFamily: 'EB Garamond', fontSize: { value: 10, unit: 'pt' } },
  },
);

const html = renderToHtml(doc);
const pdf  = await renderToPdf(doc, { fontProvider });
const epub = await renderToEpub([doc], { layout: 'reflowable', metadata: { title: 'Hello', language: 'en' } });
```

For server-side layout in Node with no canvas, pass font bytes through `measureWithFontFiles` (see [Server and pipelines](https://postext.dev/en/docs/integration-server)). For live browser UIs, run off the main thread with `createLayoutWorker()` from `postext/worker` (last-wins cancellation via `AbortSignal`).

### Command Line, Python & Rust

```bash
# Install the self-contained CLI (no Node or browser required)
brew install drnachio/postext/postext                               # macOS / Linux
scoop bucket add postext https://github.com/drnachio/scoop-postext  # Windows
scoop install postext
# Or run via npx: npx postext-cli pdf book.postext -o book.pdf

# Common commands
postext pdf book.postext -o book.pdf
postext join book.postext 00-preface.md 05-chapter.md -o book.postext
postext check book/ --json
postext build book/ --watch
```

```python
# Python: pip install postext
import postext

report = postext.pdf("book.postext", out="book.pdf", set={"page.dpi": 300})
pdf_bytes = postext.pdf_bytes(open("book.postext", "rb").read())
```

The [Rust SDK](packages/postext-rust/README.md#native-integration) embeds the
engine in your process. For version 2 use `cargo add postext@2 --no-default-features --features publication,bundled-fonts`.
The SDK guide also shows how to use this checkout before publication.

```rust
use postext::{Edit, Engine, Format};
use postext::engine::Result;

fn make_book() -> Result<Vec<u8>> {
    let engine = Engine::with_bundled_fonts()?;
    let document = engine.open("A calm sea.".as_bytes())?;
    let mut session = engine.session(document)?;
    let first = session.compose()?;
    let update = session.edit(Edit::new(&first, 0, 2..6, "blue"))?;
    Ok(update.snapshot.export(Format::Epub)?.bytes)
}
```

The existing `postext::pdf(...).out(...).run()` command builders and
Python convenience functions keep their executable-based interface.
Use [Python sessions](packages/postext-python/README.md#in-process-sessions) with the shared
library for in-process layout.

### GitHub Action

The repository is also an action: it installs the postext executable, checks or builds a book, shows the findings on the Markdown lines of a pull request, uploads what it wrote and comments with the pages a pull request changes.

```yaml
- uses: actions/checkout@v4
- uses: drnachio/postext@v2          # tracks the 2.x series once published
  with:
    book: book/
    command: build
    args: --pdf out/book.pdf --epub out/book.epub
```

Once 2.0 ships, `@v2` follows the 2.x series and `@v2.0` follows 2.0.x. Pin `drnachio/postext@v2.0.0` to run that version. Existing `@v1` workflows stay on the 1.x series.

---

## Packages & Monorepo Structure

The client packages and native executables share a release version. The core `postext` npm package has **zero runtime npm dependencies**. It ships the Rust engine as WebAssembly, with a second module loaded on demand for publication. The 1.x compositor is available for comparison in a source checkout only.

| Package | Registry | Purpose |
|---|---|---|
| [`packages/postext`](packages/postext) | npm `postext` · JSR `@postext/postext` | Zero-dependency core layout engine: Rust/WASM (`rustybuzz` + `ttf-parser` shaping, `wuff` WOFF2, Knuth–Plass, TeX hyphenation, BiDi, CJK, parser, layout, compress), canvas/HTML renderers, worker, `.postext` bundles, Word round-trip, geometry/annotations, Rust TeX rendering, React entry. |
| [`packages/postext-pdf`](packages/postext-pdf) | npm `postext-pdf` · JSR `@postext/pdf` | Print-ready & accessible PDF (PDF/UA-1, PDF/X-1a/4, CMYK, spot inks, forms, covers, preflight; built on `pdf-lib`, `@pdf-lib/fontkit`, `jpeg-js`, `fflate`). |
| [`packages/postext-epub`](packages/postext-epub) | npm `postext-epub` · JSR `@postext/epub` | EPUB 3.3 writer (fixed-layout & reflowable, interactive exercises, KDP delivery report) and reader (`fflate`). |
| [`packages/postext-scorm`](packages/postext-scorm) | npm `postext-scorm` · JSR `@postext/scorm` | SCORM 1.2 / 2004 packages for LMS platforms with graded exercise reporting (`fflate`). |
| [`packages/postext-folio`](packages/postext-folio) | npm `postext-folio` · JSR `@postext/folio` | Interactive 3D book viewer powered by `three` (optional `hls.js` for video). |
| [`packages/postext-citeproc`](packages/postext-citeproc) | npm `postext-citeproc` · JSR `@postext/citeproc` | CSL citation formatting & bibliography generator (`citeproc`, `fflate`, bundled CSL styles and locales). |
| [`packages/postext-idml`](packages/postext-idml) | npm `postext-idml` · JSR `@postext/idml` | Bidirectional InDesign Markup (IDML) export and import (`fflate`). |
| [`packages/postext-viewer`](packages/postext-viewer) | npm `postext-viewer` · JSR `@postext/viewer` | Embeddable page viewer and on-page Markdown editor (`<PostextViewer>`, `<PageEditor>`) for CMS & review hosts. |
| [`packages/postext-sandbox`](packages/postext-sandbox) | npm `postext-sandbox` · JSR `@postext/sandbox` | Full interactive Postext Sandbox editor as a React component (`<PostextSandbox />`; CodeMirror 6, `@base-ui/react`). |
| [`packages/postext-cli`](packages/postext-cli) | npm `postext-cli` · Homebrew · Scoop · Releases | Self-contained Rust executables for macOS, Linux and Windows, with fonts and ICC profiles. |
| [`packages/postext-python`](packages/postext-python) | PyPI `postext` | Typed command client and in-process sessions with the Rust shared library. |
| [`packages/postext-rust`](packages/postext-rust) | crates.io `postext` | Rust SDK for in-memory composition, editing, geometry and publication, plus compatible command builders. |
| [`apps/web`](apps/web) | [postext.dev](https://postext.dev) | Next.js 16 + Tailwind CSS 4 site in 12 languages: landing, 68-chapter docs, hosted Sandbox, and 232-recipe Cookbook. |

Optional peer dependencies of `postext`: `react` (`postext/react`), `verovio` (ABC/MusicXML/MEI/Humdrum music engraving), and `speech-rule-engine` + `@xmldom/xmldom` + `wicked-good-xpath` (accessible math speech / PDF/UA alt text). Variable font static instancing uses `harfbuzz-subset.wasm` (bundled from `harfbuzzjs`).

Top-level directories: `docs/` (68 MDX chapters × 12 locales = 816 files, synced to the [GitHub Wiki](https://github.com/drnachio/postext/wiki) via `pnpm --filter web wiki`), `cookbook/` (232 recipes + capture/lint/bench tooling), `plugins/postext/` (`postext-port` agent skill), and `rust/` (unified Rust engine workspace: `shaping`, `measure`, `parse`, `layout`, `linebreak`, `hyphen`, `wordseg`, `bidi`, `kashida`, `colorlut`, `compress`, `wasm`, and `native`).

---

## Local Development

For the web workspace use the Node version in [`.nvmrc`](.nvmrc) and
**pnpm 12**. Building the web engine from source also needs Rust, the
`wasm32-unknown-unknown` target and Binaryen (`wasm-opt` and `wasm-split`).
See the [build and package checks](rust/migration/STATUS.md) for reusing a
verified pair of WebAssembly modules. The [native SDK](packages/postext-rust)
builds with Cargo alone.

```bash
git clone https://github.com/drnachio/postext.git
cd postext
pnpm install

pnpm dev          # Library watchers + postext.dev on http://localhost:3000
pnpm build        # Build all packages and apps/web
pnpm test         # Run Vitest across the monorepo (pnpm test:changed for touched packages)
pnpm check-types  # Strict TypeScript check across all packages
pnpm lint         # ESLint across all packages
```

---

## Roadmap & Contributing

Every milestone of the original four-phase roadmap is complete — plus books, composed pages, comics, music notation, exercises, print covers, Word/InDesign round-trip, a Rust engine with WebAssembly and Node bindings (`rustybuzz` + `ttf-parser` font-file measurement), GFM support, `postext-viewer`, `postext-sandbox`, CLI/Python/Rust, and 232 Cookbook recipes. Ongoing work is tracked in [GitHub Issues](https://github.com/drnachio/postext/issues) and summarized on the [Wiki Roadmap](https://github.com/drnachio/postext/wiki/Roadmap).

Contributions are warmly welcome — especially in typographic algorithms, PDF/print engineering, editorial design, language/script typography, documentation, and Cookbook recipes:

- Open an issue first to align on scope (see [CONTRIBUTING.md](CONTRIBUTING.md) and the [Contributing guide](https://postext.dev/en/docs/contributing)).
- Keep source files concise (`node scripts/source-size.mjs --check`).
- Join the [Postext Discord](https://discord.gg/CSzm6hr8YD) to ask questions, share books you are setting, or follow releases.

---

## Acknowledgments

- **[`pretext`](https://github.com/chenglou/pretext)** by [Cheng Lou](https://github.com/chenglou) — the original inspiration for Postext's name and DOM-free text measurement model. Postext later replaced the runtime dependency with its own built-in Rust/WebAssembly measurement and shaping engine, while remaining grateful for the idea that got the project moving.
- **Content First (~2014)** — the earlier exploration into web editorial layout that revealed why fast, exact measurement had to come first.
- Centuries of print typography craft, from Gutenberg and Tschichold to Bringhurst, JLReq, and the open-source type, `rustybuzz`, and HarfBuzz communities.

---

## License

[MIT](LICENSE)
