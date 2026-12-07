import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import type { LayoutAheadResult } from '../../ahead/index.js';
import type { VDTDocument } from '../../vdt.js';
import { SOURCE_KEYS } from '../../pipeline/build/passMade.js';
import { mayStayInColumn } from '../../ahead/breaks.js';
import { estimateOf } from '../../ahead/whole.js';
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

/** What no painter reads: places in the source, and the numbers and
 *  names of blocks, which Enter and a join move by one after the edit. */
const UNPAINTED = new Set([...SOURCE_KEYS, 'id', 'childIds', 'resourceId', 'containerId', 'calloutPath', 'blockId', 'contentIndex']);

/** A page with what no painter reads left out. */
function painted(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(painted);
  if (typeof value !== 'object' || value === null) return value;
  return Object.fromEntries(Object.entries(value).filter(([key]) => !UNPAINTED.has(key)).map(([key, v]) => [key, painted(v)]));
}

/** The pages a forecast does not paint are those that paint as before. */
function expectPaintedWhereChanged(before: VDTDocument, result: LayoutAheadResult): void {
  const named = new Set(result.paint!.map((p) => p.pageIndex));
  result.document!.pages.forEach((page, i) => {
    if (named.has(i)) return;
    expect(before.pages[i]).toBeDefined();
    expect(difference(painted(page), painted(before.pages[i]), `pages[${i}]`)).toBeUndefined();
  });
}

/** Room enough for any whole build of these chapters. */
const ROOMY = 1e6;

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
  const caret = { start: at, end: at, text: '' };

  it('is refused in its column, and waits for the worker when no whole build is allowed', () => {
    const doc = build(markdown, config, true);
    expect(doc.pages.length).toBeGreaterThan(1);
    const result = createLayoutAhead({ content: { editing: true }, config, budget: 0 }).edit(doc, markdown, edit);
    expect(result.refused).toBe('pages');
  });

  it('waits for the worker until a whole build has been timed', () => {
    const doc = build(markdown, config, true);
    expect(createLayoutAhead({ content: { editing: true }, config, budget: ROOMY }).edit(doc, markdown, edit).refused).toBe('budget');
  });

  it('waits for the worker when the whole build overruns the budget', () => {
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e-9 });
    ahead.edit(doc, markdown, caret);
    expect(ahead.edit(doc, markdown, edit).refused).toBe('budget');
  });

  it('is laid out by a build of the whole chapter when it fits the budget, as the build gives it', () => {
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    // Where the caret was put: a whole build is timed, nothing changes.
    expect(ahead.edit(doc, markdown, caret).document).toBe(doc);
    const result = ahead.edit(doc, markdown, edit);
    expect(result.whole).toBe(true);
    expectBuilt(result.document!, build(after, config, true));
    // The pages from the edit's on change, and are painted again; the
    // others are not.
    expect(result.paint!.length).toBeGreaterThan(0);
    expectPaintedWhereChanged(doc, result);
    // The Backspace that joins them again.
    const joined = ahead.edit(result.document!, after, { start: at, end: at + 2, text: '' });
    expect(joined.whole).toBe(true);
    expectBuilt(joined.document!, doc);
    expectPaintedWhereChanged(result.document!, joined);
  });

  it('takes a letter typed after it on the letter path, without a whole build', () => {
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    ahead.edit(doc, markdown, caret);
    const entered = ahead.edit(doc, markdown, edit);
    expect(entered.whole).toBe(true);
    // The caret after Enter, readied, then a letter at the start of the new
    // paragraph's last word.
    ahead.edit(entered.document!, after, { start: at + 2, end: at + 2, text: '' });
    const word = after.indexOf('flow.', at + 2);
    const typed = ahead.edit(entered.document!, after, { start: word, end: word, text: 'x' });
    expect(typed.refused).toBeUndefined();
    expect(typed.whole).toBeUndefined();
    expectBuilt(typed.document!, build(`${after.slice(0, word)}x${after.slice(word)}`, config, true));
  });

  it('gives what the build gives for Delete at the end of a paragraph, and Shift+Enter', () => {
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    ahead.edit(doc, markdown, caret);
    // Delete at the end of the first long paragraph takes the two line
    // feeds after it.
    const end = markdown.indexOf(long) + long.length;
    const deleted = ahead.edit(doc, markdown, { start: end, end: end + 2, text: '' });
    expect(deleted.refused).toBeUndefined();
    expectBuilt(deleted.document!, build(markdown.slice(0, end) + markdown.slice(end + 2), config, true));
    expectPaintedWhereChanged(doc, deleted);
    const broken = ahead.edit(doc, markdown, { start: at, end: at, text: '\\\n' });
    expect(broken.refused).toBeUndefined();
    expectBuilt(broken.document!, build(`${markdown.slice(0, at)}\\\n${markdown.slice(at)}`, config, true));
    expectPaintedWhereChanged(doc, broken);
  });
});

