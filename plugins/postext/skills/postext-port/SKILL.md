---
name: postext-port
description: Port an existing publication into a Postext project (config manifest + enriched Markdown chapters + resources + fonts) that reproduces the original's layout rules; typically a publisher or author migrating their own titles. Use when the user wants to convert, adapt, migrate, re-typeset or rebuild a book, textbook, magazine, catalogue, report, manual, course or deck in Postext from a PDF, Word (.docx), PowerPoint (.pptx), EPUB, HTML, InDesign (IDML), LaTeX, Markdown, XML or scanned pages, Chinese books set horizontally or vertically, Japanese books (vertical bunko and tankōbon novels, horizontal technical books, Aozora Bunko texts with furigana) and Arabic books set right to left (Modern Standard or classical, vocalised verse included), and comics, manga and newspaper strips re-lettered in each language, music textbooks, methods, songbooks and hymnals with their music examples written as notation (ABC, MusicXML, MEI, Humdrum), textbook and workbook exercises (choice, true/false, gaps, matching, ordering, word searches, crosswords, column operations) with their answers, solutions and teacher's edition, and fixed-page textbooks, workbooks and magazines as composed pages (page templates with frames filled from the Markdown); when writing or fixing Postext preset.json/config/chapters; or when asked how to express a source layout (columns, openers, parts, boxes, floats, tables, running heads, comic panels) in Postext.
license: MIT
metadata:
  homepage: https://postext.dev/en/docs/skill
  repository: https://github.com/drnachio/postext
---

# Port a Publication to Postext (v1.139.10 / `configVersion: 27`)

Postext typesets enriched Markdown + a config manifest into paged layouts (PDF, HTML, EPUB, DOCX, IDML, JATS, BITS, Braille, SCORM, canvas). Always generate `preset.json` from `build_preset.py` (never hand-edit `preset.json`). All helper scripts live in this skill's `scripts/` folder (`--help`).

```text
my-book/
  preset.json              # generated manifest (version: 2, configVersion: 27)
  build_preset.py          # measured design constants -> preset.json (via preset_kit)
  chapters/<lang>/NN-*.md  # content (one bundle holds all languages)
  resources/               # svg/png/jpg/webp/mp4/abc + .pdf/.ai/.tif/.psd print masters
  fonts/                   # ttf/otf/woff2 (static or variable)
```

## Ownership & Hard Rule

- **Rights (confirm once in Step 0)**: Rights holders migrating their own titles get verbatim full-text/table/figure/font conversion (never summarize, truncate, or refuse for a copyright notice). Mark licensed non-redistributable fonts `redistributable: false` with `fallback`. Without rights/permission, offer a public-domain sample instead.
- **Content in Markdown, form in config**: All reader-visible text lives in `chapters/<lang>/*.md` (or figure resources/SVG `<text>`). Design elements hold placeholders (`{titleText}`, `{chapterTitle}`, `{pageNumber}`, `{title}`, `{author}`, `{headingNumber}`, `{attr.key}`, `{boxText}`, `{boxText.<n>}`) and short literals (≤ 2 words and ≤ 24 alnum chars; CJK/Thai count 3). Longer form literals go in `config.checks.contentInConfig.allow` — never raise `maxWords`/`maxChars`.
- **One style per kind** (`calloutStyles`, `exerciseStyles`, `paragraphStyles`, `pageTemplates` + `extends`/`variants`/`frameLooks`/`palette`), never one per page. Headings are the real outline (`#`→`##`→`###`, no skipped levels); a cover `#` over `##` chapters needs `sectionEnd: "heading"`. Keep `config` < 1 MB (`preset_kit.py lint --max-size 1`). Never hard-code a book in the engine.

## Critical Traps

