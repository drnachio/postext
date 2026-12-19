# Postext Document (Markdown) Format Reference

Postext **1.149.0** (`configVersion: 29`). Hand-written line tokenizer + sequential inline passes (not CommonMark/remark).

## 1. Mental Model & Block Types

- **11 `ContentBlock` types:** `heading paragraph blockquote listItem mathDisplay resourceBlock directive containerStart containerEnd code score`.
- **Pre-passes:** (1) `:::when`/`:when`/`when=`/`:var` -> (2) `:gls` -> (3) `<math>`->TeX -> (4) `:index`/`:anchor`/`[text]{#id}` (zero layout impact).
- **Rules:** Unknown syntax prints literally (+ warning); inline `![alt](src)` strips (`gfmInlineImage`). Config owns styling (`type style look template palette`). Blank lines split blocks; wrapped lines join with space (dropped between CJK wide chars; Korean keeps space).
- **No-closer vs Containers:** **Single-line directives** (`:::pagebreak :::columnbreak :::space :::numbering :::toc :::index :::bibliography :::solutions :::glossary ::resource ::catalogue`) **NEVER** close with `:::` (stray `:::` drops: `strayFence`). **Containers & raw fences** (§8-§9) **MUST** close with `:::` — explicitly `:::diecut{die="..."} ... :::` and `:::when{expr} ... :::` (closed BEFORE `:::otherwise ... :::`); `::::page` closes with matching 4+ colons.
- **Dispatch:** (0) code/diagram/music (0-3 sp; indented if `codeStyle.indentedCode`) -> (1) `$$...$$` -> (2) `$$` -> (3) `::resource` -> (4) `::::page`/`::::`/`:::` -> (5) raw fences -> (6) `::bank` -> (7) containers -> (8) single-line directives -> (9) `#` -> (10) list (task->ord->unord) -> (11) `>` -> (12) GFM -> (13) para. Trim 3-9, 11-12; indent only for lists/code.

## 2. Frontmatter

YAML/JSON at start (BOM ok): `---`...`---`/`...`, `---json`...`---`/`...`; rejects `---js`/`---javascript` (`invalidFrontmatter`). Invalid YAML never throws (`metadata={}`).
- **Books:** Ch.1 sets metadata; later blanks (`chapterFrontmatterIgnored`) **except `chapterStyle:` on ANY chapter** (beats `:::part{style}`). Join `\n\n`; breaks via H1 `breakBefore`.
- **Core/style/cite:** `title subtitle author publishDate` (unquoted dates->long UTC in `locale`, Gregorian in Arabic+doc digits; lists->`, `/`، `; quote for verbatim); `chapterStyle` (`chapterStyles[]`), `references` (CSL-YAML), `nocite` (`"@a, @b"`/`"@*"`).
- **`article:` map** (placeholders, XMP, EPUB, HTML `citation_*`, JATS):
  - `type(research-article|review-article|case-report|editorial|letter...) title subtitle shortTitle volume issue fpage` (first page if `pageNumbering.startAt=1`&`fromArticle!=false`), `lpage elocation doi publisherId lang keywords subjects abstract` (body `:::abstract` wins).
  - `journal:{title abbrev issn:{print electronic} publisher ids}`, `dates:{received revised accepted published epub}` (`YYYY[-MM[-DD]]`), `license:{type url statement}`, `copyright:{holder year statement}`, `funding[]:{funder funderId award recipients[]}`.
  - `authors[]:{name:"A B"|{given family suffix} orcid affiliations[] corresponding email roles[](14 CRediT — ASCII hyphen: "Writing - original draft", "Writing - review & editing", NOT en-dash) collab equalContrib}`, `affiliations[]:{id institution department city country ror text}`, `translations:{<lang>:{title abstract keywords[]}}`.
  - **Check digits:** `article.journal.issn.*` & `article.authors[].orcid` validate Mod-11 (`articleMetadata` warning).
- **BITS/EPUB:** `editor/editors translator/translators illustrator/illustrators isbn eisbn doi publisher publisherLocation(place) date edition copyright(rights) license description(abstract) keywords`.
- **`tdm:` (W3C TDMRep, 1.141+):** `{reservation: 1|0, policy: https-url}` or `tdm: 1` -> PDF XMP `tdm:reservation/policy` (any PDF; PDF/A-1/2/3 extension schema) + EPUB OPF `tdm:` metas; policy only with 1; other reservations dropped.

