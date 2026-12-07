import { describe, expect, it } from 'vitest';
import { buildDocument, createLayoutAhead, createMeasurementCache, type PostextConfig, type VDTDocument } from 'postext';
import { documentsAlike, pagesAlike } from '../alike.js';

// #1843: Enter and the key that joins two paragraphs laid out ahead, in
// their column or by a whole build on the page's thread. When the worker's
// layout of the same text comes, the viewer compares it page by page with
// the pages it shows (`relayout`): none may differ, or the page would be
// painted twice.

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const config: PostextConfig = {
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};
/** The worker's layout: a build of its own, with its own measurements. */
const worker = (markdown: string): VDTDocument => buildDocument({ markdown, editing: true }, config, createMeasurementCache());

const LONG = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen before the flow.';

function expectNothingRepainted(shown: VDTDocument, built: VDTDocument): void {
  expect(shown.pages.length).toBe(built.pages.length);
  expect(documentsAlike(shown, built)).toBe(true);
  shown.pages.forEach((page, i) => expect(pagesAlike(page, built.pages[i]!), `page ${i}`).toBe(true));
}

describe('Enter and the join laid out ahead, then by the worker', () => {
  for (const [name, paragraphs] of [
    ['in their column', 3],
    ['across pages, by a whole build', 60],
  ] as const) {
    it(`paint nothing again when the worker's layout comes (${name})`, () => {
      const markdown = ['One', ...Array.from({ length: paragraphs }, () => LONG), 'Two'].join('\n\n');
      const doc = worker(markdown);
      expect(doc.pages.length > 1).toBe(paragraphs > 3);
      const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
      const at = markdown.indexOf(LONG) + 40;
      ahead.edit(doc, markdown, { start: at, end: at, text: '' });
      const end = markdown.indexOf(LONG) + LONG.length;
      let whole = 0;
      for (const edit of [
        { start: at, end: at, text: '\n\n' }, // Enter
        { start: at, end: at, text: '\\\n' }, // Shift+Enter
        // Backspace at the next paragraph's start, or Delete at the end of
        // this one: the two line feeds between them go.
        { start: end, end: end + 2, text: '' },
      ]) {
        const result = ahead.edit(doc, markdown, edit);
        expect(result.refused, JSON.stringify(edit)).toBeUndefined();
        if (result.whole) whole++;
        expectNothingRepainted(result.document!, worker(markdown.slice(0, edit.start) + edit.text + markdown.slice(edit.end)));
      }
      // Across pages, the lines after the key cross a page.
      expect(whole > 0).toBe(paragraphs > 3);
    });
  }
});

// #1846: a letter that adds a line to its paragraph or takes one away, laid
// out by the whole build, is what the worker gives too.
describe('a letter that changes its paragraph\'s lines, laid out ahead, then by the worker', () => {
  it('paints nothing again when the worker\'s layout comes', () => {
    const markdown = ['One', ...Array.from({ length: 60 }, () => LONG), 'Two'].join('\n\n');
    let doc = worker(markdown);
    expect(doc.pages.length).toBeGreaterThan(1);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    const start = markdown.indexOf(LONG);
    ahead.edit(doc, markdown, { start, end: start, text: '' });
    const lines = doc.blocks[1]!.lines.length;
    // Letters at the paragraph's end until a word wraps, then Backspace.
    const end = start + LONG.length;
    let text = markdown;
    let typed = 0;
    while (typed < 120 && worker(text).blocks[1]!.lines.length === lines) {
      text = `${text.slice(0, end + typed)}${typed % 6 === 5 ? ' ' : 'w'}${text.slice(end + typed)}`;
      typed++;
    }
    const keys = [
      ...Array.from({ length: typed }, (_, k) => ({ start: end + k, end: end + k, text: k % 6 === 5 ? ' ' : 'w' })),
      ...Array.from({ length: typed }, (_, k) => ({ start: end + typed - k - 1, end: end + typed - k, text: '' })),
    ];
    text = markdown;
    let whole = 0;
    for (const edit of keys) {
      const result = ahead.edit(doc, text, edit);
      expect(result.refused, JSON.stringify(edit)).toBeUndefined();
      if (result.whole) whole++;
      text = text.slice(0, edit.start) + edit.text + text.slice(edit.end);
      expectNothingRepainted(result.document!, worker(text));
      doc = result.document!;
    }
    expect(text).toBe(markdown);
    // The key that wraps the word and the one that brings it back.
    expect(whole).toBeGreaterThanOrEqual(2);
  });
});
