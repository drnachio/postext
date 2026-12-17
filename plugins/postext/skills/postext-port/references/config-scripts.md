# Scripts, Locales, CJK, RTL & Font Subsetting Reference

Postext 1.139.10 (`configVersion: 27`). Reference for `locale, direction, numerals, hyphenation, cjk`, numeral styles, script conventions, `fonts.py subset` (`--ranges`).

## 1. Locales, Direction, Numerals & Hyphenation — `locale`, `direction`, `numerals`, `hyphenation` (`HyphenationConfig`)

- `locale` (`LocaleTag = HyphenationLocale|string`, def `en-us`): BCP 47 tag for hyphenation, built-in strings (`resourceTypes`, continuations), CJK/RTL/Cyrillic defaults, PDF `/Lang`. Ignores region except `en-GB`→`en-gb`; script splits dual-script (`sr` vs `sr-Latn`). Unbundled Latin→`en-us` (`hyphenationFallback`).
- `direction` (`DocumentDirection`: `auto|ltr|rtl`, def `auto`): infers RTL from Arabic/Hebrew/Syriac/Thaana/N'Ko/Adlam + `page.binding:auto`→right. Override `{dir=ltr|rtl}`, `:ltr[…]`, `:rtl[…]`.
- `numerals` (`NumeralsSetting = auto|DigitSystem`, `DigitSystem = latn|arab|arabext`, def `auto`): generated decimal digits (folios, counters, lists, notes): `latn` 0–9, `arab` ٠–٩ (Mashriq `ar`), `arabext` ۰–۹ (`fa/ps/ur-IN`); Maghreb `ar-MA/DZ/TN/LY/MR/EH`→`latn`; `-u-nu-*` overrides. Author text untouched.
- `TextAlign`/`TextAlignKeyword`: `left|justify|center|right` + `start|end` (flow-relative). `FigureStyle`: `default|oldstyle|lining|tabular|proportional|oldstyle-tabular|oldstyle-proportional|lining-tabular|lining-proportional` (`onum/lnum/tnum/pnum`). `KashidaSetting`/`KashidaPatterns`: `bodyText.kashida` (`auto|none`), `bodyText.kashidaPatterns` (`auto|naskh|simple|nastaliq`).
- Bundled `HyphenationLocale` (54): `en-us, en-gb, es, fr, de, it, pt, ca, nl, el, grc, ru, uk, be, bg, sr, mk, kk, ky, tt, ba, tg, mn, pl, sk, sv, da, nb, nn, fi, is, et, lt, hr, sl, sr-latn, tr, cy, ga, eu, gl, af, la, hi, mr, bn, as, pa, gu, or, ta, te, kn, ml`.
- `HyphenationConfig` (`bodyText.hyphenation`; `CompositionRule=allow|warn|avoid`): `enabled:true` (off CJK/RTL/SEA), `locale:HyphenationLocale` (must be one of the 54 bundled tags even when `enabled:false`, e.g. keep `'en-us'` on CJK/Arabic — setting `'zh-Hant-TW'` emits `unknownConfigValue`), `ragged:false`, `zone:Dimension` (`3em`, 0=always), `compounds:true` (false=own hyphen only), `exceptions` (TeX: `'Alice'` never, `'You-Tube'` only there; lower=any case, cap=cap only), `exceptionsByLanguage` (wins), `minWordLength:5` (4 ca), `leftMin:2`, `rightMin:2–3`, `capitalized:true` (avoid false DE), `fewerHyphens:0..10` (+50/step), `ladders:allow`, `maxConsecutive` (1 ES, 2–3 EN), `ladderPenalty:30000`, `lastWord:allow` (`lastWordDivided`), `lastWordPenalty:30000`.

## 2. Numeral & Counter Styles (`NumeralStyle`, `CyrillicNumeralStyle`, `EastAsianNumeralStyle`, `ArabicNumeralStyle`)