## 3. Headings

- `^(#{1,6})[ \t\u3000]+(.+)$` (1 line; breaks para; closing `#` kept; no Setext). `\\` breaks opener `{titleText}` & `:::part{title}`.
- **Marks (`headings.inlineMarks:true`):** bold, italic (flips slant), sup/sub, `~~strike~~`, `:underline :smallcaps :mark :span`, links, `` `code` ``, `:chip[...]{style}` (omitted from TOC/heads/bookmarks), `:ref @sec: \ref \eqref :swatch $math$`, CJK marks/ruby/`:tcy :upright :sideways`, escapes. Literal: `[^id] [@k] @k :tab`.
- **Trailing `{...}` attrs:** after space/CJK (`# 第一回{style="x"}`). Whole blob must parse (§10), so `{a, b}`, `{.class}`, `{1}`, `{}`, `{紅樓|hóng|lóu}` stay literal; bare flags need space (`# Title {draft}`); non-ASCII keys drop (`attributeKeyInvalid`).
- **Attrs:** `id/#id`, `style` (`headingStyles[]`, opens section until same/higher head or `:::part`; unnumbered via `numbered:false`, no `numbered` attr), `toc=true|yes|1|false|no|0`, `hidden` (silent, breaks/counts/TOC/bookmarks), `startAt`(>=1), `dropcap/dropCap`(flag[3]|`false|no|0|none`|int>=1), `jidori`(ems,`0` off), `indent/firstLineIndent`(bare=ems,`0` resets), `dir=ltr|rtl`, `slot`, `when` (filters head+section w/ `conditions`/`variables`), `sec-type`(JATS), custom keys (`{attr.<key>}`, H1 heads, `toc.subtitle.attr`).

## 4. Paragraphs, Escapes & Line Breaks

