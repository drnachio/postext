# Source Formats: Extraction Recipes & Commands

Every port needs **content** (structured DOCX/IDML/EPUB/XML > PDF) + **design** (rendered PDF for geometry/grid/type/colour/furniture/placement). Start: `python3 scripts/inventory.py SOURCE` (fonts, styles, boxes, media, spots, index/scan pages, next step).

|Source|Content|Design|Notes|
|---|---|---|---|
|Print PDF|`pdf_extract.py`|Same PDF (`measure_layout.py`, rasters)|Most common|
|Scan PDF/img|`ocrmypdf`→PDF path|Rasters|`size:[min,max]` bands|
|Word `.docx`|`postext import-docx` / `pandoc_to_postext.py`|PDF+`inventory.py`|Word styles = roles|
|PPTX|`pandoc_to_postext.py --split-level 2`|Slide exports|Redesign book/cat|
|ODT/`.doc/.ppt`/Pages|`soffice --headless --convert-to docx`|PDF export|Keeps style names|
|EPUB/HTML|`pandoc_to_postext.py` / DOM|CSS+PDF/shots|Strip nav/boilerplate|
|InDesign `.indd/.idml`|IDML+print PDF→`idml_extract.py`|Print PDF|`import-idml --report`=inventory|
|LaTeX|`pandoc_to_postext.py`|Compiled PDF|`$…$` & `\index`; Lua filter|
|MD (GFM/Pandoc)|Native `markdown.compat:'gfm'`+`normalizeGfm`|—|Convert divs/grid tables/`@fig:`|
|XML (CNXML/JATS/BITS/DocBook/TEI)|`pandoc` or 2-pass ElementTree|Publisher PDF|Pass 1: ids; Pass 2: MD|
|Plain text (Gutenberg)|Heading-regex split|—|`_it_`→`*it*`; stanzas→`:::verse`|
|Aozora Bunko|`aozora.py` (CP932 `.zip/.txt`)|Base ed. (底本)|Ruby, bōten, indents, 外字|

## 1. PDF & Scans

1. `python3 scripts/inventory.py book.pdf` — TrimBox vs MediaBox, book-vs-PDF offset.
2. `python3 scripts/pdf_extract.py roles book.pdf --pages <body pages> > roles.json` — map `(font,size,colour)` → `body,h1–h6,caption,footnote,callout:<type>,callout-title:<type>,paragraphs:<style>,credits,skip` (heads, folios, marginal nums, art labels); disambiguate via `top_mm/x_mm`.
3. `python3 scripts/pdf_extract.py markdown book.pdf --roles roles.json --out draft --lang es` — cols+bands, cross-page joins, vocab de-hyphenation, ligatures, sheared italic (≥0.15), en/em/NNBSP, `^sup^/~sub~`, bullets, footnotes, `:ref` (`--no-link-refs --refs-from resources.json`), caption stubs, ruled `table` (`--no-tables`).
4. `python3 scripts/pdf_figures.py stubs book.pdf draft/resources.json --out-dir project/resources` — sRGB bitmaps, SVG+PDF master (`--format both`); manual: `pdf_figures.py crop`.
5. `python3 scripts/extract_tables.py book.pdf --pages N [--full|--plain|--header-rows K]` — `align,verticalAlign`, bold, `background,colSpan/rowSpan+hiddenBy`, group bands, `tableStyle`. Merge "(cont.)" tables (drop repeat headers); PyMuPDF 2.0 can merge tables ~40 pt apart — clip separately.
6. Index (final ch.): `index_marks.py parse` + `place` (`playbooks.md` A10).
7. Scans: `ocrmypdf --language spa+eng --deskew scan.pdf ocr.pdf`, then PDF path with `size:[11,13]`.

**Gotchas**: own roles for sidebars/pull quotes; rejoin mid-sentence split boxes & place after para; check superscripts (notes vs chem/units); Symbol/Wingdings/PUA→Unicode; lowercase small caps→`:smallcaps[…]`; dot-leader menus/casts→`:tab`+`tabStops`; cut vector infographics or transcribe.