- `NumeralStyle`: `decimal|decimal-02|upper-alpha|lower-alpha|upper-roman|lower-roman` | `EastAsianNumeralStyle` | `ArabicNumeralStyle` | `CyrillicNumeralStyle` (`NumberFormatStyle` omits `decimal-02`). Aliases: `1/01/A/a/I/i`.
- `SpelledNumeralStyle` (heading templates): `{1:words|Words|WORDS|ordinal|Ordinal|ORDINAL}` + `-masculine(-m)|-feminine(-f)|-neuter(-n)|-classical` (Arabic `مائة`).
- `CyrillicNumeralStyle`: `lower-/upper-` + `russian` (no `ё й ъ ы ь`), `ukrainian, belorussian, bulgarian, serbian, macedonian`; tokens `а/А` follow doc lang (def Russian).
- `EastAsianNumeralStyle` (15): `simp-chinese-informal, trad-chinese-informal, simp-chinese-formal, trad-chinese-formal, japanese-informal, japanese-formal, hiragana, katakana, hiragana-iroha, katakana-iroha, cjk-decimal, cjk-heavenly-stem, cjk-earthly-branch, circled-decimal, fullwidth-decimal` (tokens `一, 壱, あ, ア, い, イ`).
- `ArabicNumeralStyle` (6): `arabic-indic` (١٢٣), `persian` (۱۲۳), `arabic-abjad` (additive), `arabic-abjad-maghrebi`, `abjad` (أ ب ج د هـ), `hijai` (أ ب ت ث). `arabic`=European 0–9.

## 3. East Asian Typography — `cjk` (`CjkConfig`)

More CJK chars than spaces→CJK composer; Latin quoting CJK keeps Knuth–Plass. `auto` maps `locale`: `zh/zh-Hans/zh-CN/zh-SG`→`mainland`, `zh-Hant/zh-TW`→`taiwan`, `zh-HK/zh-MO`→`hongkong`, `ja/ja-*`→`japan`. Korean (`ko`, no `CjkRegion`): `lineBreak:basic, punctuationWidth:fullwidth, compressAdjacent:false, trimLineStart:false, wordBreak:keep-all`.

All 24 `CjkConfig` fields:
- `region`: `auto` | `CjkRegion` (`mainland|taiwan|hongkong|japan`); `lineBreak`: `auto` | `CjkLineBreak` (`none|basic|gb|strict|ja-very-strict|ja-strict|ja-loose`; CN `gb`, TW/HK `basic`, JP `ja-very-strict`; `ja-strict` allows small kana/`ー`/`々` at start; `ja-loose` news; `——`/`……` never split).
- `punctuationWidth`: `auto` | `CjkPunctuationWidth` (`fullwidth|kaiming|lineEndHalf|halfwidth`; CN `kaiming`, TW/HK/JP `fullwidth`; JP JLReq pairs, `・：；` ¼em sides, `。` never shrinks); `compressAdjacent` (`auto|bool`: CN/HK/JP true, TW false; `。」`/`》（`→1.5em); `trimLineStart` (`auto|bool`: CN/HK/JP true, TW false; outer ½em edge brackets).
- `hangingPunctuation`: `auto` | `CjkHangingPunctuation` (`none|allow|force`; CN/TW/HK `none`, JP `allow`; `、，。．` + CN `；：？！`; `allow` never hangs horiz TW/HK); `spaceAfterQuestion` (`auto|bool`: JP true, zh false, 1em after mid-para `？！`); `paragraphStartBracket`: `auto` | `CjkParagraphStartBracket` (`indent|half|flush`; JP `half` JLReq ③, zh follows `trimLineStart`).
- `wordBreak`: `auto` | `CjkWordBreak` (`normal|keep-all`; `ko` `keep-all` 어절/JP 分かち書き); `titleMinChars` (2, min chars/side in `《》/〈〉/:book`, 1=any); `circledNumbers` (`cjk|western`, def `cjk`: ①–⑳ 1-cell, no gap, never line-end); `composeDesignText` (true, CJK composer on openers/heads).
- `latinSpacing` (`Dimension`, `0.25em`, 0 off; ¼–½–⅛em); `latinSpacingEdge`: `auto` | `CjkLatinSpacingEdge` (`letters|western`; JP `western` beside `()%`, zh `letters`); `uprightDigits` (`0|2|3|4`, def 2; vert TCY max ASCII digits, skipped in Latin; manual `:tcy/:upright/:sideways`).
- `emphasis`: `auto` | `CjkEmphasis` (`italic|dots`; zh/ja `dots`); `emphasisMark` (`CjkEmphasisMarkConfig`: `{style:auto|dot|circle|sesame, fill:auto|filled|open, position:auto|over|under}`; CN/TW/HK filled `dot` under/right, JP filled `sesame` `﹅` over/right).
- `bookTitleMark`: `auto` | `CjkBookTitleMark` (`brackets|wavy|none`; CN/JP `brackets`, TW/HK `wavy`); `bookTitleBrackets`: `auto` | `CjkBracketPair[]` (`{open,close}`; `《》〈〉` zh / `『』「」` ja); `annotationColor` (`ColorValue`: dots, `:name/:book/:sideline`, ruby, warichu, kunten).
- `grid` (`CjkGridConfig`): `{enabled:false, charsPerLine, linesPerPage, show:false (稿纸), fullLines:false (原稿用紙)}` (centres in `page.margins`, `cjkGridClamped`; disables balance+`avoidWidows`[+`avoidOrphans` JP]; `fullLines` fills ragged under `avoidRunts`).
- `ruby` (`CjkRubyConfig`): `{fontFamily, fontSize:0.5em (zhuyin 0.3em), color, position:auto|over|under|right, overhang:auto|none|kana|any, align:auto|center|jis|start, smallKana:keep|full (keep)}` (zhuyin `right`, else `over`/right-vert; JP `kana`+`jis` 1:2:1, else ¼em+`center`).
- `warichu` (`CjkWarichuConfig`): `{fontSize:0.5em, color, open, close, minChars:2}` (JP `（）`, zh none; `''` off). `kunten` (`CjkKuntenConfig`): `{fontSize:0.5em, color, placement:inline|interlinear (inline)}`.
- Warnings: `cjkLooseLine, cjkMarksExceedLeading, rubyExceedsLeading` (≥½em gap 1 side, ⅝em both), `kuntenExceedsLeading, cjkGridClamped, indexReadingMissing, fullwidthMarkup, rotateIgnoredVertical`.

