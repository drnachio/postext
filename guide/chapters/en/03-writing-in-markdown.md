# Writing in editorial Markdown {#markdown lead="This entire book is written in plain text using a compact set of clean, readable extensions. It edits smoothly in any text editor, diffs cleanly in Git, and describes what each piece of text means—never which millimetre it sits on." summary="Core syntax, editorial extensions, citations, callouts, code blocks, and best practices"}

Before diving into the engine's typographic craft, it pays to master the language you use to speak to it: **Postext's enriched Markdown**:index{term="enriched Markdown"}. If you have ever written a `README` file or Markdown notes, you already know more than half of it. Every extension Postext introduces obeys the same philosophy: express everything a real book requires—numbered figures, footnotes, callouts, indexes, equations, or exercises—while keeping the source file effortless to read even as raw text.

As :ref{id="markdown-to-page"} shows at a glance, the translation is completely direct: every lightweight semantic mark in your `.md` file triggers a corresponding rule in the configuration and materialises cleanly on the typeset page, leaving zero visual formatting mixed into your prose.

## The foundation: clean, familiar Markdown

For everyday running prose, the classic Markdown repertoire does all the heavy lifting:

- **Six heading levels** (`#` through `######`): reserve `#` for chapter titles and `##`, `###` for internal sections. The real heading hierarchy automatically feeds both the table of contents and the running heads.
- **Inline emphasis:** bold with `**double asterisks**`, italic with `_underscores_` or `*asterisks*`, bold-italic with `***triple asterisks***`, inline code in backticks, superscript with `^text^`, subscript with `~text~`, and strikethrough with `~~text~~`. To print a literal syntax character (such as `\$25`), precede it with a backslash (`\*`).
- **Lists and block quotes:** bulleted (`-`) or numbered (`1.`) lists nested up to five levels using two spaces per level, and block quotes prefixed with `>`. Note two helpful details: ordered lists preserve their starting number, and each list item stays on a single logical line.
- **Blank lines between blocks:** always separate paragraphs from lists, fenced containers, block quotes, and directives with an empty line so the parser resolves every block boundary unambiguously.

:::callout{type="concept" title="What Postext Markdown deliberately leaves out"}
Unlike CommonMark or GitHub Flavored Markdown, Postext **does not use pipe tables (`|`), embedded raw HTML, inline images `![](...)`, or `---` thematic rules**. Tables and figures are reusable *resources* with captions, numbering, and placement rules, cited via `:ref` or placed via `::resource` so multiple editions share them cleanly without duplicating assets.
:::

## Editorial extensions: the complete toolkit

A real book needs far more semantic richness than paragraphs and bullet points. :ref{id="document-format"} gathers every extension into a single reference table grouped into four intuitive families:

1. :index{term="cross-references"}**Heading attributes.** Add an anchor `{#engine}` for cross-references, a style `{style="cover"}`, a lead `{lead="…"}`, a contents `{summary="…"}`, or `{toc="false"}` to keep a heading out of the table of contents. Every attribute stays readable in plain text and drives live openers, running heads, and page links automatically.
2. :index{term="page breaks"}:index{term="vertical space"}:index{term="block directives"}**Block directives (`:::name`).** Standalone single-line instructions that perform a structural action in place: `:::toc` inserts the contents list, `:::index` builds the analytical index, `:::pagebreak` forces an optional parity break, `:::columnbreak` advances to the next column, and `:::space{lines=2}` opens exact vertical space in grid lines—never stack blank lines to fake spacing.
3. :index{term="fenced containers"}**Fenced containers (`:::block` … `:::`).** Wrap multiple paragraphs in an editorial role: `:::callout` opens styled boxes, `:::part` triggers a part divider and switches the part colour, `:::paragraphs` applies a named paragraph style, `:::columns` balances inner columns, `:::verse` preserves poetry line breaks, `:::exercise` creates activities, and `::::page` opens a composed page.
4. :index{term="small caps (:smallcaps)"}**Inline marks.** Enrich chosen words inside a sentence without breaking flow: `:chip[Esc]` draws a keycap, `:chip[active]{style="state"}` draws a status pill, `:mark[core idea]` highlights words with a soft tint, `:swatch` places a colour chip :swatch{color="#2b4acb"} inline, `:smallcaps[Century XXI]` sets genuine small caps, and `:tab` aligns columns along real tab stops. Every inline mark inherits its font, padding, and WCAG-checked contrast from central configuration, so changing a single palette swatch updates every occurrence across the entire book automatically without hand-editing any chapter.

## Citing figures, tables, chapters, and bibliography

One of Postext's cleanest ideas is that **you never hand-place a figure in the middle of a paragraph**. Images, SVG diagrams, tables, and videos live as declared *resources* with unique IDs, and in the chapter text you simply mention them with `:ref{id="…"}`.

The first time `:ref{id="markdown-to-page"}` appears in a chapter, the engine performs two actions at once: it typesets the numbered label (*Fig. 3.1*) in the part colour and schedules the figure to float into the first free slot after that sentence. A second mention paragraphs later prints only the label without duplicating the art. Whenever a resource belongs at one exact spot in the flow (such as an ornament or unnumbered mini-table), place `::resource{id="…"}` on its own line.

