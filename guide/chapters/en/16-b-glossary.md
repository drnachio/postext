# Essential glossary {style="glossary" summary="Key concepts of editorial typography and the Postext layout engine"}

**Affinity (`affinity`).** Value (`upstream` or `downstream`) resolving which visual side a caret hugs when one UTF-16 offset falls on a soft line wrap or bidirectional boundary.

**Auto spine.** Spine width computed automatically from exact page count, paper caliper (`folio.paper`), and binding style (`production`).

**Baseline grid.** Shared vertical rhythm derived from body leading onto which every line of running text snaps so facing columns and both sides of the printed sheet align in register.

**Bleed.** Extra 3 mm margin extending beyond the final trim line so coloured bands, backdrops, and edge-to-edge photos reach the guillotined edge without white slivers.

**Burasagari (hanging punctuation).** Japanese typographic convention letting a closing comma or full stop hang slightly outside the trailing margin to preserve even line density.

**Check (panel).** Live Sandbox auditor—matching `postext check`—that flags overflows, weak WCAG contrast, low-DPI images, missing glyphs, or overlapping frames with one-click jumps to Markdown.

**Colophon.** Editorial note at the front or back of a book recording its typefaces, paper stock, production specifications, and open-source publishing licence.

**Composed page.** Page shaped by a template (`pageTemplates`) with named frames (`:::frame`), repeating grids, and dynamic connectors, keeping form in configuration and prose strictly in Markdown.

**Convergence loop.** Iterative cycle (capped at five passes) in which Postext places blocks, detects conflicts, and applies the lowest-cost fix until page geometry stabilises.

**CSL (*Citation Style Language*).** Open standard used by `postext-citeproc` to format scholarly citations (`[@key]`) and bibliographies under styles such as APA, Chicago, or IEEE.

**Design slot.** Declarative vector layer (boxes, rules, artwork, and token-driven text) powering covers, chapter openers, part dividers, and running heads.

**Die-cut (`diecut`).** Physical cutout or window punched through one or more leaves, declared in `dieCuts.shapes` so text wraps around the opening and press PDFs carry a `CutContour` plate.

**Drop cap.** Enlarged opening initial of a chapter spanning multiple lines of the opening paragraph (`headings.levels[].dropCap`), often paired with small-caps lead-in words.

**Dynamic connector (`connector`).** Straight line, orthogonal elbow, or vector tree joining two frames on a composed page that stays anchored even when text changes height.

**Dynamic placeholders.** Tags like `{title}` and `{pageNumber}` that populate covers, openers, and running heads straight from chapter Markdown.

**Editing layout (`editing: true`).** Layout mode on `PostextContent` preserving hanging trailing spaces (`hangingSpaces`), leading spaces, and blank paragraphs or empty exercise slots as live caret stops during typing.

**EPUB 3 (fixed and reflowable).** Open e-book standard. *Fixed layout* preserves exact printed spreads; *reflowable* lets readers pick typeface, size, margins, and dark mode on any tablet, phone, or e-ink device.

**Float.** Figure, table, video, or callout cited with `:ref{id="…"}` that the engine places into the first eligible slot after its mention—never ahead of the sentence citing it—while respecting chapter boundaries and the baseline grid.

**Folio and Folio 3D.** A *folio* is a printed page number. **Folio 3D** is Postext's real-time WebGL2 viewer simulating paper stock, bulk, binding, die-cuts, metallic inks, and studio lighting.

**Furigana (ruby).** Small phonetic gloss set above or beside Japanese kanji to guide pronunciation, authored in Postext as `{kanji|reading}`.

**Gutter.** White channel separating neighbouring columns on a page, or the inner margin flanking the spine fold across an open spread.

**Hyphenation.** Automated word breaking at line ends using language-specific dictionaries to prevent loose word gaps in justified columns.

**IDML.** Open XML interchange format of Adobe InDesign that Postext exports (for studio finishing) and inspects when migrating legacy publications.

**Kashida.** Calligraphic stretching of joining strokes between Arabic letters to justify lines smoothly without hyphenating words or widening gaps artificially.

**Kinsoku.** Chinese and Japanese line-breaking rules forbidding closing punctuation at line start or opening punctuation at line end.

**Knuth–Plass.** Dynamic-programming algorithm (compiled to WebAssembly) that models each paragraph as boxes, glue, and penalties to pick globally balanced line breaks.

**Layered configuration.** Design model keeping shared book rules in `config` while storing only per-language or script deltas in `localized` layers within one `.postext` bundle.

**Layout Ahead.** The fast local typing path inside the page editor (`createPageEditor`) that re-sets the active paragraph in ~8 ms while the Web Worker composes the full chapter off-thread.

**Measure.** Usable width of a text column. For sustained, comfortable reading, keep measure between 45 and 75 characters per line.

