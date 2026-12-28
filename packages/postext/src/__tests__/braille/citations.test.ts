// The citations and the list of works of a braille edition (#2797): the
// text that the citation processor prints, and what stays as written where
// the print resolves nothing.
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { BRAILLE_TABLES, brailleAscii, brailleToPef, renderToBrf, translateText } from '../../braille/index.js';
import { registerCitationEngine } from '../../citations/registry.js';
import type { CitationEngine, CitationItemInput, CslItem } from '../../citations/types.js';
import type { PostextConfig, Resource } from '../../types.js';

/** Author and date, numbers for `ieee`, and notes for the Chicago ones. */
const engine: CitationEngine = {
  styles: () => [],
  createProcessor: ({ style, items }) => {
    const kind = style === 'chicago-notes-bibliography' ? ('note' as const) : ('in-text' as const);
    const numeric = style === 'ieee';
    const order: string[] = [];
    const work = (id: string): CslItem | undefined => items.find((i) => i.id === id);
    const name = (id: string): string => work(id)?.author?.[0]?.family ?? '';
    const year = (id: string): string => String(work(id)?.issued?.['date-parts']?.[0]?.[0] ?? '');
    const number = (id: string): string => {
      if (!order.includes(id)) order.push(id);
      return String(order.indexOf(id) + 1);
    };
    const label = (it: CitationItemInput): string => {
      const shown = numeric ? number(it.id) : it.suppressAuthor ? year(it.id) : `${name(it.id)}, ${year(it.id)}`;
      return [it.prefix, `${shown}${it.locator ? `, p. ${it.locator}` : ''}`, it.suffix].filter(Boolean).join(' ');
    };
    return {
      kind,
      numeric,
      cite: (clusters) => clusters.map((c) => {
        if (c.mode === 'narrative') return `${name(c.items[0]!.id)} (${year(c.items[0]!.id)})`;
        const own = c.items.map(label).join('; ');
        return kind === 'note' ? `${own}.` : numeric ? `[${own}]` : `(${own})`;
      }),
      bibliography: () => ({
        entries: items.map((i) => ({ id: i.id, html: `${name(i.id)}. <i>${String(i.title)}</i>.`, ...(numeric ? { label: `[${number(i.id)}]` } : {}) })),
        hangingIndent: true,
        labelColumn: numeric,
        entrySpacing: 0,
      }),
      citationNumbers: () => new Map(order.map((id, i) => [id, i + 1])),
    };
  },
};

const works = '---\nreferences:\n  - {id: ann, type: book, title: Salt, issued: {year: 2020}, author: [{family: Ann, given: Mary}]}\n'
  + '  - {id: bob, type: book, title: Water, issued: {year: 2019}, author: [{family: Bob, given: Paul}]}\n---\n';
const cells = (text: string): string => brailleAscii(translateText(text, { table: BRAILLE_TABLES.ueb, grade: 1 }));
const oneLine = (text: string): string => text.replace(/\s+/g, ' ').trim();

async function book(markdown: string, config: PostextConfig = {}, resources: Resource[] = []) {
  const r = await renderToBrf({ chapters: [{ id: 'a', markdown: works + markdown }], config: { locale: 'en', ...config }, resources, lang: 'en' });
  // The last line of a page has its number.
  return { ...r, text: oneLine(r.pages.flatMap((p) => p.slice(0, -1)).map(brailleAscii).join(' ')) };
}

beforeAll(() => registerCitationEngine(engine));
afterAll(() => registerCitationEngine(undefined));

