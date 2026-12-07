import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import type { LayoutAheadResult } from '../../ahead/index.js';
import type { VDTDocument } from '../../vdt.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, build } from '../editing/kit.js';

// #1846: a letter its paragraph cannot take in place (a line more or
// fewer, a lever that may move, a column that would end otherwise) is laid
// out by a build of the whole chapter on the page's thread when that build
// fits the budget, as Enter and the join are since #1843. What it gives is
// what the build gives; a letter that keeps its lines still takes the
// paragraph's own path.

installSizedStub();

/** Room enough for any whole build of these chapters. */
const ROOMY = 1e6;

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

function expectBuilt(result: LayoutAheadResult, built: VDTDocument, what: string): void {
  expect(result.refused, what).toBeUndefined();
  expect(difference(result.document!.pages, built.pages, 'pages') ?? difference(result.document!.blocks, built.blocks, 'blocks'), what).toBeUndefined();
}

/** The pages a result does not name for painting paint as before. */
function expectPaintedWhereChanged(before: VDTDocument, result: LayoutAheadResult): void {
  const named = new Set(result.paint!.map((p) => p.pageIndex));
  result.document!.pages.forEach((page, i) => {
    if (!named.has(i)) expect(JSON.stringify(page.columns.map((c) => c.blocks.map((b) => b.lines.map((l) => [l.text, l.bbox])))), `page ${i}`).toBe(JSON.stringify(before.pages[i]!.columns.map((c) => c.blocks.map((b) => b.lines.map((l) => [l.text, l.bbox])))));
  });
}

describe('a letter that adds a line to its paragraph, or takes one away', () => {
  const { a, long, b, config } = JUSTIFIED;
  // Enough paragraphs to run onto a second page: the line the letter adds
  // moves lines across the page.
  const markdown = [a, ...Array.from({ length: 30 }, () => long), b].join('\n\n');
  const paragraph = markdown.indexOf(long);
  const caret = { start: paragraph, end: paragraph, text: '' };
  const after = (md: string, start: number, end: number, text: string) => md.slice(0, start) + text + md.slice(end);

  it('is laid out by the whole build when it fits the budget, as the build gives it', () => {
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    ahead.edit(doc, markdown, caret);
    // The words typed at once (a paste of one word would be a key too):
    // the paragraph is a line longer.
    const words = ' and a good many more words than fit on the line it had';
    const at = paragraph + 9;
    const grown = ahead.edit(doc, markdown, { start: at, end: at, text: words });
    const grownText = after(markdown, at, at, words);
    const built = build(grownText, config, true);
    expect(built.blocks[1]!.lines.length).toBeGreaterThan(doc.blocks[1]!.lines.length);
    expect(grown.whole).toBe(true);
    expectBuilt(grown, built, 'a line more');
    expect(grown.markdown).toBe(grownText);
    expectPaintedWhereChanged(doc, grown);
    // Taken back: a line fewer.
    const shrunk = ahead.edit(grown.document!, grownText, { start: at, end: at + words.length, text: '' });
    expect(shrunk.whole).toBe(true);
    expectBuilt(shrunk, doc, 'a line fewer');
    expectPaintedWhereChanged(grown.document!, shrunk);
  });

  it('wraps a word to the next line key by key, each key laid out ahead', () => {
    let md = markdown;
    let doc = build(md, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    ahead.edit(doc, md, caret);
    const lines = doc.blocks[1]!.lines.length;
    // At the end of the paragraph: letters until its last line wraps, then
    // as many back with Backspace.
    let at = paragraph + long.length;
    let whole = 0;
    let typed = 0;
    for (let key = 0; key < 120 && build(md, config, true).blocks[1]!.lines.length === lines; key++) {
      const text = key % 6 === 5 ? ' ' : 'w';
      const result = ahead.edit(doc, md, { start: at, end: at, text });
      md = after(md, at, at, text);
      at++;
      typed++;
      const built = build(md, config, true);
      expectBuilt(result, built, `key ${key}`);
      if (result.whole) whole++;
      // A key that keeps the paragraph's lines takes the paragraph's path.
      else expect(built.blocks[1]!.lines.length).toBe(lines);
      doc = result.document!;
    }
    expect(build(md, config, true).blocks[1]!.lines.length).toBe(lines + 1);
    expect(whole).toBeGreaterThan(0);
    for (let key = 0; key < typed; key++) {
      const result = ahead.edit(doc, md, { start: at - 1, end: at, text: '' });
      md = after(md, at - 1, at, '');
      at--;
      expectBuilt(result, build(md, config, true), `Backspace ${key}`);
      doc = result.document!;
    }
    expect(md).toBe(markdown);
    expect(doc.blocks[1]!.lines.length).toBe(lines);
  });

  it('waits for the worker when the whole build overruns the budget, or none was timed', () => {
    const doc = build(markdown, config, true);
    const edit = { start: paragraph + 9, end: paragraph + 9, text: ' and a good many more words than fit on the line it had' };
    // None timed: nothing tells the build fits.
    expect(createLayoutAhead({ content: { editing: true }, config, budget: ROOMY }).edit(doc, markdown, edit).refused).toBe('budget');
    const tight = createLayoutAhead({ content: { editing: true }, config, budget: 1e-9 });
    tight.edit(doc, markdown, caret);
    expect(tight.edit(doc, markdown, edit).refused).toBe('budget');
    // No whole build: the paragraph's own reason.
    expect(createLayoutAhead({ content: { editing: true }, config, budget: 0 }).edit(doc, markdown, edit).refused).toBe('lines');
  });

  it('keeps the paragraph path for a letter that keeps its lines', () => {
    const doc = build(markdown, config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
    ahead.edit(doc, markdown, caret);
    const at = paragraph + 9;
    const result = ahead.edit(doc, markdown, { start: at, end: at, text: 'x' });
    expect(result.whole).toBeUndefined();
    expectBuilt(result, build(after(markdown, at, at, 'x'), config, true), 'a letter');
    // Only its paragraph is painted.
    expect(result.paint!.every((p) => p.box.height < doc.pages[0]!.height)).toBe(true);
  });
});
