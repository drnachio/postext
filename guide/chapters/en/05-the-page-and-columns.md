# The page, the grid, and columns {#columns lead="If the line is a book's heartbeat, the page is its architecture. Generous margins, a comfortable measure, a shared baseline grid, and columns that finish level turn an ordinary document into a publication with real presence." summary="Spread geometry, measure and leading, column structures, baseline grid, and balance"}

Before a reader parses a single word, they sense the proportions of an open spread. An inner margin that is too narrow forces readers to crack the spine to see words near the centre; a stingy outer margin leaves thumbs covering the prose; uneven columns look unfinished. In Postext, that entire physical architecture is declared once using real millimetres and points.

:index{term="gutter"}:index{term="bleed"}:ref{id="page-geometry-spread"} brings together every geometric component of a facing spread in one schematic: the final **trim** line, the 3-millimetre **bleed** ensuring coloured bands reach the trimmed edge without white slivers, **mirrored margins**, **running heads**, the **gutter** separating columns, and the **baseline grid** locking both pages of the spread into crisp visual register without losing balance.

## Page geometry and standard trim sizes

:index{term="trim size"}:index{term="mirrored margins"}A Postext book can adopt any standard publishing trim—summarised in :ref{id="preset-sizes"}—or arbitrary custom dimensions in millimetres, inches, or points. Turning on `margins.mirror: true` interprets horizontal margins as **inner (spine)** and **outer (fore-edge)**, swapping them automatically between even (verso) and odd (recto) pages.

:index{term="page formats"}Page numbers obey book logic as well: you can run lowercase Roman numerals (`i, ii, iii`) through front matter and restart Arabic numbering at Chapter 1, while the viewer always separates the printed folio from the physical sheet index inside the spread. Keeping logical folios distinct from physical sheet positions prevents off-by-one errors when building press covers, analytical indexes, or special signatures.

## Measure, type size, and leading: the core triangle

:index{term="measure and leading"}In editorial typography three numbers move together: **type size**, **leading** (distance from one baseline to the next), and **measure** (usable column width). As the measure widens, the eye needs more leading to sweep back reliably to the start of the next line without losing its place.

This guide uses a 210 × 280 millimetre page with 20-millimetre side margins, leaving a 170-millimetre text area. Set across a single column, each line would exceed 115 characters and quickly grow exhausting to scan. Splitting that area into two columns separated by a 7.5-millimetre gutter yields 81.25-millimetre columns holding 50 to 62 characters per line in 9.5 pt Lora on 15.6 pt leading—squarely in the sweet spot of comfortable reading.

:::callout{type="concept" title="A practical rule for measure"}
Aim for **45–75 characters per line** (including spaces) and leading around **1.35 to 1.5 times the type size**. On wide pages (A4, magazine, or 210 × 280 mm), switch to two columns or one-and-a-half columns instead of stretching lines edge to edge.
:::

## Three column structures for every genre

Postext provides three column layouts tailored to distinct publishing genres, shown in :ref{id="column-structures"}:

1. **Single column (`single`):** ideal for novels, essays, biographies, and compact pocket or 150 × 230 mm formats where continuous narrative rewards a calm, uninterrupted block.
2. **Two columns (`double`):** the workhorse of magazines, technical manuals, catalogues, and illustrated guides on wide pages; pairs brisk reading rhythm with single- or full-width figures, tables, and callouts.
3. :index{term="one-and-a-half columns"}**One-and-a-half columns (`one-and-a-half`):** a generous main reading column near the spine paired with a narrower outer side column reserved for figures, definitions, margin notes, or icons—the preferred grid for modern textbooks and scientific manuals.

Between columns you control exact `gutterWidth` and, when a design calls for it, draw a vertical column rule that breaks cleanly around full-width bands, figures, and headings.

## Hierarchical headings without awkward breaks

Headings from `#` through `######` pace the reader and drive the table of contents. Each level defines its typeface, size, weight, colour, optional numbering template (`{1}.{2}` for decimal numbering, or blank for clean unnumbered sections like this guide), and whether it starts a new page respecting odd or even parity.

:index{term="drop caps (dropCap)"}By default, `headings.keepWithNext: true` ensures a subheading is never stranded at the foot of a column without at least two opening lines of the paragraph beneath it. Level 1 headings can also carry an **automatic drop cap** (`dropCap`) on their opening paragraph—just like the Fraunces initial and three small-caps lead-in words opening every chapter here—paired with a full-bleed opener band.

## The baseline grid: invisible harmony

Hold a finely printed book up to the light and lines on the front of the sheet align squarely with lines on the back, while facing columns across an open spread sit at the exact same vertical height. That quiet precision comes from the **baseline grid**:index{term="baseline grid"}.