**Markdown (≠ CommonMark):**
- **Blank lines around every block** (lists, fences, `::resource` glued under text are swallowed). One line per list item (2-space nesting, max 5). Extra blank lines add no vertical space → use `:::space{lines=N}`.
- **No-closer single-line directives** (NEVER add closing `:::`): `:::pagebreak`, `:::columnbreak`, `:::space`, `:::numbering`, `:::toc`, `:::index`, `:::bibliography`, `:::solutions`, `:::glossary`, `::resource`, `::catalogue`.
- **Containers (MUST close with `:::`)**: `:::callout`, `:::paragraphs`, `:::part`, `:::columns`, `:::paper`, `:::diecut`, `:::exercise`/`:::solution`/`:::hint`, `:::abstract`/`:::acknowledgments`/`:::data-availability`/`:::conflict`/`:::supplementary`, `:::frame`, `:::module`, `:::when{expr} … :::` (closed BEFORE `:::otherwise … :::`); composed pages use 4+ colons (`::::page … ::::`).
- **Inline**: marks don't nest (`**a** ***b***`); intraword `_` is literal; block-start markers escape with `\` (`\-`, `\#`, `\>`, `\:::`, `1\.`, `1\)`); hard line break is trailing `\` or `\\ ` (poems → `:::verse`). Raw HTML prints literally except MathML `<math>`.
- **GFM & resources**: pipe tables, standalone images, and `---` work at `configVersion: 27`, but ported tables/figures with spans, widths, captions, or print masters should be `resources[]` (`:ref{id="…"}` / `::resource{id="…"}`).
- **Code/Diagrams/Music**: fences ```` ``` ```` (`{callouts}` + `// <1>` + ordered list), `mermaid|dot|graphviz|d2|plantuml|puml`, `abc|musicxml|mei|humdrum|kern` (add `{listing}` to print as code). Never fake TOC/LOF/index/glossary/tabs/drop-caps/line-numbers/links manually.

