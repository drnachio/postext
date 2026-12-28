// Writes the braille of small books with parts, figures of notes, own words
// of figures and readings, as 1.x gives it, for
// rust/crates/engine/tests/braille_parts.rs (#2803):
//   bun rust/migration/braille-parts.ts rust/migration/braille-parts.json
import { writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const { setCitationEngineLoader } = await import(require.resolve('postext'));
const { brailleAscii, renderToBrf } = await import(require.resolve('postext/braille'));
setCitationEngineLoader(() => import(require.resolve('postext-citeproc/register')));

const made = { createdAt: 0, updatedAt: 0 };
const figure = { typeId: 'figure', kind: 'bitmap', bitmap: { fileId: 'p.png', format: 'png', width: 40, height: 20 }, ...made };
const resources = [
  { id: 'map', caption: 'A map of [@ann]', altText: 'Roads', note: 'Source: [@ann].', ...figure },
  { id: 'plan', caption: 'A plan', ...figure },
  { id: 'tree', caption: 'A tree', ...figure },
  { id: 'near', caption: 'Near', ...figure, placement: { position: 'paragraph' } },
  { id: 'tab', typeId: 'table', kind: 'table', caption: 'Values of [@ann]', note: 'In grams.', ...made,
    table: { model: { headerRowCount: 1, rows: [[{ content: 'Name' }, { content: 'Mass' }], [{ content: 'Salt' }, { content: '3' }]] } } },
];
const works = `:::references
- id: ann
  type: book
  title: Salt
  author: [{family: Ann, given: Mary}]
  issued: {year: 2020}
- id: bob
  type: book
  title: Iron
  author: [{family: Bob, given: Tom}]
  issued: {year: 2021}
:::

`;
const text = (id: string, content: string, more: object = {}) => ({ id, kind: 'text', content, placement: { anchor: { to: 'page', edge: 'top-left' } }, ...more });
const design = (...elements: object[]) => ({ parts: { design: { elements } } });
const end = { footnotes: { placement: 'chapterEnd' } };
const cited = (style: string) => ({ citations: { style } });
const part = ':::part{number="II" title="The river \\\\ and the sea"}\n1. One\n2. Two\n:::\n\n# One\n\nText.';
const own = `${works}One [@bob] :ref{id="map"} :ref{id="tab"}.

:::figure{resource="map" caption="Mine of [@bob]" note="After [@bob, p. 3]" alt="Hills"}
:::

:::figure{resource="tab" caption="Mine" note="Of [@ann]"}
:::
`;
const cases: [string, string, object, string[]][] = [
  ['part', 'en', {}, [part]],
  ['part without a number', 'en', {}, [':::part{title="Afterword"}\n:::\n\n# One\n\nText.']],
  ['part without a title', 'es', {}, [':::part{number="3"}\nTexto.\n:::\n\nMore.']],
  ['part without words', 'en', {}, [':::part\nText.\n:::']],
  ['separator of the first level', 'en', { headings: { levels: [{ level: 1, numberSeparator: '. ' }] } }, [part]],
  ['parts without a page', 'en', { parts: { page: false } }, [part]],
  ['a part without a page', 'en', {}, [':::part{number="1" title="One" page=no}\n:::\n\nText.\n\n:::part{number="2" title="Two" page=yes}\n:::']],
  ['design of a part', 'en', design(text('a', 'Part'), text('b', '{number}'), text('c', '{titleText}'), text('d', 'The guide')), [part]],
  ['number in another form', 'es', design(text('b', 'Parte {numberDecimal} de {{todas}}'), text('c', '{partTitle}, {numberWords}')), [part]],
  ['title alone', 'en', design(text('c', '{titleText}')), [part]],
  ['number that is not printed', 'en', design(text('b', 'Book {numberRoman}'), text('c', '{titleText}')), [':::part{number="Alpha" title="One"}\n:::\n\nText.']],
  ['marks in a title', 'en', design(text('b', '*{number}*', { inlineMarks: true }), text('c', '{titleText}', { inlineMarks: true })), [':::part{number="I" title="The **old** river"}\n:::']],
  ['sides and attributes', 'en', design(text('a', '{number} even', { parity: 'even' }), text('b', '{number} odd\\nby {attr.by}', { parity: 'odd' }), text('c', '{title}')), ['---\ntitle: Book\n---\n\n:::part{number="I" title="One" by="Ann"}\n:::']],
  ['a design without words', 'en', design({ id: 'r', kind: 'rule', placement: { anchor: { to: 'page' } } }), [part]],
  ['a part inside a part', 'en', {}, [':::part{number="1" title="Outer"}\n:::part{number="2" title="Inner"}\nText.\n:::\n:::\n\n:::part{title="Next"}\n:::']],
  ['parts of a book', 'en', {}, [':::part{number="1" title="First"}\n:::\n\n# One\n\nText.', '# Two\n\nText.\n\n:::part{number="2" title="Second"}\n:::', '# Three\n\n- A\n- B']],
  ['figures of the last notes', 'en', end, ['# One\n\nText[^b] and[^a] :ref{id="tree"}.\n\n[^a]: A :ref{id="map"}.\n\n[^b]: B :ref{id="tab"} :ref{id="plan"} :ref{id="near"}.', '# Two\n\nText :ref{id="map"} :ref{id="plan"}.']],
  ['a note of a note', 'en', end, ['Text[^a].\n\n[^b]: B :ref{id="plan"}.\n\n[^a]: A[^b] :ref{id="tree"}.']],
  ['figures of the notes at the foot', 'en', {}, ['Text[^a] :ref{id="tree"}.\n\n[^a]: A :ref{id="plan"} and :ref{id="tree"}.']],
  ['figure with its own words', 'en', cited('apa'), [own]],
  ['the same with numbers', 'en', cited('ieee'), [own]],
  ['the same with notes', 'en', cited('chicago-notes-bibliography'), [own]],
  ['own words of each chapter', 'en', cited('apa'), [own, 'Two :ref{id="map"} [@ann].', ':::figure{resource="map" caption="Last of [@ann]"}\n:::']],
  ['the words of the resource', 'en', cited('apa'), [`${works}One :ref{id="map"}.\n\n:::figure{resource="tab"}\n:::`]],
  ['marks in a base', 'en', {}, ['A {*漢* 字|x} b {漢 **字 b**|x y} c.\n\nA :ruby[* 漢*]{rt="x"} b *c* d.\n\nA *b {漢* 字|x} c* d {漢\\|字|x} {漢\\|字}.']],
  ['references in a base', 'en', {}, ['A {漢 :ref{id="tree"}|x} b {[漢](https://a.b) 字|x} {漢[@fig:plan]|x}.']],
  ['readings of their own', 'en', {}, ['A {漢~~字~~|x|y} b :ruby[{漢|x}字]{rt="z"} c {漢字|x\\|y|z}.']],
];
const out = [];
for (const [name, lang, settings, markdown] of cases) {
  const config = { locale: lang, ...settings };
  const chapters = markdown.map((source, i) => ({ id: `${i}.md`, markdown: source }));
  const book = await renderToBrf({ chapters, config, resources, lang, title: 'Book' });
  const pages = book.pages.map((page: string[]) => page.map((line) => brailleAscii(line).trimEnd()));
  const warnings = book.warnings.map((w: { code: string; message: string }) => `braille.${w.code}: ${w.message}`);
  out.push({ name, lang, config, chapters: markdown, pages, warnings });
}
writeFileSync(process.argv[2]!, `${JSON.stringify({ resources, cases: out }, null, 1)}\n`);
