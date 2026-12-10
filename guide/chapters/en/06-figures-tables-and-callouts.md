# Figures, tables, callouts, and notes {#boxes lead="A living book is far more than a river of prose. Around running text live vector diagrams, multi-page split tables, styled callout boxes, inline marks, column footnotes, and an analytical index tracking every key concept." summary="Floats, safe areas, split tables, SVG vectors, callouts, chips, footnotes, and index"}

Everything that accompanies running prose without being an ordinary paragraph—illustrations, photographs, SVG diagrams, structured data tables, and videos—is treated by Postext as a **resource**. Separating resources from chapter Markdown brings an immediate payoff: you declare each asset's artwork, alt text, caption, and placement policy once, and let the engine handle numbering, captions, and optimal placement automatically across every spread.

## How figures float (without ever breaking the thread)

:index{term="floats"}When you cite an illustration with `:ref{id="…"}`—as we do right here with :ref{id="float-placement-safezone"}—the engine prints the live numbered label (*Fig. 6.1*) and searches for the first valid slot **after** that sentence, following the exact priority sequence shown in the diagram: first the foot of the same column, then the head and foot of the next column, and for full-width pieces (`span: "page"`), the head or foot of the following page.

Four strict invariants ensure a floating figure never confuses the reader:

- **It never precedes its citation** and never shrinks awkwardly to squeeze into a tiny leftover gap.
- **Each sequence stays strictly in order:** Figure 6.2 will never appear ahead of Figure 6.1, though a waiting table never blocks figures from placing.
- **Floats never escape their chapter:** chapter openers and part dividers act as firm barriers.
- **Floats respect the baseline grid:** top bands and bottom figure captions settle cleanly in register with neighbouring prose.

:index{term="contour wrapping"}:index{term="safe area (safeArea)"}:index{term="plates (plate)"}All placement fields are summarised in :ref{id="placement-options"}. Beyond ordinary floats, an image can be declared a full-page **plate** (`plate: true`, or `plate: "bleed"` to fill edge-to-edge without running heads or folios), wrap prose around its box or cutout silhouette (`wrap: "contour"`), and specify a **safe area** (`safeArea`)—a protected rectangle allowing the engine to trim a few millimetres of sky or background to level a column without ever cropping the main subject.

## Crisp vectors, split tables, and QR-linked videos

:index{term="SVG vector figures"}**SVG** diagrams render as native vector paths across Canvas, HTML, and PDF: Bézier curves, hairlines, translucency, and clipping paths remain infinitely sharp at any zoom level in PDF, as :ref{id="vector-rosette"}, :ref{id="vector-chart"}, and :ref{id="vector-clip"} prove. Better still, text inside an SVG stays real embedded text—selectable, searchable in PDF, and translatable per locale without reopening an illustration tool. For single-ink print runs, one setting recolours every diagram into tonal steps of a single ink by luminance.

:index{term="tables!repeated headers"}:index{term="split tables"}**Tables** live as structured resources supporting repeating header rows, merged cells, per-column alignment, and global themes. Whenever a table exceeds page height, Postext splits it cleanly across pages, repeats header rows automatically, appends *(cont.)* to the caption, adds a *Continued* notice at the foot, and never slices through a vertically merged cell.

:index{term="QR-linked videos"}**Videos** behave as first-class resources with their own numbered sequence (*Video 1.1*). In HTML, EPUB, and on the physical Folio 3D page they play directly inline; in print PDF, Postext sets the poster frame with a play indicator and a scannable QR code that opens the clip straight from paper.

## Callouts, nesting, and inline micro-components

To frame definitions, warnings, exercises, or editorial asides, Postext provides `:::callout{type="…"}`:index{term="callouts"}. Your configuration declares reusable visual styles—this guide uses *Try it*, *Key idea*, *In the Markdown*, *Technical note*, *Pull quote*, *Aside*, and *In figures*—controlling background tint, rules, edge accents, corner radius, typography, and whether a box stays inline or floats to the column edge.

:index{term="callouts!columns"}:index{term="callouts!nested"}A callout can even be **nested inside another** to pair related layers—such as a hands-on try-it prompt tucked inside a technical note—or hold balanced inner columns via `:::columns`:

:::callout{type="note" title="Two callouts in a single block"}
This outer box is a *Technical note* with `keepTogether: true`, so it travels alongside the nested inner box as one indivisible unit.

:::callout{type="try"}
Locate this block in the **Text** panel and remove the closing `:::` line of the inner callout. The **Check** panel flags the unclosed container immediately.
:::

After the inner box closes, the outer callout resumes its original styling seamlessly.
:::

When a side remark should not interrupt the main prose, adding `placement="bottom"` or `"top"` floats it smoothly to the edge of the column—just like the gold-ruled aside sitting at the foot below.

:index{term="callouts!floating"}:::callout{type="aside" placement="bottom" title="Floating aside with a marker"}
This *Aside* style replaces a solid background fill with a narrow gold rule and dot (`marker`), floating cleanly to the column foot without breaking the sentence that precedes it.
:::

:index{term="chips and swatches (:chip)"}Inside a single line of prose you also have editorial micro-components: `:chip[Esc]` sets a keycap :chip[Esc], `:chip[active]{style="state"}` draws a status pill :chip[active]{style="state"}, `:mark[key phrase]` adds a :mark[soft highlight], and `:swatch{color="#1f7a6d"}` drops a colour chip :swatch{color="#1f7a6d"} straight into the sentence.

