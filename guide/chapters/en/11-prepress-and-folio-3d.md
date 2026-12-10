# Prepress, finishes, and the 3D book {#press lead="A commercial print shop asks very different questions from a browser: whether photos have enough resolution, whether body black prints on one plate, whether metallic inks or die-cuts are properly separated, and how thick the finished spine measures. Postext handles all of it—and lets you hold the book in 3D before printing a single sheet." summary="Check, contrast, CMYK/ICC colour, spot inks, die-cuts, cover flats, PDF/X, and Folio 3D"}

:index{term="spot inks (PANTONE)"}Between a file that looks sharp on a monitor and sheets ready for an offset press sit critical physical details. Body black built out of four process inks (CMYK) develops fuzzy colour fringes at the slightest press misregistration; a 90 dpi photograph looks passable on screen yet turns muddy on coated stock; a coloured band without bleed leaves a stark white sliver when the guillotine trims the book. Postext integrates complete **professional prepress** tools directly inside the engine and the Sandbox.

This chapter walks through that final mile to the print shop: automated integrity and contrast audits, ICC-profiled colour conversion, metallic spot inks, physical die-cuts, automatic spine imposition, and real-time physical proofing inside Folio 3D.

## Continuous checking, contrast, and print preflight

:index{term="Check and preflight"}As you edit, the **Check** panel (and `postext check` on the command line) audits the entire publication continuously across three diagnostic families:

- **Integrity and layout:** flags broken `:ref` citations, fonts missing a character used in the text, frame overflows on composed pages, skipped heading levels, overly loose lines, and editorial prose mistakenly embedded in configuration.
- :index{term="WCAG contrast"}**Accessibility and WCAG contrast:** calculates exact luminance contrast ratios for every text-and-background pair—across body copy, headings, callouts, tables, and code blocks—distinguishing AA from AAA thresholds and warning whenever thin display strokes over tinted fills hurt legibility.
- **Press preflight:** prior to PDF export, verifies that every bitmap meets effective print resolution at its placed size (300 dpi target; warning below 150 dpi), that no unconverted RGB images linger in a CMYK target, that full-bleed bands extend at least 3 mm past trim, and that hairline strokes never drop below printable press minimums.

## CMYK colour, spot inks, and special finishes

:index{term="pure black (K100)"}:index{term="PDF!PDF/X-1a and PDF/X-4"}:index{term="CMYK colour and ICC profiles"}Screen designs live in RGB, whereas offset and digital presses print with physical inks. Postext converts colours through real **ICC profiles** (such as *FOGRA39* in Europe or *SWOP* / *GRACoL* in North America), forces **pure black (`K = 100%`)** with controlled overprint on body prose to prevent registration halos, and emits press-compliant **PDF/X-1a** and **PDF/X-4** files ready for direct RIP submission.

Beyond four-colour process printing, the palette natively models **spot inks** (such as Pantone catalogues) and **tactile finishes**:

- **Metallic inks and foil stamping:** in this guide, gold (`#d8a21b`) is declared as `PANTONE 871 C` with a metallic finish. On screen it reads as a crisp ochre gold; in PDF/X it separates onto its own `Separation` plate; and in Folio 3D it catches studio light like real metallic ink as you tilt the book.
- :index{term="spot varnish"}**Spot varnish (gloss, satin, or matte), opaque white ink on dark stocks, and fluorescent spot inks:** declared cleanly in the palette or cover definition and inspectable plate by plate in the Sandbox separation preview—including budget-friendly **two-colour printing** (black plus one brand spot colour).

## Die-cuts and full press cover imposition

Some publications—children's board books, architectural monographs, design catalogues—physically cut windows through the paper using a **die-cut**:index{term="die-cuts"}. In Postext, die paths live in `dieCuts.shapes` and chapters merely name them via `:::diecut{die="window"}`. As :ref{id="die-cut"} demonstrates, prose automatically wraps around the opening, the reverse face mirrors the cutout accurately, the press PDF adds a technical `CutContour` plate, and Folio 3D reveals the open window passing cleanly through stacked leaves.

:index{term="press cover and auto spine"}For binding, the **press cover** system (`production`, `cover`, and `cover.md`) builds the complete flat imposition diagrammed in :ref{id="print-cover-imposition"}: back cover, flaps, fold marks, bleed, varnish reserves, and a **spine width calculated automatically** from exact page count and real paper caliper. Switch paper stock or add twenty pages to the manuscript and both spine width and spine title centring recalculate automatically, while multiple bindings (*Paperback* and *Hardcover*) coexist with separate ISBNs, barcodes, and specs inside one project.

## The book as a physical object: Folio 3D

A layout is a sequence of two-dimensional planes, yet a finished book is a three-dimensional object with weight, grain, and light. **Folio 3D**:index{term="Folio 3D"} (`postext-folio`)—powered by WebGL2—takes the exact pages you just typeset and binds them on a virtual studio table in real time.

:index{term="Folio 3D!loupe"}:index{term="paper stocks (Folio)"}Inside Folio you can drag a corner to turn pages one by one, watch natural gutter curvature near the spine, raise the print-loupe magnifier to inspect fine serifs or microtext, play embedded videos straight on the leaf, and verify whether double-spread artwork crosses the gutter cleanly. :ref{id="paper-stocks"} lists all **seven physical paper stocks** simulated by Folio—from 40 g/m² Bible paper to rigid 1250 g/m² board—each governing real opacity, surface sheen, and book bulk.