## 2. Word (`.docx`) & PowerPoint (`.pptx`)

- **Sandbox**: Text panel → *Import a Word document* / *Export to Word* / round-trip edits.
- **CLI (preferred)**: `postext import-docx manuscript.docx -o draft/ --locale es --config design.json --template map.json --report --json` — H1 split (`--no-split`), images (Word print res), tables, strips caption labels, `[^n],:index`, OMML (`$…$`), `:tab`, lists, tracked insertions (drops deletions/comments/EMF/WMF/TIFF [`unsupportedPicture`]/heading notes [`headingNote`]), char spacing→`letterSpacing` (`styleTracking`).
- **Template JSON** (`postextWordTemplate` or `{paragraphs,characters,options}`): para `body,heading(level,style?),paragraphs(style),verse,callout/calloutTitle(type),quote,caption,markup,chapter,drop`; char `text,bold,italic,boldItalic,smallCaps,sup,sub,chip,markup,drop`; opts `lineBreaks:break|space|paragraph,directFormatting:keep|ignore,manualHeadings:0..6,pageBreaks:drop|keep,images,tables`.
- **Export/merge**: `postext docx my-book -o book.docx [--variant formatted|semantic|facsimile] [--no-embed-fonts]`. Proofreader merge: `postext import-docx book.docx my-book --dry-run` (3-way; exit 3 on conflicts; never initial port).
- **Pandoc fallback**: `inventory.py doc.docx`, `pandoc_to_postext.py doc.docx --dump-styles`, `--style-map map.json`. Rewrite `--notes endnotes`→`[^n]`, `:tab`+`tabStops`, EMF/WMF via `soffice --headless --convert-to png`, accept tracked changes first.
- **Journals / PPTX**: authors/affiliations/ORCID/DOI/dates/licence→YAML `article`; abstract/ack/data-availability/conflict/supplementary→`:::`. PPTX: `pandoc_to_postext.py deck.pptx --split-level 2 --shift-headings -1 --speaker-notes keep|callout`.

## 3. EPUB, HTML, LaTeX, Markdown & Code Callouts

- **EPUB/HTML**: `pandoc_to_postext.py book.epub` (spine order, H1 split). Web: strip nav/boilerplate, `figcaption` captions, MathJax `\(…\)/\[…\]`→`$…$/$$…$$`.
- **LaTeX**: `pandoc_to_postext.py paper.tex` keeps `$…$/$$…$$` (glue mid-para display math) & `\index`→`:index`; Lua filter for macros.
- **GFM/Pandoc**: native `markdown.compat:'gfm'`; fix `gfmImageUnresolved/gfmInlineImage`, `normalizeGfm` once; convert Pandoc grid tables, `:::{.class}`, `@fig:`.
- **Code callouts** (fence markers + `{callouts}` / `codeStyle.callouts.enabled:true` + ordered list after): AsciiDoc `<1>/// <1>/<.>/<!--1-->` (list→`1.`, renumber `<.>`); DocBook `<co>/<calloutlist>/<areaspec>` (`// <n>`+list or `callouts="3,5"`); Quarto `# <1>`/MkDocs `# (1)!` (keep); O'Reilly/Manning ❶/Word ①–⑳→strip glyph, `// <n>`+list, prose `:conum[1]`.

## 4. InDesign (IDML)

- **Importer vs Port**: `postext import-idml` copies literal frames (round-trips/one-off flyers only). Maintainable ports: `idml_extract.py` + print PDF.
- **Inventory**: `postext import-idml source/Book.idml --report --json > work/idml-report.json` (styles, stories, fonts, missing links, tables, `textOnPath/rotatedCell/nestedStyles/grepStyles`). Never start ported chapters from its MD.
- **Package**: File›Package (IDML+Print PDF+`Document fonts/`+`Links/`). `.ai`/vector `.pdf/.eps`→`convert_assets.py`; `.psd/.tif`→`images.py prep`.
- **Extract**: `python3 scripts/idml_extract.py roles source/Book.idml > map.json` then `python3 scripts/idml_extract.py markdown source/Book.idml --map map.json --out draft` — story-order text (re-add `:underline[…]/~~…~~`), tables, anchored stubs, endnotes, `:index` (`index-crossrefs.md`), `palette.json` (CMYK). Place side/page boxes from PDF; `TabList`→`:tab`+`tabStops`, tab-led eqs→`:::paragraphs{style="equation"}`, tightened copy→`compact`.
- **Back-export**: `postext idml my-book -o book.idml [--text thread|frames] [--lines keep|reflow] [--spreads facing|single] [--images embed|link] [--fonts] [--conditions all|active]`.

