# Book architecture and multilingual editions {#languages lead="A book is far more than a pile of chapters: it needs a cover, an automated table of contents, colour-coded parts, living running heads, and the ability to travel into other languages and scripts without duplicating design work." summary="Book anatomy, chapter styles, design slots, parts, and per-locale layers"}

Up to now we have refined the fine grain of composition: lines, paragraphs, columns, figures, and footnotes. Yet readers never pick up isolated files—they hold a **book** with cadence, hierarchy, and memory. In Postext, each chapter lives in its own Markdown file inside the project folder, and the engine weaves them into a continuous sequence where folios, running heads, figure counters, and the analytical index flow seamlessly from cover to colophon.

The upper half of :ref{id="book-anatomy-editions"} maps the six structural page roles that compose a complete book: front cover, table of contents, part dividers, chapter openers, running spreads, and analytical index. Every one of them is generated from reusable configuration rules rather than hand-built one page at a time in a desktop layout app.

## Heading styles, chapter styles, and design slots

:index{term="heading styles"}Not every section of a book wears the same visual dress. A cover carries no running head or chapter number; a contents page often runs single-column with a colophon; a technical appendix may want tighter type or three columns; and an analytical index returns to unnumbered two-column layout. Each role calls for its own visual voice while preserving the unity of the work.

Postext delivers that flexibility through two clean mechanisms:

1. **Heading styles.** Appending `{style="contents"}` or `{style="index"}` to a `#` heading triggers a named `headingStyles` preset controlling numbering, TOC visibility, odd/even page parity, drop caps (`dropCap: false`), and custom opener or running-head designs.
2. :index{term="chapter styles"}**Chapter styles (`chapterStyles`).** Let you shift the overall layout of an entire chapter—such as switching a preface to single column or changing paper stock for a photographic signature—while inheriting every other rule from the main book design.

Covers, part dividers, chapter openers, and running heads are built from **design slots**: declarative vector compositions of boxes, rules, artwork, and text elements filled by dynamic placeholders (`{title}`, `{chapterTitle}`, `{chapterNumber}`, `{partTitle}`, `{pageNumber}`, or `{attr.lead}`). Every element anchors to the page, bleed, or a neighbouring box—just like the opener band above this chapter, which expands automatically if a title wraps onto two lines. Zero book prose is hard-coded in configuration: placeholders always pull from the Markdown.

:index{term="reusable designs"}:::callout{type="concept" title="One reusable design across an entire imprint" placement="top"}
You can save a book's visual configuration—palette, typefaces, heading styles, callouts, and headers—as a standalone **design** and preview it in one click over any other manuscript, or apply it from the CLI with `--design` to keep a whole book series visually uniform.
:::

## Parts, live palettes, and automated contents

:index{term="parts and palettes"}Long publications divide into thematic parts using `:::part` with a number, title, and palette override (for example, `palette="band=#8f6408"`). That compact block at the top of a part's first chapter achieves two powerful effects simultaneously:

- **Opens a right-hand part divider:** with `always-odd` parity enabled, the preceding even page remains crisp pure white for visual breathing room while the divider opens on the recto with its Roman numeral, title, and chapter list.
- **Recolours the entire book downstream:** every element bound to the `band` palette token—opener bands, drop caps, subheadings, folios, list bullets, and figure labels—shifts automatically into the new part colour (blue in Part I, gold in II, teal in III, vermilion in IV, and indigo in V) without duplicating a single style definition.

:index{term="table of contents"}The **table of contents** renders wherever you place `:::toc`. It sets each part row in its live part colour, lists every chapter with its number, Fraunces title, `{summary="…"}` subtitle, leader dots, and live folio, while `toc.groups.keepTogether: true` prevents a part heading from being stranded at the bottom of a page without its chapters.

## One book, many languages and writing systems

:index{term="multilingual editions"}Translating a traditionally typeset book is notoriously painful: teams clone the layout file for every language, and the moment someone tweaks a margin or updates a table, the edit has to be repeated by hand twelve times over.

:index{term="layered configuration"}Postext ends that duplication with a **single multilingual `.postext` bundle** powered by layered configuration, shown in the lower half of :ref{id="book-anatomy-editions"} and detailed in :ref{id="edition-layers"}:

- **`config` (shared base):** stores page trim, palette, callout styles, composed templates, and rules shared across all editions. Adjusting a margin or updating a part hue updates every language at once.
- **Per-edition layer:** each locale's `localized` section stores solely the fields that differ—language code, hyphenation dictionary, script-specific typefaces (Greek, Cyrillic, Arabic, or CJK), writing direction, and translated captions or SVG labels.
- **`chapters.<locale>`:** each edition maintains its own folder of translated Markdown chapters. Text-free artwork, comic speech anchors, and image safe areas are shared once across every edition.

## Translating while watching the live page

Translating from English into Spanish, French, or German commonly expands prose by 15% to 30%. Because every Postext edition re-typesets its columns and floats instantaneously, translators see right away if a heading spills to three lines, a figure shifts pages, or a composed card overflows its frame.

