---
title: "Cut to size"
author: "Postext Cookbook"
---

# Cut to size {style="feature" kicker="Type in one file" axes="wdth 25–151 · wght 100–1000 · opsz 8–144 · GRAD −200…150"}

:::paragraphs{style="standfirst"}
A punchcutter cut every size of a typeface by hand, and no two were alike. A variable font puts those differences back, along axes a layout can set.
:::

## Every size its own letter

In a foundry of metal type, a face never grew or shrank by pure geometry. Each body size was cut on its own steel punches, and the punchcutter altered the proportions as he worked down the scale. At six point the letters were wider, the counters more open, the thin strokes sturdier and the sidebearings looser, so small text survived ink spread on soft rag paper and stayed legible under poor light. At forty-eight point the same design narrowed and tightened, with crisp hairlines and finer joins, because at display scale every coarseness in the drawing showed.

Photocomposition and early digital type abandoned those adjustments. One master outline was scaled to every size, so most digital faces were drawn for ten-point running text and blown up for headlines, or drawn for posters and shrunk for footnotes. Either way, one end of the scale looked strained. Some foundries later issued separate cuts labeled Caption, Text, Subhead and Display, yet few publications adopted all four: each cut meant another font file to license, load and keep aligned.

## Axes instead of files

OpenType 1.8 variable fonts store a continuous design space instead of isolated styles. A file declares registered and custom axes, each with a minimum, a default and a maximum: **wght** (weight), **wdth** (width), **opsz** (optical size), **slnt** (slant) and whatever parametric controls the designer exposes. Any coordinate inside that space yields a style by interpolating between corner masters, and a named instance such as Italic or Condensed Bold is only a coordinate the designer labeled.

Roboto Flex, drawn by Font Bureau for Google, ships thirteen axes in one Latin file. Alongside weight, width and optical size, it offers **GRAD** (grade), which thickens or lightens strokes without altering character advance widths. Text reversed white on black, or printed on absorbent uncoated stock, can gain optical weight without re-breaking a single line. Its optical size spans 8 to 144, and its width runs from 25 to 151.

:::paragraphs{style="quote"}
At six point the letters were wider, the counters more open and the spacing looser.
:::

## Optical size follows the text

Every glyph on these two pages comes from that single file. The body copy is set at 9 point in the font's default width, with no manual optical size: the layout engine sets **opsz** to the size in CSS pixels, just as browsers do, drawing body text from the text end (opsz 12) and the 96-point headline from the display end (opsz 128). **Bold runs in prose** take weight 700 from the same file; the headline uses width 25 and weight 1000; the standfirst uses width 151 and weight 300; pull quotes call the named Italic instance widened to 112.

Print readers still receive fixed outlines. Because PDF does not embed live variation tables reliably across viewers, the exporter cuts one static instance per style, weight and optical size with HarfBuzz, pinning every axis to the exact coordinates the layout measured. Line endings in the PDF match the screen character for character.

## Where it pays

Optical sizing pays off most at the extremes of a publication. Footnotes, table cells and marginalia gain the open rhythm of a dedicated text cut, while page-wide titles drop the loose fitting of enlarged body type. Width provides the second lever: a condensed headline clears a narrow measure without losing stature, and a wide standfirst anchors a short column without awkward letter spacing. Because every style shares the same skeleton and terminals, the whole spread holds together visually.

| Role | Variation | Axes | Pt |
|---|---|---|---|
| Headline | Flex Headline | wdth 25, wght 1000 | 96 |
| Standfirst | Flex Standfirst | wdth 151, wght 300 | 13 |
| Body | Roboto Flex | auto opsz, wght 400/700 | 9 |
| Quote | Flex Quote | Italic, wdth 112 | 15 |
| Kicker / H2 | Flex Kicker | wdth 50, GRAD 150 | 9 / 11 |

The main trade-off is initial transfer size. Roboto Flex's Latin variable file weighs about 320 KB, several times a single static cut, yet it replaces half a dozen separate files, and the PDF writer subsets each generated instance down to the glyphs actually printed on the page.

:::paragraphs{style="quote"}
A point in that space is a style, and a named instance is a point the designer gave a name.
:::

## Choosing the values

Begin with the running text: leave **wght** and **opsz** free so bold spans and different sizes resolve automatically, and pin only the axes a style deliberately alters. Width and grade travel safely between roles because they preserve the family's rhythm. Slant reads convincingly as italic only in faces engineered for oblique construction, as Roboto Flex is. Always proof extreme coordinates on paper before committing: width 25 at 96 point commands a magazine opener, while the same width at 9 point collapses into a dense picket fence of stems.

Check the font's declared axis limits before locking a template. Any coordinate past a master's boundary is clamped silently to the edge of the design space, so asking for width 10 in Roboto Flex produces width 25, and requesting an unshipped named instance falls back to the upright defaults. Proofing both the screen view and the exported PDF together confirms that every style lands at the intended point.

:::callout{type="specimen"}
**Weight vs. grade:** raising **wght** widens sidebearings and reflows paragraphs, which suits headings and emphasis. Raising **GRAD** adds ink inside the same advance width, making kickers and reverse-out labels darker without shifting a single line break.
:::

:::paragraphs{style="colophon"}
Set in Roboto Flex (SIL OFL 1.1) · Five styles from one variable file · Postext Cookbook Nº 249.
:::
