---
title: "Cut to size"
author: "Postext Cookbook"
---

# Cut to size {style="feature" kicker="Type in one file"}

:::paragraphs{style="standfirst"}
A punchcutter cut every size of a typeface by hand, and no two were alike. A variable font puts those differences back, along axes a layout can set.
:::

## Every size its own letter

In a foundry of metal type, a face did not grow or shrink. Each size was cut on its own punches, and the punchcutter changed the letters as he went. At six point the letters were wider, the counters more open, the thin strokes thicker and the spacing looser, so the text survived ink spread on soft paper and stayed legible to a tired eye. At forty-eight point the same design was narrower and tighter, with hairlines as fine as the metal allowed, because at that size every flaw in the drawing showed.

Photocomposition and then digital type dropped those differences. One master drawing was scaled to every size, and most digital faces are drawn for text and enlarged for headlines, or drawn for display and reduced for captions. Either way, one end of the scale looks wrong. Some families sold separate cuts named Caption, Text, Subhead and Display to bring the practice back, but few books used them, since each cut was another font to license, load and keep in step.

## Axes instead of files

The variable fonts of OpenType 1.8 store a design space instead of single styles. A font declares axes, each with a range and a default: weight (wght), width (wdth), optical size (opsz), slant (slnt) and any others its designer registers. A point in that space is a style, and the font draws it by interpolating between masters the designer made at the corners. A named instance such as Italic or Condensed Bold is only a point the designer gave a name.

Roboto Flex, drawn by Font Bureau for Google, has thirteen axes. Besides the common ones it has a grade (GRAD), which changes the weight of the strokes without changing the width of a letter, so a line set white on black or on a rough stock can be darkened or lightened without breaking a single line again. Its optical size runs from 8 to 144, and its width from 25 to 151.

:::paragraphs{style="quote"}
At six point the letters were wider, the counters more open and the spacing looser.
:::

## Optical size follows the text

This page is set in that one file. The text is 9 point at the font's default width, and nobody chose its optical size: the layout sets the opsz axis to the size of the text, as a browser does, so the body is drawn from the text end of the axis and the headline from the display end. Bold in the text is weight 700 from the same file; the headline is width 25 and weight 1000; the standfirst is width 151 and weight 300; the pull quote is the Italic instance made a little wider.

What the reader sees in print is a set of fixed styles. The PDF cannot hold a variable font, so it embeds one static instance for each style, weight and size the pages use, each written from the variable file with its axes pinned. The pages are measured with the same values, so a line breaks in the PDF where it broke on the screen.

## Where it pays

Optical sizes matter most at the ends of the scale. Captions, footnotes and the small print of a table gain the open spacing of a text cut, and large headlines lose the coarse spacing of an enlarged one. Width is the other lever: a condensed headline fits a narrow column without a smaller size, and a wide standfirst fills a short line without letter spacing. All of it comes from one family, so the styles agree in their proportions and their details.

The cost is in the file. Roboto Flex's Latin file is about 320 KB, several times one static style, but it replaces every one of them, and the PDF keeps only the glyphs each instance uses.

:::paragraphs{style="quote"}
A point in that space is a style, and a named instance is a point the designer gave a name.
:::

## Choosing the values

Start from the text: leave weight and optical size to the layout, and name only what the design changes. Width and grade are safe to vary between styles. Slant reads as italic only in families drawn for it, which Roboto Flex is. Test extreme values in print before you commit to them: a width of 25 at 96 point is a headline; at 9 point it is a wall of verticals.