## 5. XML (CNXML, JATS, BITS, DocBook, TEI) & Plain Text

- **XML**: `pandoc` (`jats/docbook`) or 2-pass ns-aware ElementTree (Pass 1: fig/table ids; Pass 2: MD, `<link>`→`:ref`, boxes→callouts, unnumbered tables→unnumbered `table` resources).
- **MathML**: ≥1.137 (`markdown.mathml`) reads `<math>` & `<math display="block" id="eq:1">` natively (TeX annotation first, else Presentation MathML; check `mathmlInvalid/mathmlContentOnly/mathmlElement`). Older: `mathMLToTex(xml)`.
- **JATS**: `front/article-meta`→YAML `article` (`contrib`/ORCID/affiliations/CRediT/email, `aff`/ROR/country, `journal-meta`, `pub-date/history`, vol/issue/fpage/lpage/elocation, DOI, permissions, keywords, funding, translations); `:::abstract/acknowledgments/data-availability/conflict/supplementary{href}`; `sec/@sec-type+@id`→`## Methods {#sec-methods sec-type=methods}`; `element-citation`→`:::references`. Check: `postext jats book/ -o out/article.xml`.
- **BITS**: `book-meta`→ch.1 YAML (`title,author/editor/translator,isbn/eisbn,publisher,publishDate,edition,copyright/license`); `front-matter`→unnumbered ch.; `book-part`→`:::part`/ch.; `book-back`→`:::references/bibliography/terms/glossary`/`:index`/`:::index`. Check: `postext bits`.
- **Gutenberg plain text**: heading regex (skip TOC), `_it_`→`*it*`, escape `*/_`, sentence-case ALL-CAPS, 2+ short lines (≤~58 chars)→`:::verse{style="verse"}`.

## 6. CJK, Japanese (Aozora) & Arabic

- **CN/KR**: horiz PDF→`pdf_extract.py`; vert PDF (直排)→`page.get_text("dict")` (`dir==(0,1)`, cols `x` desc, chars `y` asc, tiers `y` then `x`, 2-char drop=new para, rejoin horiz nums, drop fore-edge heads). Scans: `ocrmypdf --language chi_sim|chi_tra|chi_sim_vert|chi_tra_vert`. IDML: `idml_extract.py` (`RubyFlag`→`:ruby`, `Tatechuyoko`→`:tcy`, `KentenKind`→`:dots`, `Warichu`→`:warichu`; `CjkGridPreference/KinsokuSet/Mojikumi`→`cjk`). Word/EPUB: `tbRl/w:eastAsianLayout/w:ruby/writing-mode:vertical-rl/<ruby>/text-emphasis`; strip U+3000. No unasked Simp↔Trad (`OpenCC`+quotes). **KR**: `locale:'ko'` (keep-all, KS X 1026-1, `Noto Serif/Sans KR`; `cjk.wordBreak:'normal'` for syllable breaks; `maxJustifyTracking` ~30).
- **JP & Aozora**: `<id>_ruby_<n>.zip` (**CP932**, never iconv `SHIFT_JIS`):
  ```bash
  python3 scripts/aozora.py 773_ruby_5968.zip -o draft/ja/01.md --styles styles.json \
    --credits credits.json --report report.json [--ruby directive] [--heading-levels 1,2,3] [--blank-lines drop]
  ```
  API: `from aozora import convert; r = convert(path)`. Maps `漢字《かんじ》`/`｜base《よみ》`→`{漢字|かんじ}` (spaces/directive→`:ruby[…]{rt="…" group}`), left ruby→`pos=under`, 傍点→`:dots`, 傍線→`:sideline`, 縦中横/横組み→`:tcy/:sideways`, 割り注→`:warichu`, 訓点→`:kunten`, 見出し→`#/##/### {indent="N"}`, 改ページ/改丁/改見開き/改段→`:::pagebreak/:::columnbreak`, strip U+3000 (flush→`aozora-f0`), 地付き/地上げ→`aozora-end/aozora-endN`, JIS X 0213 外字 (`〓`), `／＼`→`〳〵`, `～`→`〜`, half→full katakana. Colophon `credits` (PD: JP≤1967, EU≤1955, US<1931). NDL IIIF: `dl.ndl.go.jp/api/iiif/<pid>/manifest.json` (PD; pace). Scans: `ocrmypdf --language jpn|jpn_vert`. Keep 旧字旧仮名, kanji nums, full-width Latin, IVS; no blanket NFKC or JP word spaces.
