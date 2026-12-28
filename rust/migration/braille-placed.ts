// Writes the braille of small books whose figures and tables are placed from
// a `:ref`, as 1.x gives it, for
// rust/crates/engine/tests/braille_placed.rs (#2802):
//   bun rust/migration/braille-placed.ts rust/migration/braille-placed.json
import { writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const { setCitationEngineLoader } = await import(require.resolve('postext'));
const { brailleAscii, renderToBrf } = await import(require.resolve('postext/braille'));
setCitationEngineLoader(() => import(require.resolve('postext-citeproc/register')));

const made = { createdAt: 0, updatedAt: 0 };
const figure = { typeId: 'figure', kind: 'bitmap', bitmap: { fileId: 'p.png', format: 'png', width: 40, height: 20 }, ...made };
const resources = [
  { id: 'map', caption: 'A map of [@ann]', altText: 'Roads', note: 'Source: *INE* and $x$.', ...figure },
  { id: 'plan', caption: 'A plan', note: 'See :ref{id="map"}.', ...figure },
  { id: 'tree', caption: 'A tree', ...figure },
  { id: 'near', caption: 'Near', ...figure, placement: { position: 'paragraph' } },
  { id: 'here', caption: 'Here', ...figure, placement: { position: 'here' } },
  { id: 'bare', ...figure, typeId: 'plain' },
  { id: 'film', typeId: 'figure', kind: 'video', caption: 'A film', altText: 'Waves', video: { provider: 'youtube', src: 'abc' }, ...made },
  { id: 'song', typeId: 'figure', kind: 'score', caption: 'A song', score: { format: 'abc', source: 'X:1\nK:C\nCDEF|' }, ...made },
  { id: 'tab', typeId: 'table', kind: 'table', caption: 'Values', note: 'In grams.', ...made,
    table: { model: { headerRowCount: 1, rows: [[{ content: 'Name' }, { content: 'Mass' }], [{ content: 'Salt' }, { content: 'As in :ref{id="map"}' }]] } } },
  { id: 'signs', typeId: 'table', kind: 'table', caption: 'Signs', ...made,
    table: { model: { rows: [[{ content: 'Stop', image: { resourceId: 'map' } }]] } } },
];
const raw = String.raw;
const works = `:::references
- id: ann
  type: book
  title: Salt
  author: [{family: Ann, given: Mary}]
  issued: {year: 2020}
:::

`;
const f3 = '`'.repeat(3);
const exercise = (more = '') => raw`:::exercise{type="choice"}
Which :ref{id="map"}?

- [x] This :ref{id="plan"}
- [ ] That

:::hint
Look at :ref{id="tree"}.
:::

:::solution
See :ref{id="tab"}.
:::
:::

Next.${more}`;
const solutions = (placement: string) => ({ exercises: { solutions: { placement } } });
const end = { footnotes: { placement: 'chapterEnd' } };
const template = { pageTemplates: [{ id: 't', decoration: { elements: [{ id: 'art', kind: 'image', resourceId: '{attr.art}', placement: { anchor: { to: 'page' } } }] },
  frames: [{ name: 'main', flow: true, rect: { x: 0, y: 0, width: 100, height: 120 } }, { name: 'foto', rect: { x: 0, y: 125, width: 60, height: 60 } }] }] };
const drawn = (resourceId: string) => ({ enabled: true, slot: { elements: [{ id: 'art', kind: 'image', resourceId, placement: { anchor: { to: 'page' } } }] } });
const openers = { headingStyles: [{ id: 'opener', advancedDesign: drawn('{attr.art}') }], parts: { design: drawn('map').slot } };
const kicker = { pageTemplates: [{ id: 't', decoration: { elements: [{ id: 'k', kind: 'text', content: '{attr.kicker}', placement: { anchor: { to: 'page' } } }] }, frames: template.pageTemplates[0]!.frames }] };
const cases: [string, string, object, string[]][] = [
  ['text', 'en', {}, ['One :ref{id="map"}, two :ref{id="tab"} and :ref{id="map"}.\n\nNext :ref{id="map"}.']],
  ['works in a caption', 'es', { citations: { style: 'apa' } }, [`${works}Uno :ref{id="map"} [@ann].\n\nDos.`]],
  ['a place of its own', 'en', {}, ['One :ref{id="map"} :ref{id="near"}.\n\nTwo.\n\n::resource{id="map"}\n\n::resource{id="near"}\n\nLast :ref{id="map"}.']],
  ['a place in a later chapter', 'en', {}, ['One :ref{id="map"} :ref{id="plan"}.', 'Two :ref{id="plan"} :ref{id="tree"}.\n\n::resource{id="map"}', 'Three :ref{id="tree"}.']],
  ['heading', 'en', {}, ['# One :ref{id="map"}\n\n:::space{lines=1}\n:::\n\n## Two\n\n- First\n- Second\n\nNext.\n\n### Last :ref{id="tree"}']],
  ['list and quotation', 'en', {}, ['1. One :ref{id="map"}\n2. Two :ref{id="tab"}\n   - Sub\n3. Three\n\n> Quoted :ref{id="tree"}\n\nNext.']],
  ['boxes and groups', 'en', {}, [':::callout\nIn :ref{id="map"}.\n\nMore.\n:::\n\n:::columns\nA :ref{id="tree"}.\n\nB.\n:::\n\nNext.']],
  ['verse', 'en', {}, [':::verse\nA line :ref{id="map"}\nand more\n:::\n\nNext.']],
  ['a formula inside a paragraph', 'en', {}, ['One :ref{id="map"}\n$$\nx\n$$\ngoes on.\n\nNext.']],
  ['notes at the foot', 'en', {}, ['One[^n].\n\nNext :ref{id="tree"}.\n\n[^n]: N :ref{id="map"} and :ref{id="tree"}.']],
  ['notes at the end', 'en', end, ['One[^b] and[^a].\n\n[^a]: A :ref{id="map"}.\n\n[^b]: B :ref{id="tree"}[^c].\n\n[^c]: C :ref{id="tab"}.\n\n[^d]: D :ref{id="plan"}.', 'Two :ref{id="map"}.']],
  ['captions and cells', 'en', {}, ['One :ref{id="plan"} :ref{id="tab"}.\n\nNext.']],
  ['a place that needs a block', 'en', {}, ['One :ref{id="here"} and [a link](#map).\n\nNext.']],
  ['kinds', 'en', {}, ['One :ref{id="film"} and :ref{id="song"}.\n\nNext.\n\n::resource{id="bare"}']],
  ['short references', 'en', { markdown: { compat: 'gfm' } }, ['One @fig:map and [@tbl:tab].\n\nNext.']],
  ['a chip', 'en', {}, ['One :chip[see :ref{id="map"}].\n\nNext.']],
  ['exercise', 'en', {}, [exercise()]],
  ['solution after', 'en', solutions('after'), [exercise()]],
  ['solution in a list', 'en', solutions('directive'), [exercise('\n\n:::solutions\n:::')]],
  ['solution of the book', 'en', solutions('directive'), [exercise('\n\n:::solutions{scope="book"}\n:::')]],
  ['composed page', 'en', template, ['::::page{template="t" art="map"}\nFlow :ref{id="tree"}.\n\n:::frame{slot="foto" title="A title"}\nIn :ref{id="tab"}\n:::\n::::\n\nNext.']],
  ['comic page', 'en', {}, ['One.\n\n:::page{split="* | *"}\n::panel{art=map}\nBob: Hi\n::panel{text}\nPanel :ref{id="tab"}.\n:::\n\nNext :ref{id="tree"}.']],
  ['diagrams and images', 'en', {}, [`One :ref{id="flow"}.\n\n${f3}mermaid {#flow caption="A flow" alt="From A to B"}\ngraph TD; A-->B\n${f3}\n\n![Hills](p.png "A title")\n\nNext.`]],
  ['readings and signs', 'en', {}, ['A :ruby[word[^n] :chip[key] :ref{id="map"}]{rt="yo"} b.\n\nA :icon[x :chip[key *k*] [^m]]{id="none"} b.\n\n[^n]: N.\n\n[^m]: M.']],
  ['readings of each sign', 'en', {}, ['A :ruby[漢[^n]字:chip[k]]{rt="a b c d"} {漢:conum[1]字[^m]|x} b.\n\n:::verse\nA :ruby[:chip[key]]{rt="yo"} :icon[:chip[k]]{x="1"}\n:::\n\n[^n]: N.\n\n[^m]: M.']],
  ['placed twice', 'en', {}, ['One.\n\n::resource{id="map"}\n\nTwo.\n\n:::callout\n::resource{id="map"}\n:::\n\nIn :ref{id="near"}.\n\n::resource{id="near"}\n\n::resource{id="near"}', '::resource{id="here"}\n\n::resource{id="here"}\n\n::resource{id="map"}\n\nLast.']],
  ['placed twice, not after a citation', 'en', {}, ['::resource{id="near"}\n\nIn :ref{id="near"}.\n\n::resource{id="near"}']],
  ['frames of a page', 'en', template, ['::resource{id="map"}\n\n::::page{template="t"}\nFlow.\n\n::resource{id="map"}\n\n:::frame{slot="foto"}\n::resource{id="map"}\n:::\n::::\n\n::resource{id="map"}']],
  ['words of a figure', 'en', { citations: { style: 'apa' } }, [`${works}One [@ann].\n\n:::figure{resource="map" caption="Mine of [@ann] $z$" alt="Hills"}\n:::`, '::resource{id="map"}\n\n:::figure{resource="tree"}\n::note[Drawn.]\n:::']],
  ['words in a later chapter', 'en', {}, ['One :ref{id="map"}.', ':::figure{resource="map" caption="Mine"}\n:::']],
  ['labels and pictures in cells', 'en', {}, [':::figure{resource="tree"}\n::label[Trunk]{at="10,10"}\n:::\n\nSee :ref{id="signs"}.']],
  ['design of a heading', 'en', openers, ['# One {style="opener" art="map"}\n\nText.']],
  ['design of a part', 'en', openers, [':::part{title="A"}\n:::\n\n# One {style="opener" art="tree"}\n\nText.']],
  ['words of a page', 'en', kicker, ['::::page{template="t" kicker="News"}\nFlow.\n::::']],
  ['a type that the book does not have', 'en', {}, ['One :ref{id="bare"} and :ref{id="bare" text="this"}.']],
  ['none of them', 'en', {}, ['# Title\n\nText *with* a note[^n].\n\n::resource{id="tree"}\n\nAs in :ref{id="tree"}.\n\n[^n]: N.\n']],
];
const out = [];
for (const [name, lang, own, markdown] of cases) {
  const config = { locale: lang, ...own };
  const chapters = markdown.map((source, i) => ({ id: `${i}.md`, markdown: source }));
  const book = await renderToBrf({ chapters, config, resources, lang, title: 'Book' });
  const pages = book.pages.map((page: string[]) => page.map((line) => brailleAscii(line).trimEnd()));
  const warnings = book.warnings.map((w: { code: string; message: string }) => `braille.${w.code}: ${w.message}`);
  out.push({ name, lang, config, chapters: markdown, pages, warnings });
}
writeFileSync(process.argv[2]!, `${JSON.stringify({ resources, cases: out }, null, 1)}\n`);
