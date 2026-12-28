// Writes the braille of small books with chips, notes in verse and notes of
// figures and tables, as 1.x gives it, for
// rust/crates/engine/tests/braille_words.rs (#2801):
//   bun rust/migration/braille-words.ts rust/migration/braille-words.json
import { writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const { setCitationEngineLoader } = await import(require.resolve('postext'));
const { brailleAscii, renderToBrf } = await import(require.resolve('postext/braille'));
setCitationEngineLoader(() => import(require.resolve('postext-citeproc/register')));

const raw = String.raw;
const works = `:::references
- id: ann
  type: book
  title: Salt
  author: [{family: Ann, given: Mary}]
  issued: {year: 2020}
:::
`;
const made = { createdAt: 0, updatedAt: 0 };
const resources = [
  { id: 'map', typeId: 'figure', kind: 'bitmap', ...made, altText: 'Roads',
    caption: 'A map of *old* :chip[Key **bold**]{style="key"} roads',
    note: 'Source: **INE**, :chip[2020]{style="key"}, [@ann] and $x^2$.' },
  { id: 'plan', typeId: 'figure', kind: 'bitmap', ...made, note: 'Only a note.' },
  { id: 'plain', typeId: 'figure', kind: 'bitmap', ...made, caption: 'No note', altText: 'Trees' },
  { id: 'tab', typeId: 'table', kind: 'table', ...made, caption: 'Values', note: 'A :ref{id="map"} and *more*.',
    table: { model: { headerRowCount: 1, rows: [
      [{ content: 'Name' }, { content: 'The **big** :chip[Head]{style="key"} one' }],
      [{ content: 'A :chip[cell]{style="key"}' }, { content: ':chip[B *it*]' }]] } } },
];
const placed = 'One.\n\n::resource{id="map"}\n\n::resource{id="plan"}\n\n::resource{id="tab"}\n\n::resource{id="plain"}\n\nTwo.';
const chips = { chipStyles: [{ id: 'key', bold: true }] };
const callouts = (own: object) => ({ codeStyle: { callouts: { enabled: true, ...own } } });
const code = '```js {#lst}\nconst a = 1; // <1>\nb(); // <2>\nc(); // <2>\n```\n\n';
const notes = `One[^n].

:::verse
A line[^v] here
with :chip[a **b**] and[^n]
x[^w] *it*
:::

End[^z] :chip[k][^n].

[^n]: A :chip[note].

[^v]: Verse.

[^w]: W.

[^z]: Z.
`;
const fields = 'A :chip[ ]{field="pos.qty"} b :chip[ ]{field="q" tooltip="Quantity here"} c '
  + ':chip[1200.5]{field="p" format="currency" tooltip="Price"} d :chip[**w** x]{field="t"} *:chip[-3]{field="r" format="integer"}* '
  + ':chip[0,5]{field="s" format="percent"} :chip[ ]{field="u" tooltip=" "}.';
const cases: [string, string, object, string[]][] = [
  ['the words of a chip', 'en', chips, ['The :chip[first word]{style="key"} of the list. A:chip[b]c, :chip[A] :chip[12].']],
  ['emphasis', 'en', chips, ['*An italic :chip[chip **both**] here* and **bold :chip[x y]** :chip[plain *it* `co*de` ~~old~~ x^2^ H~2~O].']],
  ['written text', 'en', {}, [raw`:chip[$x^2$] :chip[a \] b] :chip[:ref{id="map"}] :chip[@ann] :chip[a -- b "q" \*n\*] :chip[\$5 $6$] :chip[ü字].`]],
  ['chips without words', 'en', {}, ['A :chip[ ]{style="key"} b :chip[]{style="key"} c :chip[  a   b  ] d.']],
  ['fields', 'en', {}, [fields]],
  ['fields in Spanish', 'es', { pdfGeneration: { forms: { currency: 'EUR', currencyBefore: false } } }, [fields]],
  ['headings', 'en', chips, ['# One :chip[Key]{style="key"}\n\n## :chip[Two] *more*\n\nText.\n\n### :chip[Three]\n\nEnd.']],
  ['lists, quotations and boxes', 'en', {}, ['- An :chip[item] here\n  1. :chip[Sub]\n- [x] :chip[Done]\n\n> A :chip[quote]\n\n:::callout{title="Box :chip[t *i*]"}\nIn :chip[box].\n:::\n']],
  ['cells', 'en', {}, ['| A :chip[h] | **B** |\n|---|---|\n| :chip[1] | 2 |\n\nThen\n\n| A | B :chip[h *i*] |\n|---|---|\n| :chip[1] | 2 |\n']],
  ['cells of a list', 'en', { braille: { cellsPerLine: 16 } }, ['| Name :chip[h] | **Bold** one |\n|---|---|\n| :chip[first] thing | A long cell |\n| Second | :chip[*it*] |\n']],
  ['captions and their notes', 'en', chips, [works + placed]],
  ['captions and their notes in grade 2', 'en', { ...chips, braille: { grade: 2 } }, [works + placed]],
  ['captions and their notes with notes of works', 'en', { ...chips, citations: { style: 'chicago-notes-bibliography' } }, [works + placed]],
  ['notes in order', 'en', {}, [notes, 'Next[^n].\n\n:::verse\nLine[^m]\n:::\n\n[^n]: N.\n\n[^m]: M.\n']],
  ['notes and works in verse', 'en', { citations: { style: 'chicago-notes-bibliography' } }, [`${works}One[^n].\n\n:::verse\nTwo[@ann]\nThree[^v]\n:::\n\n[^n]: N.\n\n[^v]: See [@ann].\n`]],
  ['notes in half lines', 'en', {}, [':::verse\nOne[^a] || two :chip[b]\nThree || four[^b]\n:::\n\n[^a]: A.\n\n[^b]: B.\n']],
  ['right to left', 'ar', chips, ['هذا :chip[مفتاح **غامق** 12]{style="key"} في النص :chip[Enter] ثم 5.\n\n:::verse\nقفا[^n] نبك || من ذكرى :chip[حبيب]\n:::\n\n[^n]: حاشية :chip[Key].\n']],
  ['both directions', 'en', {}, ['He said :rtl[שלום :chip[עולם *x*] y] and :ltr[ab :chip[cd]] :mark[m :chip[n] *o*] [li :chip[nk] z](http://a.b).']],
  ['numbers of the code', 'en', {}, [`${code}1. First\n2. Second :conum[1]\n\nSee :conum[2] and :conum[1]{of="lst"}.`]],
  ['lines of the code', 'es', callouts({ show: 'lines' }), [`${code}1. First\n2. Second\n\nSee :conum[2] and :conum[1]{of="lst"}.`]],
  ['numbers in parentheses', 'en', callouts({ glyph: 'circled', list: { glyph: 'parenthesised' } }), [`${code}See :conum[2].`]],
  ['numbers of the code everywhere', 'de', callouts({ show: 'lines' }), [`${code}# H :conum[1]\n\nSee[^a] :conum[1].\n\n[^a]: At :conum[2].\n\n:::verse\nv :conum[2]\n:::\n`]],
  ['grade 2', 'en', { braille: { grade: 2 } }, ['The :chip[the] and :chip[a **the** b] :chip[you]s.']],
  ['underline and quotation marks', 'en', { bodyText: { plusUnderline: true }, typography: { quotes: true } }, ['A ++u++ :chip[++v++ w] "x :chip["b"] y".']],
  ['none of them', 'en', chips, ['# Title\n\nText *with* a note[^n].\n\n:::verse\nA *line*\n:::\n\n::resource{id="plain"}\n\n[^n]: N.\n']],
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