In Postext, vertical rhythm flows from the body leading (15.6 pt in this guide). Whenever an element of a different height—a Bricolage Grotesque subheading, a callout box, a list, or a display equation—interrupts that cadence, the engine pads the trailing gap by the exact fraction needed so the very next line of body prose locks cleanly back onto the grid, as :ref{id="baseline-and-balance"} demonstrates.

## Columns that finish level

Nothing gives away crude automated layout faster than a page where the left column reaches the bottom margin while the right column stops three lines short. Postext prevents that through **three-tier column balancing**:index{term="column balancing"}:

1. **Breathing room above headings:** adds or absorbs up to one grid line above internal subheadings before touching body copy.
2. **Inter-block spacing:** distributes subtle micro-adjustments around lists, callouts, and block quotes.
3. **Paragraph looseness:** as a last resort on pages with no headings or boxes, asks the Knuth–Plass breaker to set one paragraph a single line longer or shorter without harming legibility.

At the end of a chapter the complementary rule takes over: rather than filling the left column to the foot and leaving the right column half-empty, the engine distributes the remaining lines evenly across both columns so every chapter closes with crisp visual symmetry.

## Full-page bands and strict balance controls

:index{term="full-page bands"}A level-1 title, panoramic diagram, wide comparison table, or figures box can span the full text width (`span: "page"`). Whenever a band cuts across mid-page, Postext balances the columns *above* the band before resuming below it, so the reader always reads cleanly down left then right above the band before continuing beneath it.

When a project demands strict house tolerances—such as forbidding lists from splitting across columns or preventing a figure from drifting two pages away—each typographic rule can be tuned individually to `allow`, `warn` (flagged in the Check panel), or `avoid` (resolved automatically by the engine).

:::callout{type="try"}
Open **Design › Page & columns** in the Sandbox and briefly switch from *Two columns* to *Single column*, or toggle the baseline grid overlay in the Canvas toolbar. Watch how every line of prose—even right after headings and callout boxes—snaps squarely onto the horizontal guides.
:::

## Four proven editorial geometry recipes

Starting a new book and wondering what trim, margins, and columns to pick? These four press-tested recipes offer reliable starting points:

- **Novel or literary essay (150 × 230 mm):** calm single column, mirrored margins of 22 mm inner and 18 mm outer, 10.5 pt serif on 15 pt leading, and a 4.5 mm first-line indent.
- **Technical manual or visual guide (210 × 280 mm):** two columns with a 7.5 mm gutter, 20 mm side margins, and 9.5 pt body copy on 15.6 pt leading—the exact grid of this guide.
- **Textbook or science manual (190 × 260 mm):** *one-and-a-half columns*, pairing a 110 mm primary column near the spine with a 42 mm outer track for definitions, icons, and diagrams.
- **Executive report or dossier (A4, 210 × 297 mm):** a broad single column with 28 mm margins, or two columns with a 9 mm gutter whenever comparative tables, dashboards, statistical appendices, and data series dominate.

## Page parity and clean openings

:index{term="page parity"}In a bound book, pages always travel in facing pairs: **verso** (even, left-hand) and **recto** (odd, right-hand). Every heading level controls its own `breakBefore.parity` rule:

- **`any`:** begins on the next page with no courtesy blank sheets; ideal for screen-first reports.
- **`odd` or `even`:** fixes the opening side without inserting a blank sheet if the next page already matches.
- **`always-odd`:** opens every part and chapter on a right-hand odd page preceded by a clean white left-hand page—the classic bookmaking convention used consistently across every part and chapter of this guide.

:::callout{type="concept" title="Design by spreads, not single pages"}
Readers almost never see a page in isolation: they view two facing pages at once. Switch the Canvas into facing-spread mode and evaluate the visual weight of each two-page spread as a single composition.
:::

## Declaring geometry in configuration

Expressing this entire page frame inside `config.page` takes just a few lines in physical millimetres:

```json {title="geometry.json"}
"page": {
  "width":  { "value": 210, "unit": "mm" },
  "height": { "value": 280, "unit": "mm" },
  "margins": { "mirror": true }
}
```

Pair this base with `layout` (column count, gutter width, and vertical rules), `baselineGrid`, and automatic column balancing, then inspect the real open spread in **Folio 3D**.

## Fine-tuning margins for physical binding

Each binding consumes a different strip inside the spine fold: a saddle-stitched booklet opens flat with modest margins, whereas a thick paperback rewards a generous inner margin (`inner >= outer`) so readers never crack the spine.

Adjusting `page.margins.inner` updates every column and band in one pass—ready to inspect in Folio 3D before moving on to floating figures, tables, and notes in Chapter 6.