describe('citations in braille', () => {
  it('writes the label of the print, with locators, prefixes and several works', async () => {
    const r = await book('One [@ann]. Two [see @ann, p. 33; @bob]. As @bob says, in [-@ann].');
    expect(r.text).toContain(cells('One (Ann, 2020). Two (see Ann, 2020, p. 33; Bob, 2019). As Bob (2019) says'));
    expect(r.text).toContain(cells('in (2020).'));
    expect(r.warnings).toEqual([]);
    expect(oneLine(brailleToPef(r, { date: '2026-12-28' }))).toContain('<pef');
  });

  it('lists the works under their title, or where the book asks', async () => {
    const end = await book('One [@ann].\n\nLast.');
    expect(end.text).toContain(`${cells('Last.')} ${cells('References')} ${cells('Ann.')}`);
    const placed = await book(':::bibliography{title="Sources"}\n\nLast [@ann].');
    expect(placed.text.indexOf(cells('Sources'))).toBe(0);
    expect(placed.text.indexOf(cells('Last'))).toBeGreaterThan(placed.text.indexOf(cells('Bob.')));
    const none = await book('One [@ann].', { citations: { bibliography: { auto: false } } });
    expect(none.text).toBe(cells('One (Ann, 2020).'));
  });

  it('puts a raised number between parentheses, as the call of a note', async () => {
    const r = await book('In 2020 [@ann].', { citations: { style: 'ieee', marker: 'superscript' } });
    expect(r.text.startsWith(oneLine(cells('In 2020 (1).')))).toBe(true);
  });

  it('writes the citation of a note style as a note of the chapter, in verse too', async () => {
    const config: PostextConfig = { citations: { style: 'chicago-notes-bibliography', bibliography: { auto: false } } };
    const prose = await book('One [@ann].[^n]\n\n[^n]: Two.', config);
    expect(prose.text).toContain(cells('(1) Ann, 2020.'));
    expect(prose.text).toContain(cells('(2) Two.'));
    const verse = await book(':::verse\nA line [@ann]\nAnother\n:::', config);
    expect(verse.text).toContain(cells('(1) Ann, 2020.'));
  });

  it('writes the citations of a caption', async () => {
    const map: Resource = { id: 'map', typeId: 'figure', kind: 'bitmap', caption: 'After [@bob]', altText: 'Roads', createdAt: 0, updatedAt: 0 };
    const r = await book('::resource{id="map"}', {}, [map]);
    expect(r.text).toContain(cells('After (Bob, 2019). Roads'));
  });

  it('keeps what the print keeps: headings, titles of boxes, cells and unknown keys', async () => {
    const r = await book('# See [@ann]\n\n:::callout{title="Box [@ann]"}\nInside.\n:::\n\n| A [@ann] | B |\n|---|---|\n| [@bob] | 1 |\n\nNobody [@nobody].');
    expect(r.text).toContain(cells('See [@ann]'));
    expect(r.text).toContain(cells('Box [@ann]'));
    expect(r.text).toContain(cells('[@bob]'));
    expect(r.text).toContain(cells('Nobody [@nobody].'));
  });

  it('writes the emphasis of a cell or a title, and an unknown key of a caption as its source', async () => {
    const plan: Resource = { id: 'plan', typeId: 'figure', kind: 'bitmap', caption: 'By [@nobody, *own*]', createdAt: 0, updatedAt: 0 };
    const r = await book('One [@ann].\n\n:::callout{title="Box [@ann, *own*]"}\nInside.\n:::\n\n::resource{id="plan"}', {}, [plan]);
    expect(r.text).toContain(cells('By [@nobody, *own*]'));
    expect(r.text).not.toContain(cells('Box [@ann, *own*]'));
  });

  it('leaves a book without citations alone', async () => {
    const config: PostextConfig = { locale: 'en', citations: { style: 'ieee' } };
    const plain = 'Mail me@home.org, 2020^2^.\n\n- One';
    const own = await renderToBrf({ chapters: [{ id: 'a', markdown: plain }], config, lang: 'en' });
    const other = await renderToBrf({ chapters: [{ id: 'a', markdown: plain }], config: { locale: 'en' }, lang: 'en' });
    expect(own.brf).toBe(other.brf);
  });
});

describe('characters without a sign', () => {
  it('names by its code one that shows nothing, and passes over one that prints nothing', async () => {
    const r = await renderToBrf({ chapters: [{ id: 'a', markdown: 'A\ue1a9b\ufe0f \u200ec 字' }], lang: 'en' });
    expect(r.warnings.map((w) => w.message)).toHaveLength(1);
    expect(r.warnings[0]!.message).toMatch(/U\+E1A9 ×1, "字" ×1$/);
  });
});