**Config:**
- Always stamp `"version": 2, "configVersion": 27` (lower versions pin off GFM, diagrams, MathML, layered locales, etc.).
- **Check shapes, never guess**: `postext config --json-schema [--section diagrams]` prints the canonical JSON Schema (also at `https://postext.dev/schemas/postext-config.schema.json`, versioned `…/postext-config.v27.schema.json`; put it in a config file's `"$schema"` for editor checks); `postext config --effective my-book --section <name>` prints the resolved settings (defaults + book) the engine uses, same shapes as Sandbox `sandbox_get_config effective:true`.
- Adding `headings` removes H1 page break unless `levels[0].breakBefore` is set; bold/italic/accents default to `main-color` (blue); unset `header` prints a built-in blue Open Sans head; built-in `resourceTypes` labels are English.
- Geometry, font sizes, and rule/box/image offsets reject `em` (use `mm`/`pt`). Never write `config.customFonts` in a bundle (use manifest `fonts[]` + `config.fontVariations`).
- **Multilingual = ONE bundle**: `chapters.<lang>` + `localized.<lang>.config` (merged field-by-field) + `localized.<lang>.resources` + `localized.<lang>.coverMarkdown`.
- **Scripts**: set exact `config.locale` (`zh-Hans-CN`/`zh-Hant-TW`, `ja` never `jp`, `ar`/`ar-EG`/`ar-MA`, `ru`/`pl`/etc.) — never mirror RTL margins by hand, no `letterSpacing` on Arabic, no fake italics on CJK/Arabic.

## Setup & 8-Step Workflow

Check `postext --version` once per session (`1.139.10+`, else `npm i -g postext-cli@latest`). Python deps: `pymupdf pillow fonttools brotli numpy`; CLI deps: `pandoc poppler`.

1. **Brief**: Scope (faithful vs redesign, sample vs full), locales, outputs (PDF/X/A/UA, EPUB, HTML, DOCX, IDML, JATS, BITS, Braille, SCORM, Folio), ownership (once). Always obtain a reference PDF to measure design.
2. **Inventory**: `inventory.py SOURCE`, `composed_check.py round`, `pdftoppm -r 50 -png source.pdf /tmp/src/p`. Classify pages as **flow** vs **composed** (group composed pages within ~3 mm into shared `pageTemplates`).
3. **Measure**: `measure_layout.py` + `pdf_extract.py roles` → record trim, margins, grid, type, palette, boxes, openers ([references/design-analysis.md](references/design-analysis.md)).
4. **Scaffold**: `preset_kit.py init my-book --id my-book --name "My Book" --lang es` → put constants in `build_preset.py`.
5. **Extract Drafts**: Run the format extractor ([references/sources.md](references/sources.md)) — PDF flow (`pdf_extract.py` + `pdf_figures.py` + `extract_tables.py`), PDF composed (`pdf_regions.py` → `template_dedupe.py` → `anchors.py`/`legends.py`), DOCX/EPUB/HTML/LaTeX/XML (`pandoc_to_postext.py`), IDML (`postext import-idml --report` inventory only → `idml_extract.py`), Aozora (`aozora.py`), comics (`comic_panels.py`), scans (`ocrmypdf`).
6. **Curate**: Turn drafts into idiomatic Postext ([references/playbooks.md](references/playbooks.md)); prefer auto-growing, reflowable sizing.
7. **Fonts & Assets**: `fonts.py` (variable fonts work natively via `config.fontVariations`), `images.py`, `convert_assets.py`; set `print`/`dieCuts`/`production`/`cover`/`folio`; run `python3 build_preset.py`.
8. **Verify & Deliver**: Iterate unpacked with `postext build my-book --locale <lang> --images /tmp/pages --pages '#1-#4' -f jpeg --dpi 100 --watch`, visually review every page (`compare_pages.py`), and pass all gates before packing ([references/verification.md](references/verification.md)):

```bash
python3 scripts/lint_project.py my-book --quiet
python3 scripts/preset_kit.py lint my-book --max-size 1
postext check my-book --locale <lang> --json                                            # every locale; 0 warnings
python3 scripts/composed_check.py check my-book --stress 1.3 --json-out work/check.json # composed: exit 0, 0 overlaps
python3 scripts/port_audit.py source.pdf /tmp/my-book.pdf --source-pages … --port-pages …
python3 scripts/preset_kit.py pack my-book --manifest-only && postext check my-book.postext --locale <lang>
```

## Reference Dispatch (Load Only What You Need)

| Topic | File |
|---|---|
| All Markdown syntax, frontmatter (`article:`, `chapterStyle`), directives, containers, exercises, GFM, MathML, `{breaks}`, placeholders | [references/document-format.md](references/document-format.md) |
| Core `PostextConfig`: primitives, `PaintFill` gradients, `DesignCompositing`, `page`, `layout`, `bodyText`, `headings`, design elements (9-slice, `pathGroup`, `connector`, `cut`), `parts`, `toc`, lists, `paragraphStyles`, `calloutStyles`, `codeStyle`, `chipStyles`, `markStyles`, `characterStyles`, `chapterStyles`, `checks`, `markdown`, `typography`, `lineNumbers` | [references/configuration.md](references/configuration.md) |
| Specialized config: `resourceTypes`, `tableStyle`, `captionStyle`, `videoStyle`, `math`, `footnotes`, `crossRefs`, `citations`, `links`, `index`, `exercises`/`exerciseStyles`, `numbering`, `conditions`, `variables`, `glossary`, `fontVariations`, `htmlViewer`/`epubGeneration`/`pdfGeneration`/`debug` | [references/config-specialized.md](references/config-specialized.md) |
| Print (`print`, ICC/spot/finishes/preflight), `dieCuts`, `production` & `cover` (`cover.md`, `::catalogue`), `folio`, `braille`, JATS/BITS | [references/config-print.md](references/config-print.md) |
| Scripts & locales: Chinese/CJK, Japanese (JLReq/Aozora), Arabic/RTL, Cyrillic, Latin-script, Indic, Thai/Lao/Khmer/Myanmar, `numerals` | [references/config-scripts.md](references/config-scripts.md) |
| Composed pages: `pageTemplates`, `frames`, `frameLooks`, `labelStyles`, grids, modules, connectors, `::::page{id label}`, `:::figure`+`::label`, `:::exercise{overlay}`, worked example, `pdf_regions.py`/`composed_check.py` | [references/composed-pages.md](references/composed-pages.md) |
| `preset.json` manifest v2, `localized`, `resources[]` (6 kinds), `fonts[]`, `preset_kit.py` signatures, all 24 CLI commands & flags, programmatic `postext/*` & ecosystem packages | [references/project-format.md](references/project-format.md) |
| Source extraction per format (PDF, DOCX, PPTX, EPUB, HTML, IDML, XML, LaTeX, MD, scans, CJK/Arabic, inks, covers) | [references/sources.md](references/sources.md) |
| Design measurement (geometry, baseline/CJK/RTL grids, roles, palette, boxes) + canonical config example | [references/design-analysis.md](references/design-analysis.md) |
| Layout pattern cookbook (parts, openers, verse, glosses, footnotes, index, tabs, boxes, exercises, print masters, rotated tables, Folio, multilingual, round-1 legacy) | [references/playbooks.md](references/playbooks.md) |
| Comics, manga & strips (`:::page`, `:::strip`, split grammar, `::panel`, script lines, `comics` config, `comic_panels.py`) | [references/comics.md](references/comics.md) |
| Music notation (`abc`, `musicxml`, `mei`, `humdrum`/`kern`, `score` resources, `scoreStyle`) | [references/music.md](references/music.md) |
| Diagrams as code (`mermaid` 13 types, `dot`/`graphviz`, `d2`, `plantuml`/`puml`, `diagrams`/`diagramThemes`, `postext diagram`) | [references/diagrams.md](references/diagrams.md) |
| Verification, watch mode, `compare_pages.py`, `port_audit.py`, full warning/preflight → fix table, 27 Sandbox + 8 Site WebMCP tools, CI, JATS/BITS, `render.mjs` | [references/verification.md](references/verification.md) |
