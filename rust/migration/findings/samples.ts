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
  // Kinds that no published book has.
  'codeCallout', 'unknownResourceId', 'condition', 'articleMetadata', 'invalidFrontmatter', 'unknownDirective',
  'malformedEmbed', 'unknownParagraphStyle', 'unknownCalloutType', 'columnsFlowUnknown', 'templateUnknown', 'slotUnknown',
  'lookUnknown', 'moduleUnknown', 'moduleAsPage', 'moduleNested', 'moduleNameRejected', 'rotateIgnoredVertical',
  'tabInVerticalText', 'comicUnknownSpeaker', 'comicAnchorOutsideSafeArea', 'paperAttributeInvalid', 'dieCutUnknown',
  'unknownChipStyle', 'unknownCharacterStyle', 'unknownMarkStyle', 'unknownHeadingStyle', 'figureWordsShared',
  'undefinedFootnote', 'unusedFootnote', 'videoWithoutPoster', 'videoWithoutUrl', 'videoUrlInvalid', 'math',
];
const ex = (attrs: string, body: string) => `:::exercise{${attrs}}\nQ\n\n${body}\n:::\n`;
const terms = '\n\n:::terms\nkern:\n  term: kerning\npdf:\n  short: PDF/UA\nno:\n  term: text\n  check: no\nx: words\ntwo:\n  term: page  layout\n  plural: $x$\nhan:\n  term: 漢字\nsym:\n  symbol: q\n:::\n';
const checks = { glossary: { checks: { unmarkedUse: true } } };
const listing = '```js {#c callouts}\nx; // (1)\ny; // (2)\n```\n\n1. One\n2. Two\n';
const known = '\n\n:::references\n- id: known\n  title: T\n:::\n';
const figure = (id: string, more = {}) => ({ id, typeId: 'figure', kind: 'svg', caption: '', svg: { fileId: `${id}.svg`, width: 40, height: 20 }, ...more });
const video = (id: string, video: object) => ({ id, typeId: 'figure', kind: 'video', caption: '', video });
const ragged = (id: string, rows: object[][], more = {}) => ({ id, typeId: 'table', kind: 'table', caption: '', table: { model: { rows }, ...more } });
const table = (id: string, rows: string[][]) => ragged(id, rows.map((r) => r.map((content) => ({ content }))));
const article = (lines: string) => `---\ntitle: T\narticle:\n${lines}\n---\n\nText.\n`;
const mm = (value: number) => ({ value, unit: 'mm' });
const frame = (name: string, y: number, more = {}) => ({ name, width: mm(100), height: mm(30), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: mm(0), y: mm(y) } }, optional: true, ...more });
const templates = { pageTemplates: [
  { id: 'poster', frames: [frame('title', 0), frame('text', 40)] },
  { id: 'blocks', frames: [frame('top', 0, { takes: 'h1' })], groups: [{ name: 'body', modules: true, placement: { anchor: { to: '#top', edge: 'below' }, size: { width: 'fill', height: 'fill' } } }] },
  { id: 'box', role: 'module', frames: [frame('text', 0)] },
], frameLooks: [{ id: 'pill' }] };
const samples: (string | [string, object] | [string, object, object[]])[] = [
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
  // Marks of a listing
  '```js {callouts}\nx; // (1)\ny; // (3)\n```\n\n1. One\n2. Two\n', '```js {callouts="1,9"}\nx;\ny;\n```\n\n1. One\n', '```js {callouts}\nx; // (2)\ny; // (1)\n```\n\n1. One\n2. Two\n',
  // Figures and references to nothing
  'See :ref{#none} and :ref{#gone}.\n\n![Alt]{#x}\n\n::resource{id="lost"}\n', ['See :ref{#f}.\n', {}, [figure('f', { caption: 'As in :ref{#lost}, :chip[a]{style=zz} and :span[b]{style=yy} :mark[c]{style=xx}.', note: ':ref{#lost} :ref{#gone}' })]],
  ['See :ref{#t}.\n', {}, [table('t', [['a :ref{#lost}', ':chip[a]{style=zz}'], ['b', 'c']])]],
  ['See :ref{#t} and :ref{#u}.\n', {}, [ragged('t', [[{ content: 'a' }, { content: 'b' }], [{ content: 'c' }]], { styleId: 'none' }), ragged('u', [[{ content: 'a', colSpan: 2 }, { content: 'b' }], [{ content: 'c' }, { content: 'd' }]])]],
  '::resource{#a\n\nText.\n', '::resource{id=}\n\n::resource\n\nText.\n', '::video{id="v"}\n\n:::nothing\nWords.\n:::\n\n::none{a=1}\n\nText.\n',
  // Conditions
  ...['Text :var{product} and :var{missing}.\n\n:::when{teacher}\nOne.\n:::\n\n:::when{nobody}\nTwo.\n:::\n', ':::when{audience=student}\nOne.\n\n:::when\nTwo.\n:::\n\nCall :var{phone}.\n'].map((s): [string, object] => [s, {
    conditions: { axes: { audience: { values: ['student', 'teacher'] }, region: { values: ['eu', 'us'] } }, variants: { teacher: { audience: 'teacher' } }, active: 'teacher' },
    variables: { product: 'Lantern', phone: { $by: 'region', eu: '900', us: '800' } } }]),
  // The front matter
  '---\ntitle: [a\n---\n\nText.\n', '---\ntitle: a\n  bad: b: c\n---\n\nText.\n', '---\n- a\n- b\n---\n\nText.\n',
  article('  doi: nope\n  authors:\n    - name: A B\n      orcid: 0000-0002-1825-0098\n      affiliations: [x]\n      roles: [Cook]'), article('  received: May 3\n  journal:\n    issn: 1234-5678'), article('  authors: 3'), article('  doi: 10.1000/x\n  received: 2020-02-31\n  accepted: 2020-13'),
  // Values that YAML reads as numbers, and a key written twice
  article('  doi: 10\n  authors:\n    - collab: 5\n    - name: {given: 1, family: 2}\n      orcid: 0000\n      email: 7'), article('  doi: ""'), '---\ntitle: a\ntitle: b\n---\n\nText.\n',
  // Styles
  '# A {style=nope}\n\nWords.\n', '## A *b* {style=\'nope\' x=1}\n\nWords.\n',
  ['# A {style="nope"}\n\n:::paragraphs{style="gone"}\nWords.\n:::\n\n:::callout{type="lost"}\nBox.\n:::\n\n:::callout{style="other"}\nBox.\n:::\n\nA :chip[a]{style="zz"} :span[b]{style="yy"} :mark[c]{style="xx"} :chip[d].\n', { calloutStyles: [{ id: 'main' }, { id: 'other' }], headingStyles: [{ id: 'h' }], paragraphStyles: [{ id: 'p' }], chipStyles: [{ id: 'c' }] }],
  [':::callout{type=""}\nBox.\n:::\n\n:::callout{type="" style="x"}\nBox.\n:::\n', { calloutStyles: [{ id: 'main' }] }],
  ':::verse{style="nope"}\nOne line\nand two\n\nAnd three\n:::\n\n## B {#b style="nope"}\n',
  ':::columns{count=2 flow="snail"}\nWords.\n:::\n\nText.\n',
  // Paper and dies
  [':::paper{color="nope" weight=x}\nWords.\n:::\n\n:::diecut{die="gone"}\nMore.\n:::\n', { dieCuts: { shapes: [{ id: 'arch', shape: 'arch' }] } }], ':::diecut\nMore.\n:::\n',
  // Notes
  'Text[^a] and[^b].\n\n[^b]: Note.\n\n[^c]: Nobody.\n', '[^a]: Nobody.\n',
  // Two figures that share an entry
  [':::figure{resource="f"}\n::caption[One]\n:::\n\nText.\n\n:::figure{resource="f"}\n::caption[Two]\n::note[N]\n:::\n', {}, [figure('f')]],
  // Videos
  ['::resource{id="a"}\n\nSee :ref{#b}, :ref{#c} and :ref{#d}.\n', {}, [video('a', { source: 'file' }), video('b', { source: 'youtube', url: 'https://example.test/x' }), video('c', { source: 'vimeo', url: '' }), video('d', { source: 'file', url: 'https://example.test/x.mp4', poster: { fileId: 'p.png' } })]],
  // Vertical text
  ['甲 :tab 乙。\n\n見:ref{#f}與:ref{#g}。\n', { locale: 'ja', layout: { writingMode: 'vertical-rl' } }, [figure('f', { placement: { position: 'top', rotate: 'cw' } }), figure('g', { placement: { position: 'here', rotate: 'cw' } })]],
  // Composed pages
  ...['template="none"}\nWords.', 'template="poster"}\n:::frame{slot="titel"}\nMore.\n:::\n\n:::frame{slot="text" look="pil"}\nMore.\n:::', 'template="box"}\nA.',
    'template="blocks"}\n# T\n\n:::module{template="box" name="one"}\n:::module{template="box"}\nB.\n:::\n:::\n\n:::module{template="box" name="one"}\nC.\n:::\n\n:::module{template="bax" name="a.b"}\nD.\n:::',
  ].map((s): [string, object] => [`::::page{${s}\n::::\n`, templates]),
  // Comics
  [':::page\n::panel{art=f}\nana{at="#x"}: Hi\nleo: Ho\n:::\n', {}, [figure('f', { safeArea: { x: 0.3, y: 0.3, width: 0.2, height: 0.2 }, anchors: [{ id: 'x', x: 0.9, y: 0.9 }, { id: 'ana', x: 0.4, y: 0.4 }] })]],
  // Formulas in MathML
  'A <math><mi>x</mrow></math> and <math><apply><ci>y</ci></apply></math>.\n', '😀 `<math><mi>x</mrow></math>` <mml:math><mi>y</mi>\n\n<math display="block" id="q">\n<mstack><mfoo><mi>a</mi></mfoo><ci>b</ci></mstack>\n</math>\n',
  ['<math><mi>x</mrow></math>\n', { markdown: { mathml: false } }], '# T\n\n<math display="block" id="t"><mi>x</mi></math>\n\n<math display="block" id="t"><mi>y</mi></math>\n\n<math><mi>z</mi></math> \\eqref{t} and \\eqref{u}.\n',
  '| a | b |\n|---|---|\n| <math><mi>x</math> | <math><mfoo/><mfoo/></math> |\n\n:::callout\n- <math><cn>1</cn></math>\n:::\n', '---\ntitle: <math>\n---\n\n:::when{output=html}\n<math><mi>x</math>\n:::\n\n<math><mrow a="1></mrow></math> <math>\n',
];
const rows = samples.map((s) => {
  const [text, config, resources = []] = typeof s === 'string' ? [s, {}] : s;
  const findings = collectContentWarnings(text, config as any, resources as any)
    // The tables of the text are made of resources that are not there yet.
    .filter((w) => KINDS.includes(w.kind) && !(w.kind === 'unknownResourceId' && w.resourceId.startsWith('gfm-')));
  return { text, config, ...(resources.length > 0 ? { resources } : {}), findings };
});
writeFileSync(new URL('samples.json', import.meta.url), `${JSON.stringify({ kinds: KINDS, samples: rows }, null, 1)}\n`);
console.log(rows.length, 'samples,', rows.reduce((n, r) => n + r.findings.length, 0), 'findings');
