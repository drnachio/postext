:::part{number="III" title="Beyond running text" palette="band=#1f7a6d"}
8. Composed pages: templates and frames
9. Comics, musical scores, and interactive exercises
:::

# Composed pages: templates and frames {#composed lead="Not every page is a continuous river of columns. Textbooks, quick-reference sheets, infographics, and catalogues rely on deliberate frame grids where every element has its place. Postext keeps the layout inside a template and the words inside Markdown." summary="Page templates, named frames, overflow cascade, double spreads, and labelled maps"}

In the previous chapters we worked with **continuous-flow** pages: you write paragraphs and let the engine flow them naturally across columns and pages. Yet a huge share of real-world publishing works the other way round. Picture a two-page school textbook lesson, a quick-reference cheat sheet, a magazine infographic, or a product catalogue: you design the spatial architecture of the page first—a header band, a card grid, a sidebar of metrics, a labelled map—and then pour content into each slot.

Postext handles this entire domain through **composed pages**:index{term="composed pages"}, upholding the exact same golden rule that governs the rest of the engine: **zero prose lives in the template**; coordinates, frame geometry, and grid rules live in configuration, while every sentence, figure, and map label stays strictly in the chapter's Markdown.

## Page templates, named frames, and groups

:index{term="page templates"}A **page template** is declared under `pageTemplates` in configuration and acts as the architectural blueprint for a *class* of pages rather than one hardcoded sheet. As :ref{id="composed-template-flow"} illustrates, every template brings together three building blocks:

1. **Frames (`frames`):** named regions (`title`, `lead`, `card`, `key`) specifying width, fixed or minimum height, and a visual style drawn from the book's `calloutStyles`. Change a card's typography or tint in your callout styles once, and every composed page using that template refreshes automatically.
2. :index{term="frames and grids"}**Groups and grids (`groups`):** stack frames vertically, align them horizontally, or distribute a series of cards across a repeating **grid (`grid`)** (`repeat`). If one card grows taller because a translation runs longer, every frame anchored below it slides downward cleanly without ever overlapping.
3. **Decoration (`decoration`):** colour bands, hairline rules, shaded backdrops, and vector connectors painted *after* frames resolve to their final height—so any rule or tint anchored beneath a variable-height frame adapts effortlessly to later edits or translations.

:index{term="template inheritance (extends)"}Templates also support **inheritance (`extends`)** and **verso/recto variants**: whenever two page layouts differ only by a side column or accent tint, the second inherits the first and declares solely the delta.

## Filling a template from Markdown

Inside a chapter, a composed page opens with four colons (`::::page{template="sheet"}`) and closes with four colons (`::::`). Inside it, each `:::frame{slot="…"}` directs its prose into the matching named slot, keeping the manuscript clean and editable with zero manual coordinates or inline CSS:

:::callout{type="syntax" title="Anatomy of a composed page" placement="top"}
```markdown
::::page{template="sheet"}
## Postext on one page

Short lead prose inside the flow slot.

:::frame{slot="card" label="Write"}
Enriched Markdown and directives.
:::

:::frame{slot="key" label="Shortcuts"}
Press :chip[Cmd+K] to search.
:::
::::
```
:::

One subtle detail matters enormously for accessibility: the reading order followed by screen readers, tagged PDF/UA, and reflowable EPUB is the **order of blocks in the Markdown**, never the visual paint order of boxes on screen—ensuring digital readers always follow the author's intended logic.

## What happens when text outgrows a frame

:index{term="overflow cascade"}In real publishing—especially when translating into longer languages—copy rarely fits a fixed frame on the first attempt. Instead of clipping words blindly or letting boxes collide, Postext runs the **four-step overflow cascade** diagrammed in :ref{id="overflow-cascade"}, stopping at the earliest step that resolves the fit:

1. **Grow and push:** if the frame permits auto height, it expands cleanly and pushes dependent frames beneath it downward.
2. **Yield flexible space:** neighbouring frames marked flexible tighten their margins or internal padding to absorb the surplus.
3. **Fine-tune (`fit`):** where allowed by the frame, the engine sets the copy or artwork slightly tighter within safe typographic bounds.
4. **Flow and warn:** if none of those suffices, text flows automatically into a linked continuation frame or overflow page (with an automatic *Continued on page…* cue) and records a detailed **recomposition log** in the **Check** panel explaining every shift taken.

## Double spreads, connectors, and labelled maps

Composed pages reach far beyond isolated single sheets:

- :index{term="double-page spreads"}**Double-page spreads:** a template can span two facing pages as one continuous canvas for timelines, panoramic maps, or magazine openers, explicitly declaring which elements cross the gutter and which respect the spine fold.
- :index{term="dynamic connectors"}**Dynamic connectors (`connectors`):** straight lines, orthogonal elbows, or branching trees linking two frames—or tying a callout box to a point on a photograph—that remain anchored even when edits resize the boxes.
- :index{term="labelled maps"}**Maps and diagrams with live labels (`:::figure` + `::label`):** artwork stays completely text-free while every place name or anatomical callout lives in Markdown anchored to normalised image coordinates, complete with leader lines and overlap detection. Translating an entire atlas means translating its `::label` lines—never reopening a vector drawing app.

## Editing templates visually in the Sandbox

While templates can be authored in JSON or generated by script, the Sandbox includes an interactive **Design mode**: turn it on over a composed page to reveal the grid, margins, and frame bounds. Click any frame to drag or resize it with live millimetre readouts, and decide whether your tweak updates every page sharing that template or creates an inherited variant solely for the current sheet.

