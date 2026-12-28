// The words of the chips, the notes of the verse and the notes of the
// figures and tables of a braille edition (#2801).
import { describe, expect, it } from 'vitest';
import { BRAILLE_TABLES, brailleAscii, renderToBrf, translateText } from '../../braille/index.js';
import type { PostextConfig, Resource } from '../../types.js';

const cells = (text: string): string => brailleAscii(translateText(text, { table: BRAILLE_TABLES.ueb, grade: 1 })).replace(/\s+/g, ' ').trim();
const made = { createdAt: 0, updatedAt: 0 };
const map: Resource = {
  id: 'map', typeId: 'figure', kind: 'bitmap', caption: 'A map of :chip[old] roads', note: 'Source: :chip[INE], $x$.', altText: 'Roads', ...made,
};

async function book(markdown: string, config: PostextConfig = {}, resources: Resource[] = []) {
  const r = await renderToBrf({ chapters: [{ id: 'a', markdown }], config: { locale: 'en', ...config }, resources, lang: 'en' });
  // The last line of a page has its number.
  const text = r.pages.flatMap((p) => p.slice(0, -1)).map(brailleAscii).join(' ').replace(/\s+/g, ' ').trim();
  return { ...r, text };
}

describe('chips in braille', () => {
  it('writes the words in their place, without a warning', async () => {
    const r = await book('The :chip[first word] of the list, :chip[12]b.');
    expect(r.text).toBe(cells('The first word of the list, 12b.'));
    expect(r.warnings).toEqual([]);
  });

  it('keeps the emphasis of the words and that around them, and not the form of the chip', async () => {
    const plain = await book('A :chip[key **bold**]{style="key"} one.', { chipStyles: [{ id: 'key', name: 'Key', italic: true }] });
    expect(plain.text).toBe((await book('A key **bold** one.')).text);
    const around = await book('*A :chip[key **bold**] one.*');
    expect(around.text).toBe('.7,A KEY ^1BOLD ONE.\'4');
  });

  it.each([
    ['a heading', '# One :chip[Key]', '# One Key'],
    ['a list', '- An :chip[item]\n  - :chip[Sub]', '- An item\n  - Sub'],
    ['a quotation', '> A :chip[quote]', '> A quote'],
    ['a box', ':::callout{title="Box :chip[b]"}\nIn :chip[it].\n:::', ':::callout{title="Box b"}\nIn it.\n:::'],
    ['a table', '| A :chip[h] | **B** |\n|---|---|\n| :chip[1] | 2 |', '| A h | **B** |\n|---|---|\n| 1 | 2 |'],
    ['a note', 'One[^n].\n\n[^n]: A :chip[note].', 'One[^n].\n\n[^n]: A note.'],
    ['a verse', ':::verse\nOne :chip[line]\n:::', ':::verse\nOne line\n:::'],
    ['right-to-left text', 'A :rtl[b :chip[c] d].', 'A :rtl[b c d].'],
  ])('writes them in %s', async (_, chip, words) => {
    expect((await book(chip)).pages).toEqual((await book(words)).pages);
  });

  it('writes what a field shows, its description, or its name', async () => {
    const r = await book('A :chip[7]{field="a"}, :chip[ ]{field="b" tooltip="Your name"}, :chip[ ]{field="c"}, :chip[ ]{style="x"}.');
    expect(r.text).toBe(cells('A 7, Your name, c, .'));
    const price = await book(':chip[1200.5]{field="p" format="currency"}');
    expect(price.text).toContain(cells('1,200.50'));
    // A field with a value and a description is read with both.
    const paid = await book('A :chip[**Check** x]{field="d" tooltip="How you pay"}, :chip[3]{field="e" kind="number" tooltip="Copies"}.');
    expect(paid.text).toBe((await book('A How you pay: **Check** x, Copies: 3.')).text);
  });

  it('writes the numbers of a listing', async () => {
    const code = '```js {#x}\na(); // <1>\nb(); // <2>\n```\n\nSee :conum[2].';
    expect((await book(code)).text).toContain(cells('See 2.'));
    const lines = await book(code, { codeStyle: { callouts: { enabled: true, show: 'lines' } } } as PostextConfig);
    expect(lines.text).toContain(cells('See line 2.'));
  });

  it('does not give away the answer of a gap', async () => {
    const r = await book(':::exercise{type="gaps"}\nWater is [[wet]] and :chip[cold].\n:::');
    expect(r.text).not.toContain(cells('wet'));
    expect(r.text).toContain(cells('and cold.'));
  });
});

describe('notes in braille', () => {
  it('writes the call of a note in verse, and the notes in their order', async () => {
    const r = await book('One[^c].\n\n:::verse\nTwo[^a]\nThree[^c]\n:::\n\nFour[^b].\n\n[^a]: Aa.\n\n[^b]: Bb.\n\n[^c]: Cc.');
    expect(r.text).toContain(`${cells('One(1).')} ${cells('Two(2)')} ${cells('Three(1)')} ${cells('Four(3).')}`);
    expect(r.text).toContain(`${cells('(1) Cc.')} ${cells('(2) Aa.')} ${cells('(3) Bb.')}`);
  });

  it('writes the note of a figure after its caption', async () => {
    const r = await book('One.\n\n::resource{id="map"}\n\nTwo.', {}, [map]);
    const at = ['A map of old roads', 'Roads', 'Source: INE', 'Two.'].map((t) => r.text.indexOf(cells(t), r.text.indexOf(cells('map')) - 20));
    expect(at.every((n) => n >= 0)).toBe(true);
    expect(at[2]).toBeGreaterThan(at[0]!);
    expect(at[3]).toBeGreaterThan(at[2]!);
  });

  it('writes the note of a table before its rows', async () => {
    const table: Resource = {
      id: 't', typeId: 'table', kind: 'table', caption: 'Values', note: 'In *metres*.', ...made,
      table: { model: { headerRowCount: 1, rows: [[{ content: 'Name' }], [{ content: 'Height' }]] } },
    } as Resource;
    const r = await book('::resource{id="t"}', {}, [table]);
    expect(r.text.indexOf(cells('Values'))).toBeLessThan(r.text.indexOf(cells('In')));
    expect(r.text.indexOf(cells('In'))).toBeLessThan(r.text.indexOf(cells('Height')));
  });

  it('leaves out the note of a figure that no chapter places', async () => {
    expect((await book('One.', {}, [map])).text).toBe(cells('One.'));
  });
});