:index{term="bibliography (CSL)"}The same `:ref` syntax handles **cross-references** to any chapter or section carrying an anchor like `{#engine}`: `:ref{id="engine"}` prints its number and title, while `style="page"` prints its live page number (*see page 10*). For scholarly manuscripts, Postext also supports Pandoc-style citations (`[@knuth1984]`), formatted via CSL styles and gathered automatically wherever you place `:::bibliography`.

## Footnotes, print-smart links, maths, and code

- **Footnotes:** place `[^id]` immediately after the annotated word and write the note text anywhere below in the chapter as `[^id]: Footnote text.` The engine numbers every note strictly in reading order and anchors each one beneath a short rule at the foot of the citing column.
- :index{term="QR footnotes for print links"}**Links built for both paper and screen:** write standard Markdown links `[label](https://…)`. In HTML and EPUB they act as normal hyperlinks; in print and PDF, `links.print` can convert them automatically into footnotes showing the shortened URL alongside a scannable QR code—keeping your prose clean and clutter-free.
- **Mathematics in LaTeX syntax:** inline formulas go inside single dollar signs (`$a^2 + b^2 = c^2$`) and display equations inside double dollar signs (`$$…$$`), drawn as razor-sharp vectors in every output.
- :index{term="syntax-highlighted code"}**Code blocks:** wrap code in triple backticks with a language tag and optional title, line numbers, and highlighted lines. Nothing inside a code fence is parsed as Markdown, so no escaping is needed, and built-in syntax highlighting covers over thirty languages with WCAG-checked contrast on both paper and screen in every light or dark editorial theme:

```js {title="book.js" lineNumbers highlight="4"}
import { openBundle, buildBundle }
  from 'postext';

const doc = await openBundle('g.postext');
const vdt = await buildBundle(doc, {
  locale: 'en',
});
console.log(vdt.pages.length);
```

Syntax colours, block tint, and line-number styling live once inside `codeStyle`, ensuring every code listing across the book shares consistent, accessible contrast.

## Five habits for writing with the engine

Writing for an editorial engine means letting go of a few habits picked up in word processors:

1. **Never insert manual line breaks or extra spaces** to force how a sentence wraps; let whole-paragraph breaking and real tab stops handle alignment.
2. **Use heading levels in strict order** (`#`, then `##`, then `###`): never skip from `#` to `####` just to get smaller type.
3. **Use `:::space` instead of stacking blank lines** whenever you want a deliberate scene pause or vertical break before a signature.
4. **Give every figure meaningful `altText`:** it upgrades PDF/UA and EPUB accessibility automatically with zero extra labour.
5. **Trust the Check panel:** if you forget to close a callout, mistype a `:ref`, or leave an unused footnote, the engine pinpoints the exact line before you export.

:::callout{type="try" placement="top"}
In the **Text** panel, add a `:::callout{type="concept"}` block with a sentence of your own at the end of this section, closed by `:::` on its own line. Watch the tinted card appear immediately styled in the active part colour.
:::

## Complete example: a short chapter from top to bottom

To see how all these pieces fit together, look at a compact, fully valid chapter. Notice the blank line separating every block and the complete absence of hand-written coordinates or visual styling:

```markdown {title="01-light.md"}
# Light and colour {
  lead="How the eye perceives the spectrum."
}

The experiment in :ref{id="prism"} proved
that white light contains many hues[^1].

:::callout{type="concept"}
Wavelength is denoted by $\lambda$.
:::

[^1]: Newton published Opticks in 1704.
```

## Common beginner pitfalls (and quick fixes)

When coming from standard Markdown editors, five small pitfalls are easy to sidestep from day one:

- **Attaching a list or fence directly under a paragraph without a blank line:** the parser merges it into the preceding paragraph. Always keep one blank line before and after every list, callout, or `$$` display equation.
- **Starting a paragraph with a year followed by a full stop** (such as `1978. Knuth published…`): Markdown interprets it as a numbered list item. Rephrase slightly or prepend the invisible word joiner `U+2060`.
- **Using hyphens for dialogue dashes:** a hyphen plus a space (`- Hello`) creates a bullet list item; always use a real em dash (`—Hello`) or quotation marks for dialogue.
- **Typing pipe tables (`|`):** in Postext, tables are structured JSON resources (editable visually in the **Resources** panel), enabling cell spans, consistent styling, and automatic multi-page splitting.
- **Piling every chapter into one giant file:** keeping one Markdown file per chapter speeds up incremental layout, makes Git reviews effortless, and lets each chapter open with its own style or parity rule.

:::callout{type="concept" title="One clean text for every target"}
When your Markdown stays free of visual hacks—no forced line breaks and no manual spacing—the exact same manuscript yields a crisp printed book, a comfortable mobile web edition, and an accessible reflowable EPUB with zero re-editing.
:::

With the authoring language under your belt, you already hold every semantic tool required to write complete books whose prose stays portable across formats, themes, and languages.

In Part II we step into classic typographic craft: how the engine sculpts every line and paragraph, aligns facing columns onto a shared baseline grid, places floating resources and notes, and orchestrates multilingual editions across scripts from a single open archive.