The facing odd page right ahead is a live example: it is rendered using the `sheet` template declared in this guide's configuration and populated directly from the final lines of this chapter.

## Stress testing (+30%) and automated audits

On projects spanning dozens of composed pages—such as a science textbook or multilingual catalogue—teams want certainty that frames never collide or overflow after edits or long translations.

Postext's tooling automates that audit through four dedicated checks built into `postext check` and `composed_check.py`:

- :index{term="frame overflow (frameOverflow)"}**`frameOverflow` and `frameCovered`:** report immediately whenever copy exceeds a frame's bounds or one box partially covers another (reporting the exact millimetre clearance needed).
- **`labelOverlap` and `labelOverflow`:** verify across every locale that map and diagram labels neither collide with one another nor spill past the artwork frame.
- :index{term="stress testing (--stress)"}**Reading order and stress test (`--stress 1.3`):** confirm that HTML and tagged PDF mirror the Markdown sequence and simulate a 30% text expansion across every slot to expose tight boxes long before translation begins.

:::callout{type="try"}
Flip to the next page (*Postext on one page*), switch the Sandbox preview into **Design** mode, and click any of the six cards. Inspect the underlying 3-column grid, then tweak a card's wording in the **Text** panel to watch the sheet adapt live.
:::

## Choosing between continuous flow and composed pages

Both paradigms coexist seamlessly inside the same book: rely on **continuous flow** for narrative chapters, essays, and long explanations that benefit from free pagination, and reserve **composed pages** (`::::page`) for chapter openers, data sheets, infographics, labelled maps, and textbook review spreads whose spatial arrangement carries meaning.

A reliable rule of thumb is to ask whether a reader would lose comprehension if two boxes separated onto different sheets. Whenever the answer is yes, a template with named frames and grids safeguards that spatial relationship against future edits and longer translations while keeping the book's typography, live palette, and accessible reading order intact.

## Reusing one template across an entire book

Notice that a well-designed template is never tied to a single page number or topic. In a textbook, one `lesson-spread` template can drive thirty consecutive unit openers; in a product catalogue, one `spec-sheet` template can lay out two hundred individual model cards without writing a single coordinate inside Markdown.

When an art director decides six months later to widen the summary strip, switch card corners from sharp to rounded, or shift the grid from two columns to three, updating that single template updates all two hundred sheets in one deterministic build—and runs `frameOverflow` and `--stress 1.3` across every one of them automatically.

Turn to the facing right-hand page to see it live: the `sheet` template defined in this guide's configuration sets all six cards and the bottom key strip directly from the Markdown closing this chapter.

::::page{template="sheet"}

## Postext on one page

Every Postext book grows from two separate halves: clean prose in enriched Markdown and declarative design in configuration. Change either half and every page, cross-reference, and index recomputes in a fraction of a second.

:::frame{slot="card" label="1 · Write"}
Author in **enriched Markdown** inside your own editor or the Sandbox *Text* panel.

Use semantic headings (`#`, `##`), `:ref` citations for figures and tables, `:::callout` boxes, footnotes `[^1]`, maths `$…$`, code blocks, `:::strip` comics, `abc` scores, and `:::exercise` blocks.

Your text never specifies millimetres: it expresses pure meaning.
:::

:::frame{slot="card" label="2 · Design"}
Describe the book's visual identity in **configuration** or inside the *Design* panels.

Control trim size, mirrored margins, baseline grid, columns, faces, spot inks, drop caps, part dividers, callout styles, and composed page templates.

Save any aesthetic as a reusable design shared across an entire series.
:::

:::frame{slot="card" label="3 · Typeset"}
The engine parses Markdown, measures on **canvas without the DOM** (300–600× faster), and breaks whole paragraphs in WebAssembly with **Knuth–Plass**.

Seven passes inside a convergence loop balance columns, eliminate orphans, widows, and runts, place floats after their citation, and emit the **Virtual Document Tree (VDT)**.
:::

:::frame{slot="card" label="4 · Check"}
The **Check** panel and `postext check` continuously audit the entire book as you write.

They catch broken citations, failing WCAG AA/AAA contrast, photos below 300 dpi, missing glyphs, frame overflows, and prose accidentally placed in configuration.

One click on any warning jumps straight to the exact Markdown line.
:::

:::frame{slot="card" label="5 · Publish"}
From one deterministic build flow **five synchronised outputs**:

- **Canvas & Folio 3D:** live spread preview and real-paper 3D book.
- **HTML:** web reading with inline video and live exercises.
- **PDF & PDF/X:** accessible PDF/UA or CMYK press-ready sheets.
- **EPUB 3 & SCORM:** fixed or reflowable e-books and Moodle courses.
:::

:::frame{slot="card" label="6 · Automate"}
The complete project travels inside one open **`.postext`** archive holding chapters, config, resources, and fonts.

Build with `postext build --watch`, round-trip with **Word (`.docx`)** and **InDesign (`.idml`)**, embed the React viewer, or port catalogues with AI agents via **WebMCP** and `postext-port`.
:::

:::frame{slot="key" label="Shortcuts and reading cue"}
This entire reference sheet is a **live composed page** (`::::page{template="sheet"}`): its header band, 3×2 card grid, and bottom strip live in the `sheet` template, while every word lives in Chapter 8's Markdown. Inside the Sandbox, press :chip[Cmd+F] / :chip[Ctrl+F] to find, :chip[Cmd+Z] to undo, and :chip[Esc] to dismiss panels.
:::

::::