## 4. Chinese Books (Simplified & Traditional, Horizontal & Vertical)

- Setup: `locale` `zh-Hans-CN|zh-Hant-TW|zh-Hant-HK`, `firstLineIndent:2em`, `indentAfterHeading:true`, justified, no para gap; ASCII markup (`:::`, `#`) + fullwidth marks/`《》`.
- Sizes (号→pt) & TW Q (1 Q=0.25 mm, 13 Q≈9.2 pt): 一号 27.5–28pt, 二号 22pt, 小二 18pt, 三号 16pt, 四号 14pt, 小四 12pt, **五号 10.5pt** (body), 小五 9pt (notes/mags), 六号 7.5–8pt.
- Trims & grids (五号, 6pt gap): 大32开 140×203 (28×28), 32开 130×184 (26–27×26–27), 16开 184×260 (39×37 or 2×23 小五), TW 25開 148×210, 18開 170×230 mm.
- Vertical (`writingMode:vertical-rl`): `page.binding:auto` (right-bound, p.1=LEFT); `charsPerLine` down; 2 tiers=`layoutType:double` (unbalanced); upright figs w/ horiz captions; horiz appendix via heading `writingMode:horizontal-tb`. Fore-edge heads: two `vertical-rl` elements `{to:'outer',edge:'top'}` (`y:4em`, `{chapterTitle}`) & `{to:'outer',edge:'bottom'}` (`y:-5em`, `{pageNumber}`), 80% body.
- Numbering, notes & fonts: `第{1:一}章/回` + `numberSeparator:'　'`; captions `labelNumberGap:''`, `labelSeparator:'　'`; per-page `footnotes:{numberFormat:'circled-decimal', numbering:'page'}`; polyphone index Han `sort` (`sort="崇阳"` for 重阳). TrueType only (`NotoSerifSC/TC/HK[wght].ttf`, `LXGW WenKai`), **never** CFF `.otf` (`cffEmbeddedWhole`); subset before instancing; no italic; graft rare Han.