## Footnotes and the automated analytical index

**Footnotes**:index{term="footnotes"} are written with `[^id]` right after the annotated word[^sample-note] and defined anywhere below in the chapter as `[^id]: text`. Postext numbers them automatically in reading order—per chapter, book-wide, or restarting each page—places them beneath a short rule at the foot of the citing column, and keeps callout mark and note together on the same page.[^balance-note] Prefer collecting notes at the end of a chapter? Flip `footnotes.placement` to `'chapterEnd'`.

[^sample-note]: This is a live column footnote defined further down in the Markdown and numbered automatically by the engine.

[^balance-note]: While balancing columns, Postext accounts for the exact height of every footnote so facing columns still finish level.

Finally, the **analytical index**:index{term="analytical index"} feeds on marks placed right where each concept is introduced: `:index[term]` prints the phrase and indexes it, while `:index{term="PDF!accessible"}` logs a silent sub-entry without altering the visible sentence. At the back of the book, `:::index` sorts every entry by locale collation rules, collapses consecutive page ranges, and turns every folio into a live PDF hyperlink.

## Advanced tables and custom resource sequences

Postext tables handle far more than plain text cells. Individual cells support inline Markdown, multiple paragraphs, compact lists, custom background tints—handy for highlighting totals or colour keys—and inline thumbnails or icons. Global `tableStyle` settings govern fonts, header fills, padding, and rule styles (`grid`, `horizontal`, `outer`, or `none`), while the Sandbox resource editor lets you transpose rows and columns in one click.

Beyond the three built-in sequences (*Figure*, *Table*, and *Video*), you can register as many **custom resource types**:index{term="resources!custom types"} as your publication needs—*Map*, *Plate*, *Chart*, *Document*, or *Example*. Each type declares its singular and plural names, citation prefix (`Map`), numbering template (`{h1}.{n}` or continuous book-wide), caption style, and default placement policy.

## Custom-designed callouts and rich index cross-references

:index{term="callouts!custom design"}When a callout requires structured graphical positioning—such as a character stat card, a two-value comparison badge, or a labelled graphic frame—its style can declare a **custom slot design (`design` + `setsContent: true`)**. Placeholders like `{boxText}`, `{boxText.1}`, and `{boxText.2}` pull paragraphs straight from the `:::callout` block and position them precisely without moving a single word into configuration.

In long reference works, pair index markers with advanced attributes: `main` sets the primary defining page in bold, `range="start"` and `range="end"` capture multi-page discussions (*28–31*), and `see` or `seealso` generate automatic cross-references (*see also…*). That way the analytical index evolves effortlessly alongside every rewrite without ever requiring a manual sweep through page proofs at the end of production or risking broken folio citations.

:::callout{type="concept" title="One source of truth for notes, captions, and index"}
Nothing ever falls out of sync when you restructure a manuscript: moving a section from Chapter 6 to Chapter 3 automatically renumbers every figure, relocates its footnotes, and updates every entry in the analytical index in the same pass.
:::

## Captions, credits, alt text, and PDF print masters

A caption is more than a stray line beneath a box. Postext's `captionStyle` governs the exact gap below each resource, the prefix styling (*Figure 6.1* in bold part colour), and the styling of the **note or credit** line (`note`), built for data sources, photographer attributions, or Creative Commons licences set subtly in a smaller muted voice.

:index{term="resources!print masters"}:index{term="PDF print master (pdfFile)"}If you already have a complex technical drawing from Adobe Illustrator or a CAD blueprint as a CMYK vector PDF with specialist fonts, attach it to the resource as a **print master (`pdfFile`)**: web previews render its lightweight SVG or PNG companion, while the final PDF embeds the untouched vector master losslessly.

## Practical habits for illustrated chapters in production

To keep heavily illustrated chapters fast, accessible, and visually balanced:

- **Choose span with intent:** reserve `span: "page"` for wide architectural diagrams and multi-column tables, keeping `span: "column"` for compact charts and focused comparisons.
- **Declare `width` and `height` on bitmaps:** supplying pixel dimensions in the manifest lets the engine reserve exact space immediately before decoding the image.
- **Keep callouts focused:** an effective callout lands one clear idea in four to eight lines; if a box grows taller than half a column, consider setting `keepTogether: false` so it breaks gracefully across columns with at least two lines on each side.
- **Unify vector diagram typography:** match the sans-serif font family and scale inside SVG artwork to your book's UI typeface (`Geist` in this guide) so diagram labels feel native to the surrounding prose rather than pasted in from another world.
- **Audit float drift after major edits:** after adding or trimming several paragraphs, open the **Check** panel or scan spreads at 50% zoom to confirm every figure still lands on the same spread as—or immediately following—its first citation.

:::callout{type="try"}
Click the caption of any of the three vector diagrams in this chapter inside the Sandbox Canvas, switch its placement in the **Resources** panel from `auto` to `top`, and watch the entire page rebalance immediately.
:::

## Coordinating resources across multi-edition books

When a title ships in print, web HTML, and multiple translations, keeping every figure, table, and credit inside the resource manifest pays lasting dividends: updating one SVG refreshes every edition at once without duplicating image files. Next, Chapter 7 scales these rules up to complete multi-part books across multiple languages and scripts.