- **Arabic**: logical vs visual (reversed U+FB50–FEFF→reverse Arabic runs, NFKC, restore shadda+vowel UTR #53); strip tatweels (U+0640). Scans: `ocrmypdf --language ara`. Word: `w:bidi/w:rtl/w:rFonts w:cs/w:szCs`; LTR→`:::paragraphs{dir=ltr}`. IDML ME: `ParagraphDirection/Kashidas/DigitsType`. EPUB/HTML: `dir="rtl"`, `:ltr[…]`. Wikisource `{{أبيات|… \\ …}}`→`:::verse` (`||`). Keep orthography & `، ؛ ؟`; never NFC/NFD over vocalised text.

## 7. Special Inks, Die-Cuts, Print Covers & Conditions

- **Inks/die-cuts**: `inventory.py`+`ink_finishes.py` detect PDF Separation/OCG & IDML Spot swatches/layers (`metallic,fluorescent,white,varnish,foil,dieLine:true` for `CutContour/Die/Troquel/Stanzform`). Confirm finish/press order. Spots in palette `spot.finish`/`print.inks`, dies in `dieCuts.shapes` (`corners/outline` via `dieCuts.pages`/`:::diecut{die=…}`/template `cut`), plate in `print.dieLine.ink`. Never paint finishes/dies into figure art.
- **Print covers**: measure sheet (`inventory.py/pdf_regions.py`: trim, bleed, spine, flaps, folds; hardcover ~15 mm turn-in+joints). Add `production.versions[]` per binding + ISBN (`workIsbn` series). Spine from `folio.paper` (grammage+bulk 1.0–1.5); check `postext cover book.postext --json` (`cover.spineMm`); `spineOverride/spineAllowance` only if >1 mm off. Spine text: `topToBottom` (ISO 6357) vs `bottomToTop` (ES/FR/DE), `minSpine` 6 mm. Art/grounds/bands/logos/finishes in `cover.*`, extra sheets in `cover.sheets` (`case/jacket/endpapers/endpaperFront/endpaperBack`), blurbs/flaps in `cover.md` (`:::frame{slot="…"}`) via `cover.textBoxes` (restyle `cover-title/cover-subtitle/cover-author/cover-spine`; empty `front` hides metadata), series in `production.collection.catalogue`+`::catalogue`. Proof: `postext cover book.postext -o cover.pdf` & `-o proof.png --guides`.
- **Conditions**: map DITA `.ditaval`, Quarto `.content-visible`, AsciiDoc `ifdef`, Sphinx `.. only::`, LaTeX `\newif`, Flare, InDesign (`postext import-idml`→`:when/:::when`/axes/variants/variables), Word hidden text→`conditions.{axes,variants}`+`variables` (`$by`). Check: `postext check book/ --all-variants`.

## 8. Rights & Glyphs

- **Rights**: keep owned/licensed text & images; replace unlicensed third-party assets only with verified CC0/PD/Wikimedia Commons (credit in `note`+credits). Licensed fonts: `"redistributable":false` + measured open `fallback`.
- **Glyphs**: `fonts.py info` + `lint_project.py` (CJK/Greek/IPA/emoji); fix via donor glyphs, dedicated style, or broader face.