## 5. Japanese Books (JLReq / JIS X 4051, Bunko, Tankōbon & Aozora)

- Locale: `ja` (`ja-JP`), **never** `jp`/`zh-*`. Sets `japan` defaults (`ja-very-strict`, JLReq pairs, hanging `、，。．`, 1em after `？！`, bracket ③, `latinSpacingEdge:western`, sesame `﹅`, `『』`/`「」`, `（）` warichu, `kana/jis` ruby, `図/表`, JAN `locl`).
- Grids: `firstLineIndent:1em`, `indentAfterHeading:true`. Bunko (A6 105×148 mm): `vertical-rl`, 8.5–9.25/15pt, `cjk.grid:{enabled:true, charsPerLine:38, linesPerPage:16}` (~14–16/11–12/9–10 mm). Tankōbon (四六判 127×188 mm): 9–9.5/16.5pt, `42–43×17–18` (~22/18/14/14 mm). Horiz tech: 9–10pt, 1.7–1.8em, `hangingPunctuation:none` w/ heavy Latin, `citations.style:sist02`.
- Furigana/heads/notes/index: `{漢字|かんじ}` group vs `{東京|とう|きょう}` jukugo; heads `lineSpan` (行取り), `indent` (字下げ), `jidori`, `keepWithNextSpread:true`; `:::pagebreak{center}` (扉); `:::paragraphs{align=end endIndent=1}` (地付き/地上げ); vert notes def chapter-end `（1）` (`placement:spread` 傍注, `markerPosition:side`); horiz def col foot/page; kanji `:index` needs `yomi="…"` (`groupBy:gojuon`, else `indexReadingMissing`).
- Aozora: `scripts/aozora.py --styles styles.json` → merge `paragraphStyles`; keep credits; strip `《…》/｜/［＃…］`.
- Fonts: TrueType `NotoSerifJP[wght].ttf` (JIS X 0213+IVS+`vert/vrt2`) + `Noto Sans JP`; **never** SC/TC builds (wrong kanji) or CFF `.otf` (`cffEmbeddedWhole`). `Shippori Mincho B1` lacks `ō ū Ō Ū`; use fixed-pitch `BIZ UDMincho` (not proportional `BIZ UDPMincho`) on strict grids.

## 6. Arabic & Right-to-Left Books

- Locale: `ar`/`ar-EG`/`ar-MA`. Auto: `direction:rtl`, right binding (p.1=left, col 1=right), digits (`٠–٩`, Maghreb `0–9`), hyphenation off, kashida `auto` (`naskh`), bold emphasis, `شكل/جدول`, `index.ignoreArticle:true`. Omit manual `direction` unless LTR quoting Arabic.
- Sides: `textAlign`, caption/cell `align`, `placement.align`, callout `stripe.side/icon.cornerSide/labelTab.position` are **flow-relative** (`left`=start=right; `start/end` follow `{dir}`). Header/footer slots, sheet anchors, `placement.rotate` stay **physical**. With `mirror:true`, `margins.left` is inner (right side of odd/left recto).
- Traps: **no `letterSpacing`** (`joiningScriptLetterSpacing` breaks joins); `bodyText.kashida:auto`, `kashidaPatterns:naskh|simple|nastaliq` (Ruqʿa excluded); harakat 13–15pt @ 1.55–1.7em unvocalised, 1.7–1.85em light, 1.9–2.1em vocalised verse (`arabicMarksExceedLeading`; strip `bodyText.tashkil:strip|strip-vowels`); bayt `:::verse` (`ṣadr || ʿajuz`); LTR `:::paragraphs{dir=ltr}` / `:ltr[…]{lang=en}`; tables `resource.table.direction`; `captionStyle.labelSeparator:': '` (avoids `.` decimal after `١-٢`); `footnotes:{markerTemplate:'({n})', numbering:'page', noteNumberPosition:'inline'}`; chapters `'الفصل {1:ordinal}'`/`'الليلة {1:ordinal-feminine}'`; front `:::numbering{format="abjad" startAt=1}`; watch `unbreakableWordOverflow/numberOverflow`; fonts `Amiri, Noto Naskh Arabic` (cut static), `Scheherazade New, Noto Kufi Arabic` (keep `GSUB/GPOS` + `U+0640` tatweel).

