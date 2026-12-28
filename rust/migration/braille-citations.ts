// Writes the braille of small books that cite, as 1.x gives it, for
// rust/crates/engine/tests/braille_citations.rs (#2797):
//   bun rust/migration/braille-citations.ts rust/migration/braille-citations.json
import { writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const { setCitationEngineLoader } = await import(require.resolve('postext'));
const { brailleAscii, renderToBrf } = await import(require.resolve('postext/braille'));
setCitationEngineLoader(() => import(require.resolve('postext-citeproc/register')));

const works = `:::references
- id: ann2020
  type: article-journal
  title: The first study
  author: [{family: Ann, given: Mary}]
  container-title: Journal of Things
  volume: 3
  page: 1-9
  issued: {year: 2020}
- id: bob2019
  type: book
  title: A book of salt
  author: [{family: Bob, given: Paul}, {family: Dee, given: Rosa}]
  publisher: Salt Press
  issued: {year: 2019}
- id: cat2018
  type: chapter
  title: On water
  author: [{family: Cat, given: Zoë}, {family: Eel, given: Ian}, {family: Fox, given: Una}]
  container-title: Elements
  DOI: 10.1000/xyz
  issued: {year: 2018}
:::
`;
const text = `# Salt

One [@ann2020]. In 2020 [@bob2019; @cat2018], three [see @ann2020, p. 33, *emphasis added*; @bob2019].

As @bob2019 says, and @cat2018 [chap. 2], the year [-@ann2020] holds. A *long italic with [@bob2019] in it* and **bold [@cat2018]**.

- An item [@cat2018, pp. 2--4]
- Three [@ann2020; @bob2019; @cat2018].

> A quotation [@ann2020].

A note[^n], unknown [@nobody], half [@ann2020; @nobody], and me@home.org.

[^n]: See [@bob2019] again.

`;
const second = '# Water\n\nAgain [@cat2018] and [@ann2020, 12].\n';
const cells = `One [@ann2020].

:::callout{title="Box [@ann2020]"}
Inside [@bob2019].
:::

| Name [@ann2020] | B |
|---|---|
| [@bob2019] | 7 |

::resource{id="map"}

`;
const written = `One [@ann2020], two [@nobody, *own* words].

:::callout{title="Box *b* [@ann2020, *own* words]"}
Inside.
:::

| A | B |
|---|---|
| [@ann2020, *own* words] | [see *this* @bob2019] |

::resource{id="plan"}

`;
const verse = `:::verse
A line [@ann2020]
and 7 [@cat2018, p. 3]
:::

`;
const heads = `# Salt [@ann2020]

Text [@bob2019].

## As @bob2019 *says*

More [@ann2020].

### See [see *this* @cat2018, p. 3]

> # Quoted [@ann2020]

End.
`;
const beside = `One [@ann2020][@bob2019]. Two [@ann2020] [@bob2019]. Three [@ann2020][@bob2019][@cat2018]. Four @ann2020[@bob2019].
Five [@ann2020, p. 2][see @bob2019]. Six [@ann2020](page) and [@ann2020][mark].
`;
const map = [{ id: 'map', typeId: 'figure', kind: 'bitmap', caption: 'A map after [@cat2018], *with @bob2019*', altText: 'Roads', createdAt: 0, updatedAt: 0 },
  { id: 'plan', typeId: 'figure', kind: 'bitmap', caption: 'A plan of @nobody [p. *3*] and [@nobody, *own* words]', altText: 'By [@ann2020, *Mary*]', createdAt: 0, updatedAt: 0 }];
const cited = (style: string, more = {}) => ({ citations: { style, ...more } });
const cases: [string, string, object, string[]][] = [
  ['author and date', 'en', cited('apa'), [works + text, second]],
  ['author and date in Spanish', 'es', cited('apa'), [works + text, second]],
  ['author and date in French', 'fr', cited('chicago-author-date'), [works + text, second]],
  ['author and page', 'en', cited('modern-language-association'), [works + 'One [@ann2020, p. 3] and @bob2019 [p. 4].']],
  ['numbers in brackets', 'en', cited('ieee'), [works + text, second]],
  ['raised numbers', 'en', cited('ieee', { marker: 'superscript' }), [works + text, second]],
  ['raised numbers in grade 2', 'en', { ...cited('american-medical-association', { marker: 'superscript' }), braille: { grade: 2 } }, [works + text, second]],
  ['numbers and lists by chapter', 'en', cited('ieee', { numbering: 'chapter', bibliography: { scope: 'chapter' } }), [works + text, second]],
  ['a title and every work', 'en', cited('ieee', { bibliography: { title: 'Works *cited*', includeUncited: true } }), [works + 'One [@bob2019].']],
  ['a list in its place', 'en', cited('apa'), [`${works + text}:::bibliography{title="Sources"}\n\nAfter the list.\n`, second]],
  ['lists of new works', 'en', cited('apa'), [`${works}One [@ann2020].\n\n:::bibliography{scope=new}\n\nTwo [@ann2020; @bob2019].\n\n:::bibliography{scope=new}\n`]],
  ['no list', 'en', cited('apa', { bibliography: { auto: false } }), [works + text]],
  ['no title nor DOI', 'en', cited('apa', { bibliography: { title: ' ', doi: 'hide' } }), [works + text]],
  ['notes', 'en', cited('chicago-notes-bibliography'), [`${works}One [@ann2020, p. 3].[^n] Two [@bob2019]. Three [@ann2020, p. 4].\n\n[^n]: See [@cat2018].\n`]],
  ['notes in verse', 'en', cited('chicago-notes-bibliography'), [works + verse]],
  ['verse', 'en', cited('ieee', { marker: 'superscript' }), [works + verse]],
  ['captions, cells and titles of boxes', 'en', cited('apa'), [works + cells]],
  ['emphasis in what stays as written', 'en', cited('apa'), [works + written]],
  ['captions with numbers', 'en', cited('ieee'), [works + cells]],
  ['works nobody defines', 'en', cited('apa'), ['One [@nobody] and @other [p. 3].\n\n:::bibliography\n']],
  ['narrow pages', 'en', { ...cited('ieee'), braille: { cellsPerLine: 14, linesPerPage: 7 } }, [works + text]],
  ['headings', 'en', cited('apa'), [works + heads]],
  ['headings with numbers', 'en', cited('ieee'), [works + heads]],
  ['brackets side by side', 'en', cited('apa'), [works + beside]],
  ['numbers side by side', 'en', cited('ieee', { marker: 'superscript' }), [works + beside]],
  ['a last chapter with nothing', 'en', cited('apa'), [`${works}# Salt\n\nOne [@ann2020].\n`, '']],
  ['a last chapter with data only', 'en', cited('ieee'), [`${works}# Salt\n\nOne [@ann2020].\n`, '---\ntitle: End\n---\n']],
];
const out = [];
for (const [name, lang, own, markdown] of cases) {
  const config = { locale: lang, ...own };
  const chapters = markdown.map((source, i) => ({ id: `${i}.md`, markdown: source }));
  const book = await renderToBrf({ chapters, config, resources: map, lang, title: 'Book' });
  const pages = book.pages.map((page: string[]) => page.map((line) => brailleAscii(line).trimEnd()));
  const warnings = book.warnings.map((w: { code: string; message: string }) => `braille.${w.code}: ${w.message}`);
  out.push({ name, lang, config, chapters: markdown, pages, warnings });
}
writeFileSync(process.argv[2]!, `${JSON.stringify({ resources: map, cases: out }, null, 1)}\n`);