describe('Enter where a line crosses into the next column', () => {
  const { a, long, b } = JUSTIFIED;
  const config = { ...JUSTIFIED.config, layout: { columns: 2 } } as typeof JUSTIFIED.config;
  const markdown = [a, ...Array.from({ length: 6 }, () => long), b].join('\n\n');
  const at = markdown.indexOf(long) + 40;
  const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;

  it('gives what the build gives, and the joins after it too', () => {
    const doc = build(markdown, config, true);
    expect(doc.pages.length).toBe(1);
    expect(doc.pages[0]!.columns.length).toBe(2);
    expect(doc.pages[0]!.columns[1]!.blocks.length).toBeGreaterThan(0);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    ahead.edit(doc, markdown, { start: at, end: at, text: '' });
    const entered = ahead.edit(doc, markdown, { start: at, end: at, text: '\n\n' });
    expect(entered.refused).toBeUndefined();
    const built = build(after, config, true);
    expectBuilt(entered.document!, built);
    // A line moved from the first column into the second.
    expect(built.pages[0]!.columns[1]!.blocks[0]!.sourceStart).not.toBe(doc.pages[0]!.columns[1]!.blocks[0]!.sourceStart! + 2);
    const joined = ahead.edit(entered.document!, after, { start: at, end: at + 2, text: '' });
    expect(joined.refused).toBeUndefined();
    expectBuilt(joined.document!, doc);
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
    expect(createLayoutAhead({ content: { editing: true }, config, budget: 0 }).edit(doc, markdown, edit).document).toBeNull();
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    ahead.edit(doc, markdown, { start: at, end: at, text: '' });
    const result = ahead.edit(doc, markdown, edit);
    expect(result.whole).toBe(true);
    expectBuilt(result.document!, build(markdown.slice(0, at) + edit.text + markdown.slice(at), config, true));
  });
});

describe('a line break in a paragraph (Shift+Enter)', () => {
  it('gives the document the build gives', () => {
    const { a, long, b, config } = JUSTIFIED;
    const markdown = `${a}\n\n${long}\n\n${long}\n\n${b}`;
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 0 });
    const at = markdown.indexOf(long) + 40;
    const edit = { start: at, end: at, text: '\\\n' };
    const result = ahead.edit(doc, markdown, edit);
    expect(result.refused).toBeUndefined();
    expectBuilt(result.document!, build(markdown.slice(0, at) + edit.text + markdown.slice(at), config, true));
  });
});

describe('what a key costs before it waits for the worker', () => {
  const { a, long, b, config } = JUSTIFIED;

  it('reads from the document alone whether its column may take it', () => {
    // A column with room: Enter may stay in it; the join of its last two
    // paragraphs leaves nothing after it to come back.
    const short = `${a}\n\n${long}\n\n${long}\n\n${b}`;
    const roomy = build(short, config, true);
    const at = short.indexOf(long) + 40;
    expect(mayStayInColumn(roomy, short, { start: at, end: at, text: '\n\n' })).toBe(true);
    const end = short.lastIndexOf(long) + long.length;
    expect(mayStayInColumn(roomy, short, { start: end, end: end + 2, text: '' })).toBe(true);
    // A full page with more after it: the join may bring lines back.
    const long30 = [a, ...Array.from({ length: 30 }, () => long), b].join('\n\n');
    const full = build(long30, config, true);
    const first = long30.indexOf(long) + long.length;
    expect(mayStayInColumn(full, long30, { start: first, end: first + 2, text: '' })).toBe(false);
  });

  it('is refused with budget, before any slice is laid out, when no whole build is timed and the column cannot take it', () => {
    const long30 = [a, ...Array.from({ length: 30 }, () => long), b].join('\n\n');
    const doc = build(long30, config, true);
    const first = long30.indexOf(long) + long.length;
    expect(createLayoutAhead({ content: { editing: true }, config }).edit(doc, long30, { start: first, end: first + 2, text: '' }).refused).toBe('budget');
  });

  it('takes the median of the last builds, the slowest while fewer than three', () => {
    expect(estimateOf([], 7)).toBeUndefined();
    expect(estimateOf([2], 7)).toBe(14);
    expect(estimateOf([1, 2], 1)).toBe(2);
    // One quick build among slow ones does not let a slow one through…
    expect(estimateOf([3, 3, 3, 3, 1], 1)).toBe(3);
    // …and one or two slow builds among quick ones (the first of a page)
    // do not hold every key.
    expect(estimateOf([4, 3, 1, 1, 1], 1)).toBe(1);
  });

  it('declines, before laying anything out, what it would refuse at once', () => {
    const long30 = [a, ...Array.from({ length: 30 }, () => long), b].join('\n\n');
    const doc = build(long30, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config });
    const first = long30.indexOf(long) + long.length;
    expect(ahead.declines(doc, long30, { start: first, end: first + 2, text: '' })).toBe('budget');
    expect(ahead.declines(doc, long30, { start: first, end: first, text: '\r\n' })).toBe('edit');
    expect(ahead.declines(doc, long30, { start: first - 3, end: first - 3, text: 'x' })).toBeUndefined();
  });
});