- **Boundaries:** blank line, `#`, `>`, unord/task list, `:::`/`::::page`, code fence, `[^id]:`, GFM break/table, whole `$$`. **Never stops at** `1.` or `::resource{...}` — add blank lines.
- **Hard breaks:** trailing `\` or `\\ ` (`bodyText.justifyHardBreaks`). **Two trailing spaces do NOT break.** Trailing `\` on last line or `\\` before non-space stays literal. List items = 1 line (`\\ `).
- **Block escapes** (line start, non-code/math): `\- \# \> \::: 1\. 1\) ١\. ۱\.`; `\\- x`->`\- x`. Use `—` (U+2014) for dialogue.
- **Inline escapes:** `\* \_ \^ \~ \+ \` \@ \$ \[ \] \! (before [) \: (before ASCII) \\` (before escapable/space/EOL; EOL `\` = `end\\\`).
- **Literals:** intraword `_` (`snake_case`, URLs; CJK allows `_`: `中文_斜体_中文`), `^_^`, `^o^`, ranges (`3~5`, `周一~周五`).
- **Given breaks:** trailing `{breaks="42:a1b2c3,87-:d4e5f6"}` pins UTF-16 offsets (`-`=discretionary hyphen kept whole in `/ActualText`/copy/EPUB; `:4-8 hex`=FNV-1a `lineBreakHash`).
- **Unicode/HTML:** U+00A0/U+202F/U+2007 glue; U+2060 ZWJ; U+2002/U+2003 breaking; U+00AD soft hyphen (leading `\u00ADword` suppresses hyphenation); leading U+3000 drops; full-width (`：：： ＃  ＊＊`) literal (`fullwidthMarkup`); HTML literal except `<math>` & GFM `<br>`.

## 5. Inline Marks & Directives

**Pass order (earlier shields later):** `` `code` `` -> `[[gaps]]` -> `:chip/:conum` -> `[^id]` -> `:ref/@sec:/\ref` -> `[@cite]` -> `:swatch/:icon` -> `$math$` -> `:tab/\t` -> hard breaks -> `:underline/:mark/:smallcaps`/orientation/annotations/links/inline-image strip/`~~strike~~`/`++...++`/bold/italic/`^sup^`/`~sub~`.

- **Marks:** `**x**`/`__x__`, `*x*`/`_x_`, `***x***`/`___x___` (`**a *b* c**` ok; `*a **b** c*` fails; escape `\*`); `^sup^`, `~sub~` (`T~0~^2^` stacks); `~~strike~~` (`~~H~2~O~~` ok); `:underline[...]` (nests); `++underline++` (`bodyText.plusUnderline:true`, `\+\+`).
- **Styles/code/links:** `:smallcaps[...]` (70%, 1 line); `:mark[...]{style}` (`highlightStyles`); `:span[...]{style}` (`characterStyles[]`, nests, innermost wins, `unknownCharacterStyle`); `` `code` `` (`codeStyle.inline`); `[text](url)` (`http|https|mailto|tel|ftp`/rel/`#id`, balanced parens, `<url>` for spaces, `"title"` ignored, `links.print`).
- **`:ref{id [style] [case] [text]}`** (braces only; atomic; body/heads/captions/notes/cells; NOT in `:chip`): `style=default|number|full|title|page|pageNumber`, `case=lower|upper|capitalize`, `text` verbatim (no `}`). First `:ref` places float (`position:'paragraph'`/`citingPage:true`).
- **Pandoc/LaTeX & anchors:** `@sec:id [@fig:id] [-@tbl:id] @Sec:id` (`sec|fig|tbl|eq|lst`; else cite); `\ref{id} \eqref{id}`, `~`=NBSP. Anchors: `{#id}`/`id="..."`, `:anchor{#id}`, `[text]{#id}`.
- **Citations:** `[@k] [-@k] @k` `@k [p. 33]` `[prefix @k, loc, suffix; @k2]` (`p./pp./pág./页 chap./cap./章 sec./§ fig. vol. n. l. para. col. bk. pt. v./vv. no. op. s.v. art.`, bare #). Body/captions/notes only.
- **Footnotes:** `[^id]` (body/lists/quotes/callouts) + `[^id]: text` (breaks para; never splits cols).
- **Index:** `:index[text]{...}` (visible) or `:index{term="..."}` (invisible, prior word): `term="Main!sub!leaf" sub index sort yomi/reading (auto kana ruby) main (bold) range=start|end see seealso`. Avoid `word::index` (`word:index{...}:`); not in captions/cells/code.
- **`:chip[text]{style}` & AcroForm:** boxed unbreakable (body/heads/captions/notes/cells; not callout `title`; `:chip[ ]` blank; `:chip[]` literal; inner marks ok, no refs/swatches/math). **Form fields** (`field="a.b"` on `:chip[def]{...}`, `pdfGeneration.forms`): `field kind=text|number|checkbox|choice` (`number` from `format`/`calc`), `format=currency|decimal|integer|percent`, `calc` (`sum|product|min|max|avg`, `.` decimal, `readonly`), `on` (def `Yes`; `"1"` math), `options="A|B" readonly required multiline tooltip`.
- **`:conum[N]` / `:conum[N]{of="lst:id"}`** (code-callout glyph); **`:swatch{color size border borderWidth borderColor radius gap}`** (`#rgb/#rrggbb`/palette, `size` `0.75em`, `border="none"|"<w> <col>"`, bare=`pt`); **`:icon[alt]{resource|glyph [font]|line=solid|dashed|dotted size color}`** (labels/captions/notes/cells; `size` `0.75`).
- **`:tab{at align leader gap decimal}` / `\t`:** `at` (len/`50%`/`end`), `align=start|end|center|decimal`, `leader="."|". "|"·"|"_"|"-"|rule`, `gap`, `decimal`. `\t` needs `tabStops`/`tabInterval` (leading `\t` trims -> `:tab`). Not in heads/captions/cells.
- **CJK/Bidi/Vert:** `:dots[...]{style=dot|circle|sesame fill=open|filled pos=over|under}`, `:name[...]`, `:book[...]`, `:ruby[base]{rt group mode=mono|group|jukugo pos=over|under|right align=center|jis|start}` & `{base|r1|r2}` (`\{`/`\|`), `:warichu[...]{open close}`, `:ltr[...]{lang}`/`:rtl[...]{lang}`, `:sideline[...]{style=solid|double|wavy|dotted pos=over|under}`, `:kunten[字]{kaeri okuri tate}`, `:tcy[...] :upright[...] :sideways[...]` (vert).
- **Cond/vars/gls:** `:when[text]{expr}` (§8); `:var{name}` (`[name]` if unset); `:gls/:Gls/:glspl/:Glspl` (`:gls[custom]{id ...}`: `id form=short|long|full|term|symbol plural case=cap|capitalize|upper|lower nolink link=true|false|none`; heads=short unlinked/uncounted).

## 6. Lists, Blockquotes, GFM & Math/MathML

- **Lists:** `[-*+] `, digits (ASCII/`١.`/`۱.`) + `.`/`)` (no `a.`/`i.`->`numberFormat`), tasks `[-*+] [ ]/[x]/[X]`. 1 line/item (`\\ `), depth 1-5 (>=2 cols; tab=4), literal #s, ends at non-list block.
- **Blockquotes:** consecutive `>` join into 1 block (no nesting/lists/heads; multi-para->`:::paragraphs{style="quote"}`).
- **GFM (`markdown.compat:'gfm'`, def `v>=23`):** Pipe tables (`\|`, `<br>`, breaks para; `Table: Caption {#tbl:id}` <=1 blank->float `table`, else `here`). Images (`![alt](src "title")`, `[![alt](src)](href)`, `![alt][id]`/`![alt][]`, `{#fig:id}`; title->float `figure`, else `markdown.figurePlacement`=here). Line ending in 2+ spaces (not last of para) = hard break like `\` (`markdown.trailingSpaceBreaks`, def `v>=29`). Breaks `---`/`***`/`___`->`bodyText.sectionBreak`; ref links `[text][id]`+`[id]: url "title"`; `<https://...>`, `<a@b>`. Snippets (cells/captions/notes): emphasis, scripts, strike, `:underline`, escapes, `:ref :swatch :icon :chip :smallcaps`, Pandoc `$...$`, `\\`/`\` (`\n` splits cell paras; hanging bullets); cites in captions/notes only.
- **Math (MathJax TeX, `AllPackages`):** `$...$` (`\$`, `$a$$b$`=2, `unclosedMath`; `$` in image alt text/link addresses is text, 1.148+); display `$$...$$`/`$$`...`$$` (`unclosedMathBlock`; breaks para; line after `$$` flush `continuesParagraph`). `\label{eq:id}` numbers/anchors (`align`/`gather` unless `\nonumber`/`\notag`); `\tag`/`\tag*` uncounted.
- **MathML (`markdown.mathml:true`, def `v>=27`):** `<math>`/`<mml:math>`->TeX (`display="block"`/`mode="display"`->display, `id`->`\label`; `<semantics>` `application/x-tex` direct; warns `mathmlInvalid mathmlContentOnly mathmlElement`).

## 7. Code, Diagram & Music Fences

0-3 sp + 3+ `` ` ``/`~` + info; close>=open; literal body; unclosed->EOF (`unclosedCodeBlock`).
- **Code:** ```` ```lang {attrs} ```` (or bare `key=val`/title). Highlight: `js ts python bash console json css html xml markdown sql`. Attrs: `id/#id title label lineNumbers (linenumbers/numbered,=false) start=N highlight="3,5-7" span=page placement=here|auto|top|bottom|fixed slot callouts (flag/false/"2,5,9-11") calloutComment stripComment=true|false listing`. Strips `// <1> # <1> -- <1> ; <1> <!--1--> /* <1> */ <.> (1) (1)!` (`\<1>` escapes); next ordered list explains; `:conum[N]`/`:conum[N]{of="lst:id"}`.
- **Diagrams (`mermaid dot/graphviz d2 plantuml/puml`; `{listing}`->code):** `id/#id caption (float vs here) type note alt placement=auto|top|bottom|here|paragraph size=page/span=page width align=left|center|right|start|end theme nudge="A:1.5,-0.5" reveal=steps|none listing`.
- **Music (`abc` [1 voice], `musicxml mei humdrum/kern`):** breakable systems (`kind:'score'` numbered); `id/#id style (scoreStyles) alt listing`.

## 8. Block Containers (**MUST close with `:::`**)

Lowercase `name`; bare `:::` closes innermost 3-colon container (`unclosedContainer`). **Shared attrs:** `id/#id dir=ltr|rtl (inherited) lang (inherited; ordered digits) slot when`.

- **`:::callout`:** nestable (nested ignores `span`/`placement`; `:::space` ok): `type title(plain) label span=column|page|side placement=here|auto|top|bottom|fixed wrap=left|right|start|end width(0..1) wrapGap columns`.
- **`:::paragraphs`:** `style align=start|end|left|right|center|centre|justify indent endIndent(ems) dropcap/dropCap(flag|false|lines)`.
- **`:::part`:** divider+barrier (`::section` removed->`:::part{style}`/`chapterStyle:`): `number title(\\) palette="id=#hex, id2:#hex" style(chapterStyles[]) page=false(no/0/off)`.
- **`:::columns`:** in callouts & flow: `count(2-6,def 2) gap rule flow=snake|parallel(def parallel w/ breaks) breaks="3,7" marginTop marginBottom span=page`.
- **`:::paper`:** Folio stock (breaks+barrier; ignored in callouts): `type(uncoated|bookWove|coatedMatte|coatedSilk|coatedGloss|bible|newsprint|cardStock|board) finish(auto|uncoated|matte|silk|gloss) texture(auto|smooth|vellum|wove|laid|linen|felt) grammage bulk textureStrength(0-2) shade showThrough`.
- **`:::diecut{die="..."}` ... `:::`:** **container (MUST close `:::`)** — pages cut with `dieCuts.shapes` (breaks+barrier).
- **Composed/covers:** `::::page{template spread id/#id label palette ...}`...`::::` (**4+ colons**, exact matching closer; bare `:::` never closes; custom attrs->`{attr.<key>}`); `:::frame{slot label title look sheet}` (`look`=`frameLooks[]`; `sheet`: `cover|case|jacket|endpapers|endpaperFront|endpaperBack`); `:::module{template name ...}` (`<name>.<slot>`, def `<template>[n]`, non-nestable).
- **`:::exercise`:** inner `:::solution`...`:::`, `:::hint`...`:::`, `::bank[w1 | w2]{...}`; leading gapless paras=instruction.
  - Attrs: `type style id/#id n title level icon example bank select=one|many columns shuffle=false area=lines|dots|grid|seyes|tianzige|box|none lines cells("4"/"2 2 3") mark=circle|box|underline|highlight hidden size directions="across down diagonal backwards" overlay bar at rect`.
  - **12 types** (inferred: tasks->`choice`, `->`->`match`, `[[...]]`->`gaps`, else `open`): `choice(mcq/quiz/test)`, `truefalse(tf/true-false)`, `gaps(cloze/gap/blanks/fill)`, `match(matching/pairs, - A -> B, - -> distractor)`, `order(ordering/sequence)`, `scramble(/ or space)`, `sort(sorting/classify/categories, - Cat: a, b)`, `mark`, `open(free/essay/answer)`, `wordsearch(word-search, - WORD bullet list)`, `crossword(crossword-puzzle, - WORD: clue)`, `arithmetic(operations/column/vertical, + - − × x * · ⋅ ÷ : /)`.
  - **Gaps:** `[[ans | alt]]`, `[[a | (b) | c]]`, `[[{春天|chūn tiān}]]`, `\|`; `{width mark key at rect lines}`.
  - **Overlay (`overlay` in `::::page`):** 0 print blocks; `at="#frame"` / `rect="x y w h"` (`mm|cm|in|pt|px|em|%`); item attrs `{at rect lines trueAt trueRect falseAt falseRect correct}`. **In `:::exercise{overlay type=gaps}`, every `[[answer]]` gap needs its own `{at="#frame"}` or `{rect="x y w h"}`** (fence `at` alone->`overlayRegionMissing`).
- **Article parts (JATS; inline, close `:::`):** `:::abstract{lang title}`, `:::acknowledgments`/`:::acknowledgements`, `:::data-availability`, `:::conflict`, `:::supplementary{href|src|file id title label}`.
- **Conditionals (**close `:::when` BEFORE `:::otherwise`**):** `:::when{expr}`...`:::` + optional `:::otherwise{expr}`/`:::otherwise`...`:::`. Expr: `axis=val`, `axis="a b"`/`a,b`/`a|b`, `axis!=v`, bare, `output(pdf|canvas|html|epub|print|screen)`, `locale`(prefix), `and`/adjacent, `or`, `not`/`!`, `(...)`. `when=` needs `conditions`/`variables`.

## 9. Raw-Body Fences & No-Closer Directives

### Raw-Body Fences (**MUST close with `:::`**)
- **`:::verse`:** `layout=lines` (spaces=indent, `+ ` stepped, trailing `\` blank) or `bayt` (`||`/` \\ `). `layout style dir lang align=center|start gap width ornament keepSpaces indentStep (0.5em) turnover=hang|right hang turnoverMark stanzaSpace keepStanzas tighten numbered=false lineStart interval`.
- **`:::references{format=bibtex|biblatex|bib|csl-json|json|csl-yaml}`:** raw bib data (auto-detects).
- **`:::terms`:** YAML map/list: `id kind=term|acronym|symbol term plural short shortPlural long longPlural symbol unit description sort list (main/abbreviations/symbols) see seeAlso/see-also check:false`.
- **`:::figure{resource slot alt caption note listCaption link}`:** `::label[text]{at="anchor"|"x% y%" style [leader|leader=none]}`, `:::label{at style [leader]}`...`:::`, `::alt[...]` (`::alt[]` decor), `::caption[...]{short="..."}`, `::note[...]`.
- **Comics (`:::page{split spread gutter ...}` [3 colons] / `:::strip{...}`):** `::panel{art focus text valign=middle|bottom box shrink}`, `speaker{attrs}: text`, `caption:`, `sfx{at rotate}:`, `note:`.

### No-Closer Single-Line Directives (**NEVER close with `:::`**)
- `:::pagebreak{parity=odd|even|always-odd|always-even center}` (`always-*` blank; `center` until next `:::pagebreak`) | `:::columnbreak` (col/linked frame).
- `:::space{lines}` (`0<lines<=20`, def `1`; dropped at tops; works in callouts/cols/paras/ruled frames) | `:::numbering{format startAt lines}` (`1/i/I/a/A`/CJK `一`.../Arabic `١`/`أبجد`...; `lines=N` restarts line #s).
- `:::toc{levels keep=part|1..6|none of label=prefixed caption=sentence}` (`of="figure,map"`).
- `:::index{index}` | `:::bibliography{scope=book|chapter|new title}` (`ref-<key>`) | `:::solutions{scope=book title}` (**prints its own localized heading — omit `## Solutions`**) | `:::glossary{list}` (`main|abbreviations|symbols|<custom>`, `gls-<id>`).
- `::resource{id="..." slot="..." link="..." when="..."}` (**double quotes on `id`/`link`; blank lines around it**; wrap in `:::when` if conditional+kept).
- `::catalogue{first last numbers}` (**cover MD only**: expands `production.collection.catalogue` into `cover-catalogue`/`cover-catalogue-current`).

## 10. Attribute Grammar & Design Placeholders

- **Grammar:** ASCII keys `[A-Za-z_][A-Za-z0-9_-]*` (`attributeKeyInvalid`); `#id`=`id="..."` (Unicode/`_-.:`); `=`/`＝`; `"..."`, `'...'`, `“...”`, `「…」`, bare; bare `flag`->`""`; last duplicate wins; Arabic-Indic/Persian digits ok. **No quote escaping** (switch quotes); **no `}` in values**.
- **Design placeholders (config slots ONLY — literal in Markdown; `{{`/`}}` escape):**
  - **All:** `{pageNumber} {totalPages} {bookTotalPages} {title} {subtitle} {author} {publishDate} {chapterTitle} {chapterNumber} {partTitle} {partNumber} {var.<name>} {attr.<key>}` (heading->H1; `::::page` beats H1).
  - **Header/footer:** `{chapterTitleAtTop} {chapterNumberAtTop} {firstMark.<key>} {lastMark.<key>}`.
  - **Heading/part:** `{titleText} {number} {numberDecimal} {numberRoman} {numberRomanLower} {numberAlpha} {numberAlphaLower} {numberWords} {numberWordsLower} {numberOrdinalWords} {numberOrdinalWordsLower} {numberHan} {boxText} {boxText.<n>} {leader}` (`toc.parts.design`).
  - **Composed decoration:** `{headingNumber} {headingNumber.<frame>}`.
  - **Article:** `{authors} {affiliations} {correspondence} {doi} {doiUrl} {journal} {journalAbbrev} {volume} {issue} {pages} {citation} {received} {accepted} {published} {license} {keywords} {articleType} {translatedTitle.<lang>} {translatedAbstract.<lang>} {translatedKeywords.<lang>}`.
  - `{publisher}` is **not** built-in (use `{attr.publisher}` / `{var.publisher}`).
