// Writes `samples.json`: what 1.x reports from the text of some short
// chapters, before any page is made. `tests/samples_of_findings.rs` compares
// the kinds listed here. `bun migration/findings/samples.ts`.
import { writeFileSync } from 'node:fs';
import { collectContentWarnings } from '../../../packages/postext/src/pipeline/contentWarnings.ts';
import { registerCitationEngine } from '../../../packages/postext/src/citations/registry.ts';

registerCitationEngine({} as any);
const KINDS = [
  'attributeKeyInvalid', 'duplicateAnchor', 'exerciseNested', 'exerciseNoAnswer', 'exerciseUnknownStyle',
  'exerciseUnknownType', 'exerciseUnreadItem', 'exerciseWordUnplaced', 'gfmImageUnresolved', 'gfmInlineImage',
  'glossary', 'glossaryUnmarkedUse', 'indexMarkInvalid', 'referencesUnreadable', 'solutionOutside',
  'unknownCitationKey', 'comicSplitSyntax', 'comicSplitOverflow', 'comicPanelCount', 'comicStrayText',
  'comicUnknownBalloonStyle', 'comicUnknownArt', 'gfmConverted', 'fullwidthMarkup', 'raggedTableGrid',
  'unknownTableStyle', 'pageFenceLength', 'chapterStyleUnknown',
  'partStyleMidChapter',
];
const ex = (attrs: string, body: string) => `:::exercise{${attrs}}\nQ\n\n${body}\n:::\n`;
const terms = '\n\n:::terms\nkern:\n  term: kerning\npdf:\n  short: PDF/UA\nno:\n  term: text\n  check: no\nx: words\ntwo:\n  term: page  layout\n  plural: $x$\nhan:\n  term: 漢字\nsym:\n  symbol: q\n:::\n';
const checks = { glossary: { checks: { unmarkedUse: true } } };
const listing = '```js {#c callouts}\nx; // (1)\ny; // (2)\n```\n\n1. One\n2. Two\n';
const known = '\n\n:::references\n- id: known\n  title: T\n:::\n';
const samples: (string | [string, object])[] = [
  // Names of attributes
  '# T {作者=x}\n\nText.\n', '# T {हिंदी=x}\n\nText.\n', '# T {ⓐ=x Ⅷa=x an\u0303o=x añoé=x}\n\nText.\n',
  'T\n\n:::index{作者=x}\n', '# T :ref{año=1}\n\n# U {"é=1" x="ü=2" ñ ñ =3 _é＝4}\n',
  'T :ref{año=1 id="é=1"} and `x :swatch{ß=1}` :chip[a\\]b]{ñ＝2} :chip{é=1} :mark[a]{é=1}\n',
  '$$\nx {ñ=1}\n$$\n\n```\n:ref{ñ=1}\n```\n\n😀 :index[]{“é=1” ñ=1}\n', '---\ntitle: Ñ\n---\n\n## É {é=1}   \n',
  ':::callout {tipo=é ñ=2}\nBox.\n:::\n',
  // Names of places
  '# Uno {#a}\n\nText [word]{#a} more.\n', '# U {#a}\n\n## Dos {#a}\n', '# U {#a}\n\n## Dos {sort=1 id="a" z=1}\n\n## Tres {id=a}\n',
  '$$\nx \\label{e}\n$$\n\n$$\ny \\label{e} \\label{}\n$$\n\n[x]{#e}\n', `${listing}\nText.\n\n${listing}`,
  `${listing}\nText.\n\n${listing}`.replaceAll(' callouts', ''), '```js {#c callouts}\nx\n```\n\n# T {#c}\n',
  ':::callout{#a}\n:::\n\n:::callout{#a}\n:::\n\nText.\n', ':::callout{#a}\nA :anchor{#b} and :anchor{id=b}.\n:::\n\n# T {#a}\n',
  // The index
  '# T\n\nText with :index{main=true} mark.\n', 'Text :index[]{term="!"} and :index{sub=x} and :index[a] :index.\n',
  ':index[ ]{see=x} :index{} `:index{}` \\:index{}\n\n:index{range=start}\n\nText.\n',
  // Images
  '# T\n\nText.\n\n![Alt](missing/pic.png)\n', '![Alt](missing/pic.png "Title")\n\nText.\n', 'Text.\n\n![A [b] \\] c](a\\_b.png){#one}\n\nMore.\n',
  '[![k](<f g.png>)](h)\n\n![a][b]\n\n![b][]\n\n![c][no]\n\n[b]: https://x.test/p.png "T"\n', '![x]()\n\n![x](a(1).png)\n\n![x](a.png (t))\n',
  '# T\n\nSee ![x](a.png) now.\n', '- ![x](<a.png> "T")\n- \\![x](b) `![x](c)` ![a [b]](d)\n\n> ![y](e f) ![](g)\n',
  '# T\n\n`ñ` ![x](a.png) and <https://a.test>.\n', 'a ```![x](a)`` b\n\n``![x](a)` c\n', ['See ![x](a.png) now.\n\n***\n\n<https://a.test>\n', { markdown: { compat: 'none' } }],
  // References
  `# T\n\nText [@ghost].${known}`, `Text @handle and [see @known; @doe] and @o [p. 3].${known}`, 'Text [@ghost].\n', `Text[^1].\n\n[^1]: Note [@nope].${known}`,
  'Text.\n\n:::references{format=bibtex}\n@book{, title={X}}\n:::\n', 'Text.\n\n:::references{format=BibTeX}\n@book{k, title}\n:::\n',
  'Text.\n\n:::references{format=ris}\nTY  - JOUR\n:::\n', 'Text.\n\n:::references\n:::\n', 'Text.\n\n:::references\nfoo: bar\n:::\n',
  'Text.\n\n:::references\n[{"id":"a"}]\n:::\n',
  // The glossary
  ...['# T\n\nA kerning x.', 'Kerning, KERNING, kernings and PDF/UAs in the text: words. pdf/ua PDF/UA', '# Kerning\n\nKerning\n---\n\n`kerning` [kerning](x) $kerning$ :gls{kern} kerning_x 日kerning本 <b kerning> https://a.kerning ``kerning',
    'A Page  Layout, page layout, page  layouts and 新漢字的 漢字s.', 'x <!-- kerning --> kerning <!-- kerning\nkerning\nkerning --> kerning\nkerning', '- kerning\n\n> kerning\n\n| a | kerning |\n|---|---|\n| b | c |\n\n[^1]: kerning\n\n[kerning]: x\n\n$$\nkerning\n$$\n\n~~~\nkerning\n~~~\n\n😀 kerning',
  ].map((s): [string, object] => [s + terms, checks]),
  `A kerning.${terms}`,
  'Text.\n\n:::terms\na:\n  term: A\n:::\n\n:::terms\n- id: a\n  term: B\n- term: C\n- 3\n:::\n', 'Text.\n\n:::terms\nonly words\n:::\n', 'Text.\n\n:::terms\n:::\n',
  // Exercises
  [ex('type="quizz" style="nope"', '- [ ] a\n- [ ] b'), { exerciseStyles: [{ id: 'main' }] }], ex('type="" style="nope"', '- [x] a'),
  ex('type="choice"', ''), ex('type="order"', '1. one'), ex('type="order"', '1. one\n2. two'), ex('type="Gaps "', 'A [[b]]'), ex('type="mark"', 'A b'),
  ex('', '- [ ] a\n- [x] b\n\nMore.\n\n- [ ] c'), ex('', '- [ ] a\n\n:::callout\nB\n:::\n\n- [x] b'), ex('', '- [ ] a\n\n:::exercise\n:::\n\n- [x] b'),
  ex('', '- [ ] a\n\n:::hint\nB\n:::\n\n- [x] b'), ex('', '- [x] a\n  - [ ] b\n- [x] c'), ex('', '- [ ] a\n- plain\n- [x] c'),
  ex('type="match"', '- → x -> y'), ex('type="match"', '- [[a -> b]]\n- one -> uno\n- two dos'), ex('type="match"', '- a -> b\n\n:::exercise\n:::hint\n- unread one\n:::\n:::'),
  ex('type="arithmetic"', '- 2 + 3 =\n- 2 + foo\n- 4 : 0\n- 4 : 1,5\n- 1.000.000 + 1\n- 2 + 3 ==\n- [[5]] + 3\n- ٣ + ٤'), ex('type="arithmetic"', '- [[5]] + 3'),
  ex('type="sort"', '- a: b\n- no colon here\n- [[a: b]]'), ex('type="crossword"', '- : clue\n- word: clue\n- a-b c: x'), ex('type="wordsearch"', '- : clue'),
  ex('type="scramble"', 'No list'), ex('type="truefalse"', '- a'), ex('type="open"', ''),
  ':::exercise{type="crossword"}\n- ab\n- cd\n- efg\n- hijk\n:::\n', ex('type="crossword"', '- cat: pet\n- xyz: none\n- dog: other\n- cow: moo'),
  'a\n\n:::hint\nx\n:::\n\n:::solution\n\n:::hint\ny\n:::\n:::\n', 'Start.\n\n:::callout\nBox.\n\n:::hint\nlast\n:::\n:::\n', ':::exercise\n- [x] a\n:::\n\n:::hint\nlast\n:::\n',
  // Comics
  ':::page{split="30 / x | *"}\n::panel\n::panel\n::panel\n:::\n', ':::page{split="30 [10 / 20 / 90] / 80~x ] foo /5~99"}\n::panel\n:::\n', 'Text.\n\n:::page{split="70 / 50.04"}\n::panel\n::panel\n:::\n',
  '😀 a\n\n:::strip{split="*"}\n::panel\n::panel\n:::\n', ':::page{split}\n::panel\n::panel\n:::\n', '  :::page{split="*"}\n::panel\n::panel{inset=}\n::panel{inset="10 10 10 10"}\n:::\n',
  ':::page\nStray *one*\n  more\n::panel\nNo key\n:::\n', ':::page\n漢字\n  仮名\nmore\\\n  next\n:::\n', ':::page\nana{zz}: hi\n::panel{text}\nHello\n:::\n',
  ':::page\n::panel\nana{wisper loud style=loud}: Hi\nana{style=zz wisper}: Hi\nana{a b b a .cls x=}: Hi\n:::\n', ':::page\n::panel{art=nope pop=" nope2 "}\n::panel{art=nope}\n:::\n',
  ':::page{template="t"}\nWords.\n:::\n', 'Text first.\n\n  :::page{template="" x=1}\n::panel\n  :::\n', ':::strip{template="t"}\n::panel\n:::\n',
  // Markup typed in fullwidth characters
  '---\ntitle: x\n---\n\n😀＃ 甲\n\n＃ 第一回\n\n见[^1]与［＾2］。\n\n```\n＃ 甲\n```\n\n[^1]: 注。\n', '见[^a，b]甲\n\n见[^a，b]甲：乙\n',
  '$$\n＃ x\n$$\n＃ 甲\n', '：：：callout｛type="note"｝\n甲\n：：：\n', ':::callout｛type="note"｝\n甲\n:::\n', '::: callout ｛x｝ y\n甲\n:::\n', '# a [^1] ｛x｝ \n\n[^1]: n\n',
  '# ｛a｝ b\n', '甲\n\n  ＃＃　回目\n', '#＃ a\n\n＃a\n\n：：：：\n\n::：\n\n：：：Foo\n\n：：： foo\n\n：：：  \n', '＊＊a＊＊［＾1］\n\n`＊＊a＊＊` ＊＊＊ ＊＊ a＊＊\n',
  '甲\r\n\r\n＃ 乙\r\n\r\n［^］[＾a b]［＾a］\r\n', ':::callout\n＃ 内\n:::\n', '＃＃＃＃＃＃＃ a\n\n#＃ ＊＊b＊＊ ｛c｝\n\n# ｛a｝｛b｝\n\n甲：｛a｝\n',
  // Styles of chapters
  ['---\nchapterStyle: nope\n---\n:::part{style="gone"}\nTitle\n:::\n\nText.\n\n:::part{style="gone"}\nU\n:::\n\nMore.\n', { chapterStyles: [{ id: 'known', config: {} }] }],
  ['---\nchapterStyle: "known"\n---\n\nText.\n\n:::part{style=known}\nU\n:::\n\n  ::section{style="a b"} \n\nMore.\n\n::section\n\nEnd. ::section{style=x}\n', { chapterStyles: [{ id: 'known', config: {} }] }],
  '---\nchapterStyle: \' x \'\n---\n\nText.\n\n:::part{style=" "}\nU\n:::\n', '```\n::section{style=x}\n```\n\n:::part\nU\n:::\n\nT\n',
];
const rows = samples.map((s) => {
  const [text, config] = typeof s === 'string' ? [s, {}] : s;
  return { text, config, findings: collectContentWarnings(text, config as any).filter((w) => KINDS.includes(w.kind)) };
});
writeFileSync(new URL('samples.json', import.meta.url), `${JSON.stringify({ kinds: KINDS, samples: rows }, null, 1)}\n`);
console.log(rows.length, 'samples,', rows.reduce((n, r) => n + r.findings.length, 0), 'findings');