## 7. Cyrillic, Latin-Script, Indic & Southeast Asian Scripts

- Cyrillic (`ru/uk/be/bg/sr/mk/kk/ky/tt/ba/tg/mn`): Auto `bodyText.wordTies:avoid` (`wordTiePenalty:50000`), `footnotes.numbering:page` + `firstLineIndent:1.5em` (not `bg/sr/mk`), 2-line table captions (`labelLine:own, labelAlign:right, align:center`, not `sr/mk`), GOST 5773 `page.sizePreset`, `citations.style:gost-r-7-0-5-2008`, cover `spineText.direction:bottomToTop`, Cyrillic math (`\tg`…`\cth`), `3{,}14`, stepped verse (`+ `). Keep `locl` (`bg/sr`); tag `{lang=…}`; check `sr-Latn/kk-Latn/mn-Mong` & OCR homoglyphs.
- Latin: 22 patterns (`en-gb`, `sr-latn`…). `cs, hu, lv, ro` lack bundled patterns → `hyphenationFallback` (`bodyText.hyphenation.enabled:false` unless EN breaks ok). `typography.quotes:auto` on request only. `bodyText.wordTies:avoid` auto in `pl/cs/sk/sl/hr/hu` (no NBSPs).
- Indic (`hi/mr/bn/as/pa/gu/or/ta/te/kn/ml`): HarfBuzz + `/ActualText`/word (`complexShapingUnavailable`); MIT patterns match native script only (`cutsBetweenGraphemes`); set `locale` + `Noto Serif/Sans` script face.
- Thai/Lao/Khmer/Myanmar (`th/lo/km/my`): lazy ICU word lists (JS: `await loadContentWordLists({markdown})`). No hyphenation/no `hyphenationFallback`; `textAlign:left` (`raggedLine`). HarfBuzz + `/ActualText`; `Noto Serif/Sans` script face.

## 8. Font Subsetting — `fonts.py subset` (`--ranges`)

`fonts.py subset FONT… --out fonts/ --text-from . --ranges <list> [--woff2]` keeps `GSUB, GPOS, vert, vrt2, locl, fwid, vhea, vmtx`. Subset variable CJK **before** `fonts.py instance`.

| Range | Code points | Purpose |
|---|---|---|
| `latin` | `0020–007E, 00A0–00FF` | Basic Latin + Latin-1 |
| `latin-ext` | `0100–024F, 1E00–1EFF` | EU Latin, macrons (`ō ū`) |
| `greek` | `0370–03FF` | Greek & math |
| `cyrillic` | `0400–052F, 0301, 2116` | Cyrillic + acute + `№` |
| `punct` | `2000–206F, 20A0–20CF, 2100–214F` | Punctuation, dashes, currency |
| `supsub`/`arrows` | `2070–209F` / `2190–21FF` | Super/subscripts / arrows |
| `math`/`shapes` | `2200–22FF, ±×÷` / `25A0–27BF` | Math ops / shapes & dingbats |
| `ligatures` | `FB00–FB06` | Latin ligatures (`fi, fl`) |
| `cjk-punct` | `3000–303F, FF00–FFEF, FE10–FE1F, FE30–FE4F, 2010–2027, ·, ⸺/⸻` | Fullwidth/vertical CJK punct |
| `bopomofo` | `3100–312F, 31A0–31BF`, tones | Zhuyin (Taiwan) |
| `kana` | `3040–30FF, 31F0–31FF, FF66–FF9F, 1B130–1B16F, 〱–〵, 〝–〟, ―, ‥, …` | Kana + vert JP marks |
| `arabic` | `0600–06FF, 0750–077F, 0870–08FF, FB50–FDFF, FE70–FEFF, 200C–200F, 2066–2069, «»` | Arabic + tatweel `0640` + bidi |

Recipes: Chinese `latin,punct,cjk-punct` (+`bopomofo`); Japanese `latin,latin-ext,punct,cjk-punct,kana`; Arabic `latin,punct,arabic`; Cyrillic `latin,punct,cyrillic`.
