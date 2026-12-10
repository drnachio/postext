# How to use this guide {style="front-double" toc="false"}

This handbook explains what Postext is, how it works under the hood, and how to use its full toolkit—from writing your first chapter in Markdown to sending press files to a printer or publishing on the web.

:::callout{type="concept" title="Five quick reading tracks"}
- **Authors & technical writers:** Chapters 1 and 3 (Markdown), 6 (figures, tables, and notes), and 10 (the Sandbox and digital outputs).
- **Editorial designers:** All of Part II (Chapters 4 to 7) covering baseline grids, columns, palettes, and multilingual editions.
- **Textbooks, comics, and music:** Chapters 8 and 9 covering page templates, automatic lettering, engraved scores, and live exercises.
- **Prepress & automation:** Chapters 11 and 12 on CMYK, metallic spot inks, Folio 3D, the CLI, InDesign exchange, and AI agents.
- **Developers & platforms:** Part V (Chapters 13 to 15) covering `postext-viewer`, geometry, anchors, on-page editing, Node, and CSP.
:::

## A book typeset by itself

Every page before you is composed by the engine from plain text and one configuration: five-colour part dividers, drop caps, headers, diagrams, comics, music, exercises, and indexes all update automatically without manual nudging.

In the Sandbox at [the official Postext website](https://postext.dev) you can edit any sentence, swap the palette or trim size, and watch every column rebalance live, download your `.postext` for Folio 3D, or restore the original in one click.

:::columnbreak

## About this edition

**Production and typography.** Typeset in *Fraunces* (titles and drop caps), *Lora* (body), *Bricolage Grotesque* (subheadings), *Geist* (UI, tables, and captions), and *Geist Mono* (code), all under the open SIL OFL licence. Every diagram is a pure SVG vector drawn at a unified scale (4 u/mm) with selectable text inside the final PDF.

**Spot ink and press cover.** The gold accent is declared as a metallic spot ink (`PANTONE 871 C`), and the press cover flat includes gloss spot varnish alongside a spine width computed from the paper caliper in Folio 3D.

:::callout{type="try" title="How to follow the examples"}
Throughout the book you will find *Try it in the Sandbox* boxes with short hands-on experiments on this very guide, paired with *In the Markdown* boxes showing the exact source syntax behind each visual feature.
:::

## Open source and community

Postext and this guide are published under the **open-source MIT licence** for personal projects, commercial publishing houses, and educational platforms alike. The source code, standalone CLI binaries, the `postext-port` skill, full reference documentation, and community discussions live in [the official GitHub repository](https://github.com/drnachio/postext), where you can report typographic edge cases or share your own `.postext` bundles.
