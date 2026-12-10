:::part{number="II" title="The typographic craft" palette="band=#8f6408"}
4. The art of the line and paragraph
5. The page, the grid, and columns
6. Figures, tables, callouts, and notes
7. Book architecture and multilingual editions
:::

# The art of the line and paragraph {#tipografia lead="An editorial paragraph is never broken one line at a time. Postext evaluates the entire block at once, weighing word spacing, hyphens, and closing words to pick the combination that produces the calmest visual texture for the eye." summary="Knuth–Plass breaking, hyphenation, world scripts, widows, lists, and maths"}

:index{term="typographic colour"}The gap between a page you can read effortlessly for hours and one that tires your eyes by the third paragraph usually hides in something few readers name aloud: **typographic colour**. Squint at a finely printed book and every column presents an even grey tone, free of pale rivers snaking vertically down the page or cramped lines colliding with loose ones.

Web browsers and ordinary text editors miss that uniformity because they rely on a **greedy** algorithm: they pack as many words as fit on the first line, stretch the spaces on that line alone, and move on without ever looking back. Whenever a long word lands at the start of line two, line one snaps wide open and leaves an ugly gap behind that draws the eye away from the prose.

## How Postext chooses every break: Knuth–Plass

To eliminate those abrupt swings, Postext implements the **Donald Knuth and Michael Plass**:index{term="Knuth–Plass algorithm"} line-breaking algorithm (the same engine behind TeX's celebrated typography). Rather than settling one line in isolation, it models the entire paragraph as a sequence of three primitives, illustrated in :ref{id="knuth-plass-comparison"}:

- :index{term="boxes, glue, and penalties"}**Boxes:** words, syllables, or inline formulas of fixed width that cannot shrink.
- **Glue:** inter-word spaces carrying a natural width alongside measured stretchability and shrinkability so lines breathe softly with the density of each sentence instead of tearing open into white rivers or jamming together.
- **Penalties:** candidate break points—such as a hyphenated syllable—assigned a numeric cost expressing how desirable or undesirable a break there is.

Across that model, the engine measures how far each candidate line stretches or compresses, classifies its fitness into four grades (*tight*, *normal*, *loose*, and *very loose*), and adds extra demerits whenever two consecutive lines end in hyphens or a very loose line touches a very tight one. Dynamic programming finds the minimum-demerit path through the entire paragraph in microseconds:

$$d = (1 + b + p)^2$$

Sometimes accepting one extra millimetre of stretch on the first line allows the next four lines to settle effortlessly and prevents a white river down the middle of the column. That global view is impossible line by line and explains why a Postext paragraph reads immediately like professionally set print.

:::callout{type="concept" title="Justified or ragged: both are optimised"}
Although Knuth–Plass is best known for justified copy, Postext applies it to left-aligned (*ragged-right*) paragraphs too. Instead of alternating jarring long lines with stubby short ones, the engine balances the right contour so the silhouette stays calm and easy to scan.
:::

## Hyphenation and language dictionaries

In narrow columns between 75 and 85 millimetres wide, justifying prose without breaking words makes loose gaps unavoidable. Postext ships with Liang **hyphenation**:index{term="hyphenation"} patterns ready out of the box for nine languages—English, Spanish, Catalan, French, German, Italian, Portuguese, Dutch, and Greek—plus Russian support.

Each locale applies its own orthographic conventions: minimum characters left before and after a break (`leftmin` and `rightmin`), whether capitalised or short words may split, and how heavily each hyphen weighs against word spacing. You can also supply a book-specific exception dictionary—handy for brand names, place names, or medical terms—or tag a foreign phrase inline with `:lang[…]{lang="fr"}` so it hyphenates by that language's rules without altering the rest of the chapter.

## Orphans, widows, runts, and house rules

Beyond word spacing, small defects at paragraph endings and column breaks immediately betray careless composition and interrupt reading flow. :ref{id="widow-orphan-runt"} highlights the three classic flaws Postext eliminates automatically across every column break:

- :index{term="orphans and widows"}**Orphan line:** the opening line of a paragraph stranded alone at the foot of a column while the rest of the paragraph moves to the next.
- **Widow line:** the closing line of a paragraph stranded alone at the head of a fresh column.
- :index{term="runt line"}**Runt line:** a lone short word—or tail shorter than roughly twenty characters—dangling at the end of a paragraph. When one appears, the engine re-evaluates the whole paragraph to see whether tightening spacing absorbs that word cleanly or pulling a companion word down keeps the typographic colour even.

Alongside those core guards sit traditional editorial *house rules*: **hyphen ladders** (preventing more than two or three consecutive lines ending in hyphens), **stacked repeats** (identical words stacked at the start or end of adjacent lines), and **minimum last-line fill** (preventing excessively stubby closing lines). Each rule can be configured to *allow*, *warn in Check*, or *actively avoid*.

## Scripts of the world: Chinese, Japanese, and Arabic

Professional typography does not end at the Latin alphabet. Postext treats **Chinese**, **Japanese**, and **Arabic** as first-class writing systems, switching cleanly to each tradition's native conventions whenever you set `config.locale`:

- :index{term="furigana (ruby)"}:index{term="Chinese and Japanese (CJK)"}**Chinese and Japanese (CJK):** each ideograph sits on a uniform square (*em*) grid with no inter-word spaces or Latin hyphenation, while punctuation obeys strict line-start and line-end prohibitions (*kinsoku*), illustrated in :ref{id="cjk-composition"}. Regional locales (`zh-Hans-CN`, `zh-Hant-TW`, `ja-JP`) tune consecutive punctuation compression (such as *Kaiming* style), hanging end punctuation (*burasagari*), *furigana* ruby glosses (`{kanji|reading}`), and emphasis dots (*boten*). Setting `writingMode: "vertical-rl"` flips the entire book into vertical right-to-left typography bound along the right edge.
- :index{term="kashida (Arabic)"}:index{term="Arabic (right-to-left)"}**Arabic and right-to-left scripts:** setting `locale: "ar"` mirrors reading order, column progression, inner margins, and binding automatically. Because Arabic letters join cursively, words are never hyphenated or letter-spaced; instead, the engine justifies through calligraphic elongation (*kashida*), preserves vowel marks (*harakat*), replaces italic emphasis with bold, and handles embedded Latin runs via the Unicode bidirectional algorithm.

## Emphasis, numerals, lists, and vector mathematics

Microtypographic details complete the poise of a well-set line:

- **True font faces and numerals:** italic and bold always draw genuine designed faces rather than synthetic slants. You can select *old-style* figures (proportional lowercase height, ideal for running prose) or *tabular* figures (uniform vertical alignment, indispensable in financial tables and reports).
- **Ordered and bulleted lists:** support up to five nested levels with bullets, Arabic, Roman, or alphabetic numbering, hanging indents locked to the baseline grid, and marker colours linked directly to the active palette.
- :index{term="mathematics (MathJax)"}**Academic-grade mathematics:** equations written in LaTeX syntax—such as $e^{i\pi} + 1 = 0$ inline—render through **MathJax as crisp pure vectors** across Canvas, HTML, PDF, and EPUB. Display equations settle onto the baseline grid, handle matrices, tall fractions, and piecewise cases cleanly, and preserve accessible text descriptions:

$$\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \qquad f(x) = \begin{cases} x^2 & \text{if } x \ge 0 \\ -x & \text{if } x < 0 \end{cases}$$

:::callout{type="try"}
Open **Design › Typography** in the Sandbox and temporarily turn off *Optimal line breaking* and *Avoid runts*. Watch the word-space rhythm and paragraph endings shift immediately on this very page, then toggle them back on to appreciate the calmer, even texture across both facing columns as loose gaps vanish.
:::

## Poetry, tab stops, and purposeful indentation

Not every manuscript reads as continuous prose. Postext includes dedicated typographic primitives for genres requiring deliberate alignment without ever resorting to strings of spaces:

- :index{term="poetry and verse"}**Poetry and verse (`:::verse`):** preserves every line break, original indentation, and stanza pause faithfully. Setting `keepStanzas: true` prevents short stanzas (such as haikus or quatrains) from splitting across pages, and in classical Arabic poetry it aligns paired hemistichs split by `||` automatically.
- :index{term="tab stops (:tab)"}**Real tab stops (`:tab`):** menus, cast lists, price tables, grading rubrics, and forms align cleanly on paragraph-level `tabStops` with left, right, centre, or decimal alignment plus dot or hairline leaders. Inside tagged PDFs, leader dots are marked as artifacts so screen readers announce “Chapter 4, page 20” cleanly.
- :index{term="line numbers"}**Marginal line numbers (`lineNumbers`):** in critical editions, classics, legal texts, or poetry anthologies, the engine numbers every fifth line automatically in the outer margin with zero numbers typed into the source text.

## Microtypography: recommended defaults for a fresh book

When designing a new English publication from scratch, these five `bodyText` settings deliver solid editorial craft from the very first draft:

1. **Enable optimal breaking and hyphenation:** pairing whole-paragraph `optimalLineBreaking` with English hyphenation (`en-us` or `en-gb`) eliminates almost all loose lines and white rivers across narrow columns.
2. **Choose first-line indent or paragraph spacing, never both:** in books and manuals, a 4 mm first-line indent (`firstLineIndent`) with zero extra gap between paragraphs preserves uninterrupted vertical rhythm.
3. **Turn on paragraph-end safeguards:** enabling `avoidWidows`, `avoidOrphans`, and `avoidRunts` lets the convergence loop protect column breaks automatically without manual intervention.
4. **Link emphasis colours to the palette:** keep bold and italic body text in primary `ink`, reserving the part colour (`band`) for headings, `:ref` citations, and navigation cues so every spread stays visually calm and legible.
5. **Judge texture at spread zoom:** zoom the Canvas out to 50% to evaluate overall *typographic colour* without reading individual words. A well-composed paragraph stands out immediately by its steady margins and absence of vertical cracks.
6. **Respect natural hyphen limits:** capping consecutive hyphenated lines (`maxHyphenLadder: 2` or `3`) and keeping short words intact prevents busy right edges without forcing the word spaces on adjacent lines to stretch awkwardly.
7. **Test real-world prose, not placeholder text:** always evaluate your type scale, leading, and hyphenation dictionary on actual manuscript chapters containing realistic vocabulary, inline code, citations, and proper nouns.

:::callout{type="concept" title="Great typography never shouts"}
The finest compliment to good typographic settings is invisibility: the reader glides page after page without visual friction while the engine quietly safeguards every space, hyphen, and paragraph ending.
:::

Whenever you adjust a typeface, measure, or hyphenation dictionary, remember that line breaking is never isolated from the rest of the book: changing a font's x-height or width slightly alters paragraph lengths across every chapter, which in turn shifts column breaks, float slots, and folios. Because Postext recomputes the entire book deterministically in milliseconds, you can experiment fearlessly until the typographic colour looks effortless on every spread.

With the internal craft of the line and paragraph mastered, the natural next step is shaping the vessel that holds them: the page, its mirrored margins, the baseline grid, and balanced columns—the focus of Chapter 5.