The Sandbox streamlines this workflow with a scope selector in the **Design** panel to toggle between *All languages* (editing the shared base) and a specific locale (recording a targeted override), and lets you add a new language edition directly from the book menu without leaving the browser.

:::callout{type="try"}
In **Design › Colours**, click the *Part colour* swatch, or open **Designs** and temporarily preview the *Novel* or *Magazine* theme over this book. Watch the entire editorial aesthetic transform in a second without altering a single word; dismissing the preview restores the guide untouched.
:::

## Organising a book into folders and chapters

On disk, a Postext project keeps a clean, Git-friendly directory layout designed for collaborative teams:

- **Ordered chapters per locale:** every chapter lives in its own Markdown file inside its locale directory (`chapters/en/`), listed in sequence inside `preset.json`. Only the first file carries YAML front matter (`title`, `subtitle`, `author`) feeding the front cover and press cover slots.
- :index{term="joining books (postext join)"}**Merging parallel chapters (`postext join`):** when multiple authors or translators work concurrently on separate chapters, each can deliver a partial bundle with `{startAt=N}` on its opening heading; `postext join` merges chapters in order, resolves any resource ID collisions, and preserves the shared book design intact.
- :index{term="Roman numbering"}**Flexible numbering (`:::numbering`):** open front matter in lowercase Roman numerals (`i, ii, iii`) and restart Arabic numbering at `1` on Chapter 1 without disrupting the PDF's physical page index.

## Designing running heads, folios, and opener footers

:index{term="running heads and folios"}Headers and footers are never static text pasted page by page; they are **design slots**:index{term="design slots"} filtered by parity (`parity: "even"` / `"odd"`) and page role (`pages: "body"`, `"opener"`, or `"blank"`):

- **On body pages:** the verso (left) carries the book title flush left while the recto (right) aligns the active `{chapterTitle}` flush right above a hairline rule, with the folio centred at the foot in the part colour.
- **On chapter openers:** the top running head stays hidden so the opener band breathes cleanly, while the centred folio holds its exact position at the foot (`pages: "opener"`).
- **On courtesy blank pages:** both header and folio stay suppressed (`pages: "blank"`), leaving the left-hand facing page completely clean and silent ahead of every part divider and chapter opener.

## Script-appropriate typefaces and open fallbacks

:index{term="fallback fonts"}Every font family covers a specific glyph repertoire. While the Latin editions of this guide are set in Fraunces, Lora, Bricolage Grotesque, and Geist, the Greek and Russian editions switch automatically inside their `localized` layer to families with complete Greek and Cyrillic coverage, and Arabic, Chinese, and Japanese editions load faces crafted specifically for their scripts. When using a commercial font with restricted redistribution, mark it `redistributable: false` and pair it with an open metric-compatible `fallback` so bundles share cleanly without breaching licences.

## Adding a new language to an existing book

Once your flagship edition is complete and you are ready to launch a translation, Postext's multilingual workflow boils down to four crisp steps:

1. **Create the new edition inside the same bundle:** in the Sandbox pick *Books › Add a language…* (or create `chapters/<locale>/` on disk). Never clone the project or duplicate `config`.
2. **Translate chapters and captions:** translate the Markdown chapters while keeping every ID intact (`{#engine}`, `:ref{id="…"}`, and `slot="…"`), and add only translated captions, table cells, and alt text inside `localized.<locale>.resources`.
3. **Override only what that script requires:** when moving to another script or direction (such as Arabic or Japanese), declare the script faces and punctuation rules inside `localized.<locale>.config`.
4. **Audit every edition together:** run `postext check --locale <locale>` across each edition to verify zero missing glyphs, zero frame overflows, and clean page parity before release.

:::callout{type="concept" title="One design tweak reaches twelve languages at once"}
Because configuration is layered, refining a margin or resizing subheadings in `config` propagates automatically to every language edition in the bundle without disturbing any script-specific typography.
:::

## How a locale layer looks in configuration

Notice how concise layered inheritance stays when English and Arabic coexist alongside Spanish inside a single `.postext` bundle:

```json {title="layers.json"}
"localized": {
  "en": { "config": { "locale": "en-us" } },
  "ar": { "config": { "locale": "ar" } }
}
```

## Trying alternative designs risk-free

From **Design › Designs** in the Sandbox you can preview any saved theme (*Novel*, *Manual*, *Magazine*)—or apply one from the CLI via `--design`—and discard the trial immediately without touching a word of your chapters or translations.

## Checking multilingual parity before release

When keeping several editions inside one `.postext` bundle, three quick checks keep every locale up to the same bar:

- **Check script coverage:** run `postext check` with `--locale <id>` per edition so any missing glyph in a translated chapter, caption, or table cell surfaces immediately rather than printing as a blank box.
- **Inspect translated openers and TOC:** languages such as German or Greek often wrap titles or summaries onto an extra line; confirm the contents page still fits cleanly and opener bands keep balanced padding.
- **Compare spread rhythms:** because English prose is typically 15% shorter than Spanish or French, confirm each locale's chapters end cleanly on balanced spreads before exporting final press PDFs.

This same separation between content and form opens Part III: stepping beyond continuous column prose into template-driven composed pages, lettered comics, engraved musical scores, and interactive workbooks.