**Mirrored margins (`mirror: true`).** Setting that treats horizontal margins as *inner* (spine) and *outer* (fore-edge), flipping them automatically between verso and recto pages.

**OffsetMap.** JSON-serialisable mapping returned by `applyEdits()` allowing `mapOffset()` to translate any UTF-16 offset (carets, selections, or reading spots) onto a new chapter revision.

**Opener band.** Declarative full-bleed header strip opening each chapter with its chapter number, kicker, title, and lead in the active part colour.

**Orphan, widow, and runt.** Three classic composition flaws: an opening line stranded at column foot (orphan), a closing line stranded at column head (widow), and a lone short word closing a paragraph (runt).

**Overprint.** Prepress rule printing one ink (such as body black or spot varnish) directly over underlying ink instead of knocking it out, preventing white registration halos.

**Overscan.** Buffer of adjacent pages above and below the viewport kept painted by `postext-viewer` (two by default) to ensure smooth scrolling within bounded RAM.

**Paper caliper.** Physical sheet thickness measured in micrometres (µm). Multiplied by page count, it determines exact spine thickness on press covers and in Folio 3D.

**Parity (verso and recto).** Side of a page in an open spread: even pages (**verso**) sit on the left and odd pages (**recto**) sit on the right.

**Part colour (`band`).** Live palette token redefined by each `:::part` (`palette="band=…"`) to tint dividers, opener bands, headings, folios, and citations across that part.

**PDF/UA and PDF/X.** Two PDF standards emitted by Postext: **PDF/UA** delivers screen-reader accessibility; **PDF/X** prepares press files with ICC profiles, CMYK, bleed, and spot separations.

**Plate (`plate`).** Full-page illustration placed on its own dedicated leaf—or full bleed with headers and folios suppressed—following its citation.

**Postext bundle (`.postext`).** Self-contained open ZIP archive holding `preset.json`, per-locale Markdown chapters, graphic resources, fonts, and press cover text (`cover.md`).

**PostextViewer (`postext-viewer`).** Official embeddable page viewer that virtualises canvas painting over a sliding window, maps clicks and selections to Markdown ranges, and supports marks, layers, and live editing.

**Preflight.** Automated pre-press audit verifying bitmap resolution (300 dpi), colour space, pure K100 body black, bleed allowance, and hairline minimums before exporting PDF/X.

**Running head.** Top-of-page line displaying the book title on even pages and the current chapter on odd pages via dynamic tokens such as `{chapterTitle}`.

**Running text (continuous flow).** Composition mode where paragraphs, lists, footnotes, and floats flow automatically across columns and pages, contrasted with template-driven composed pages.

**Safe area (`safeArea`).** Protected crop rectangle on a photograph or comic panel ensuring the engine trims only expendable edges when fitting a slot without cutting the subject.

**SCORM.** E-learning course packaging standard compatible with Moodle, exported directly from books containing `:::exercise` blocks.

**Spot ink.** Dedicated press ink outside four-colour CMYK (such as `PANTONE 871 C` gold in this guide) riding on its own `Separation` plate in PDF/X.

**Spot varnish.** Selective press finish (gloss, satin, or matte) applied to chosen regions on its own separation plate and rendered interactively under studio light in Folio 3D.

**TapesKey.** Per-chapter key in `createLayoutWorker` caching paragraph measurement tapes and preserving unchanged page object references for flicker-free `setDocument()` swaps.

**Text anchor (`TextAnchor`).** Compact JSON object storing a UTF-16 range, exact target phrase, and up to 32 characters of surrounding context on each side so marks survive revisions.

**TextRect.** Geometry box that `rangeRects()` returns for each contiguous line slice, carrying bounding `rect`, oriented `quad`, `baseline`, and rendered `fontSize`.

**Trim.** Final physical dimensions of the book after guillotining at the print shop (210 × 280 mm for this guide), sitting cleanly inside the 3 mm outer bleed allowance.

**Typographic colour.** Overall visual evenness of a set block of text when word spacing, hyphenation, and leading hold a calm rhythm free of pale rivers or dark blotches.

**Verovio.** Vector music engraving library loaded on demand by Postext to typeset scores written in ABC, MusicXML, MEI, or Humdrum across columns and pages.

**Virtual Document Tree (VDT).** Immutable intermediate representation of a typeset book recording exact coordinates in physical millimetres and points for every line, glyph, figure, and rule. All four outputs and renderers read the exact same VDT with zero drift.

**WebMCP.** Browser tool interface exposed by the Sandbox allowing AI assistants to inspect chapters, validate Check warnings, adjust layout rules, and edit books live inside the browser with full undo protection, history tracking, confirmation prompts, and clear audit trails across every chapter and every spread without leaving your workspace.
