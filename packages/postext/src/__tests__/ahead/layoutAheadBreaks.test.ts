import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import type { VDTDocument } from '../../vdt.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, SETTINGS, VERTICAL, build } from '../editing/kit.js';

// #1843: Enter, and the key that joins two paragraphs, laid out ahead of
// the build where only their column changes. Whatever it gives is what the
// build gives.

installSizedStub();

/** Where `a` and `b` first differ (numbers within a millionth), or nothing. */
function difference(a: unknown, b: unknown, at = ''): string | undefined {
  if (a === b) return undefined;
  if (typeof a === 'number' && typeof b === 'number') return Math.abs(a - b) <= 1e-6 ? undefined : `${at}: ${a} / ${b}`;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return `${at}: ${JSON.stringify(a)?.slice(0, 80)} / ${JSON.stringify(b)?.slice(0, 80)}`;
  if (Array.isArray(a) && Array.isArray(b) && a.length !== b.length) return `${at}.length: ${a.length} / ${b.length}`;
  for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
    const d = difference((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key], `${at}.${key}`);
    if (d) return d;
  }
  return undefined;
}

function expectBuilt(doc: VDTDocument, built: VDTDocument): void {
  expect(difference(doc.pages, built.pages, 'pages') ?? difference(doc.blocks, built.blocks, 'blocks')).toBeUndefined();
}

describe('Enter in the middle of a paragraph', () => {
  for (const setting of SETTINGS) {
    for (const editing of [false, true]) {
      it(`gives the document the build gives (${setting.name}${editing ? ', editing layout' : ''})`, () => {
        const markdown = `${setting.a}\n\n${setting.long}\n\n${setting.long}\n\n${setting.b}`;
        const doc = build(markdown, setting.config, editing);
        const ahead = createLayoutAhead({ content: editing ? { editing: true } : {}, config: setting.config });
        const at = markdown.indexOf(setting.long) + (setting === VERTICAL ? 12 : 40);
        const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
        const result = ahead.edit(doc, markdown, { start: at, end: at, text: '\n\n' });
        expect(result.refused).toBeUndefined();
        expectBuilt(result.document!, build(after, setting.config, editing));
        expect(result.markdown).toBe(after);
        // And the join that undoes it, from the forecast.
        const joined = ahead.edit(result.document!, after, { start: at, end: at + 2, text: '' });
        expect(joined.refused).toBeUndefined();
        expectBuilt(joined.document!, doc);
      });
    }
  }
});

describe('a join of two paragraphs', () => {
  it('gives the document the build gives', () => {
    const { a, long, b, config } = JUSTIFIED;
    const markdown = `${a}\n\n${long}\n\n${long}\n\n${b}`;
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config });
    const at = markdown.indexOf(long) + long.length;
    const after = markdown.slice(0, at) + markdown.slice(at + 2);
    const result = ahead.edit(doc, markdown, { start: at, end: at + 2, text: '' });
    expect(result.refused).toBeUndefined();
    expectBuilt(result.document!, build(after, config, true));
  });
});

describe('Enter where the lines after it cross into the next page', () => {
  const { a, long, b, config } = JUSTIFIED;
  // Enough paragraphs to fill the first page and run onto the next.
  const markdown = [a, ...Array.from({ length: 30 }, () => long), b].join('\n\n');
  const at = markdown.indexOf(long) + 40;
  const edit = { start: at, end: at, text: '\n\n' };
  const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;

  it('is refused in its column, and waits for the worker when no whole build is allowed', () => {
    const doc = build(markdown, config, true);
    expect(doc.pages.length).toBeGreaterThan(1);
    const result = createLayoutAhead({ content: { editing: true }, config, wholePages: 0 }).edit(doc, markdown, edit);
    expect(result.refused).toBe('pages');
  });

  it('is laid out by a build of the whole chapter when it is short, as the build gives it', () => {
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config });
    // Where the caret was put: the chapter is built once, nothing changes.
    expect(ahead.edit(doc, markdown, { start: at, end: at, text: '' }).document).toBe(doc);
    const result = ahead.edit(doc, markdown, edit);
    expect(result.whole).toBe(true);
    expectBuilt(result.document!, build(after, config, true));
    // The pages from the edit's on are painted again.
    expect(result.paint!.map((p) => p.pageIndex)).toEqual(result.document!.pages.map((_, i) => i));
    // The join that undoes it.
    const joined = ahead.edit(result.document!, after, { start: at, end: at + 2, text: '' });
    expectBuilt(joined.document!, doc);
  });

  it('waits for the worker past the pages it lays out whole', () => {
    const doc = build(markdown, config, true);
    const result = createLayoutAhead({ content: { editing: true }, config, wholePages: 1 }).edit(doc, markdown, edit);
    expect(result.refused).toBe('pages');
  });
});

describe('a key that cannot be laid out ahead', () => {
  it('is refused in the front matter and with a carriage return', () => {
    const { long, config } = JUSTIFIED;
    const markdown = `---\ntitle: T\n---\n\n${long}`;
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config });
    expect(ahead.edit(doc, markdown, { start: 4, end: 4, text: '\n' }).refused).toBe('edit');
    const at = markdown.indexOf(long) + 10;
    expect(ahead.edit(doc, markdown, { start: at, end: at, text: '\r\n' }).refused).toBe('edit');
  });
});

describe('Enter in a numbered list', () => {
  it('waits for a build: every item after it takes another number', () => {
    const { config } = JUSTIFIED;
    const items = Array.from({ length: 9 }, (_, i) => `${i + 1}. The keeper walked the hives at dawn, item ${i + 1}.`).join('\n');
    const markdown = `One\n\n${items}\n\nTwo`;
    const doc = build(markdown, config, true);
    const at = markdown.indexOf('item 3') - 6;
    const edit = { start: at, end: at, text: '\n10. ' };
    expect(createLayoutAhead({ content: { editing: true }, config, wholePages: 0 }).edit(doc, markdown, edit).document).toBeNull();
    const result = createLayoutAhead({ content: { editing: true }, config }).edit(doc, markdown, edit);
    expect(result.whole).toBe(true);
    expectBuilt(result.document!, build(markdown.slice(0, at) + edit.text + markdown.slice(at), config, true));
  });
});

describe('a line break in a paragraph (Shift+Enter)', () => {
  it('gives the document the build gives', () => {
    const { a, long, b, config } = JUSTIFIED;
    const markdown = `${a}\n\n${long}\n\n${long}\n\n${b}`;
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, wholePages: 0 });
    const at = markdown.indexOf(long) + 40;
    const edit = { start: at, end: at, text: '\\\n' };
    const result = ahead.edit(doc, markdown, edit);
    expect(result.refused).toBeUndefined();
    expectBuilt(result.document!, build(markdown.slice(0, at) + edit.text + markdown.slice(at), config, true));
  });
});