:index{term="paper signatures"}You can also switch between perfect-bound paperback, flat- or round-back hardcover, spiral, saddle-stitch, and board-book bindings, insert mid-book signatures on a contrasting stock with `:::paper{…}` (such as gloss-coated photographic plates inside a cream novel), and adjust studio lighting to inspect how spot varnish and metallic gold react as the cover moves.

:::callout{type="try"}
Open the **Folio 3D** tab along the top of the Sandbox. Drag a corner to flip pages, tilt the book with the right mouse button, and watch the metallic sheen of `PANTONE 871 C` gold catch the light on the cover and rules. Then open **Design › Folio** and switch paper stock to *Cream bulky* to see spine thickness, sheet opacity, and tactile tone transform immediately.
:::

## Pre-flight checklist before sending PDF/X to press

Once design is locked and you are ready to deliver press files, walk through five quick verifications under **Export › Press preparation** or via `postext pdf --pdfx`:

1. **Colour profile and rendering intent:** pick the ICC profile requested by your printer (*FOGRA39* for European coated stock, *PSO Uncoated* for uncoated, or *GRACoL* in North America) and confirm total ink coverage (*TAC*) stays within press limits.
2. **Bleed and trim marks:** enable `page.cutLines` and verify that part dividers, covers, opener bands, and full-bleed plates extend a full 3 mm past the trim edge.
3. **Pure black body text:** confirm in the ink breakdown that running prose separates strictly onto the `K` plate with overprint enabled, never four-colour rich black.
4. **Spot-ink and varnish separations:** open the Sandbox separation inspector and toggle individual plates (C, M, Y, K, and `PANTONE 871 C`) to verify only intended artwork rides on each spot channel.
5. **Cover flat and real caliper:** export the cover flat with `postext cover` only after locking your real stock in `folio.paper` so spine width matches the bindery spec to a tenth of a millimetre.

## Declaring metallic inks and varnishes in configuration

In Postext, a spot ink with a physical finish lives directly inside the brand palette, so every element referencing that colour token automatically inherits its PDF/X separation plate and Folio 3D sheen:

:::callout{type="syntax" title="Metallic spot ink in the palette" placement="top"}
```json
{
  "id": "gilt",
  "value": {
    "hex": "#d8a21b",
    "model": "spot",
    "spot": {
      "name": "PANTONE 871 C",
      "cmyk": { "c": 15, "m": 38,
                "y": 100, "k": 3 },
      "finish": { "kind": "metallic" }
    }
  }
}
```
:::

## Mixing paper stocks and embedding Folio 3D from code

To drop a photographic plate signature or tinted endpapers into a book, wrap that section in `:::paper` specifying stock and weight (for example, 170 g/m² `coatedGloss`): in Folio 3D both sheen and sheet caliper change on those exact leaves. And if you want an interactive 3D preview inside an online bookstore or publisher catalogue, the standalone `postext-folio` package mounts any `.postext` bundle over WebGL2 in just a few lines of JavaScript.

:::callout{type="concept" title="PDF/X-1a or PDF/X-4 for your print shop?"}
Choose **PDF/X-4** whenever your printer runs a modern RIP: it preserves live transparency, layers, and ICC-tagged colours cleanly. Fall back to **PDF/X-1a** only when a legacy press requires flattened transparency and strict CMYK; Postext outputs both standards with zero edits to your book.
:::

## Soft-proofing and 3D physical bindings

:index{term="soft-proofing"}The Sandbox shares a live **soft-proofing** pipeline across Canvas and Folio 3D that simulates paper white, real black density on uncoated stocks, and your chosen ICC gamut—letting you isolate C, M, Y, K, and spot plates before buying plates.

:index{term="Folio 3D!bindings"}Folio 3D models five authentic binding constructions from `production` and `folio`: **perfect-bound paperback**, **hardcover** (flat or rounded spine), **saddle-stitch**, **spiral**, and **board book**, showing immediately how spot gloss varnish and metallic gold respond under shifting studio light.

Before signing off on the press run, inspect inner-margin opening near the spine, verify microtext and captions at 1:1 with the built-in loupe, and download the cover flat complete with calculated fold marks for your bindery.

### Final sign-off and press archiving

Before releasing files to press, run **Check** with your preflight profile active until zero alerts remain, and archive the complete `.postext` bundle—fonts and resources included—alongside the final PDF/X so any future reprint or translation reproduces the exact same book.

Include your press cover PDF, your ICC profile choice, and a brief note recording paper stock and binding version right beside the archive in version control. Months later, when a second printing adds a foreword, updates pricing on the back cover, or swaps an uncoated paper stock for a silk-coated one, rebuilding the book updates spine width, fold marks, and separation plates in seconds without rebuilding anything from scratch.

With print production and Folio 3D mastered, Chapter 12 steps back to survey the surrounding ecosystem: open `.postext` archives, fast CLI automation, bidirectional Word and InDesign bridges, AI agents, and the open-source community.
