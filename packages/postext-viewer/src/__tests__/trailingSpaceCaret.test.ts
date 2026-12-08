import { describe, expect, it } from 'vitest';
import { buildDocument, caretRect, createLayoutAhead, createMeasurementCache, type PostextConfig, type VDTDocument } from 'postext';
import { createSelection } from '../select.js';
import { DEFAULT_LABELS } from '../labels.js';
import type { ViewerState } from '../state.js';

// #1860: a person types spaces at the end of a footnote, a line of verse,
// an exercise's option, a pair to match or a word bank. Each key is laid
// out ahead, and the caret the viewer draws after each space stands a
// space further on, where the worker's layout of the same text puts it.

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
const worker = (markdown: string): VDTDocument => buildDocument({ markdown, editing: true }, config, createMeasurementCache());

/** The caret the viewer draws with `doc` shown and the caret at `focus`. */
function drawn(doc: VDTDocument, markdown: string, focus: number) {
  const s = {
    options: { document: doc },
    labels: DEFAULT_LABELS,
    doc,
    markdown,
    views: [],
    layout: { boxes: [], width: 0, height: 0 },
    zoom: 1,
    inset: 0,
    selection: null,
    selectionRects: new Map(),
    caret: { anchor: focus, focus, affinity: 'downstream' },
    caretLine: null,
    caretGoal: undefined,
    live: { textContent: '' },
    emit() {},
  } as unknown as ViewerState;
  createSelection(s, () => {}).place();
  return s.caretLine!;
}

const CASES: [string, string, string][] = [
  ['a footnote', 'Text[^a] here.\n\n[^a]: A short note\n\nAfter.\n', 'note'],
  ['a line of verse', ':::verse\nOne line of it\nAnd two\n:::\n', 'of it'],
  ['an exercise\'s option', ':::exercise\nWhich one is it?\n\n- [ ] Madrid of Spain\n- [x] Lisbon\n:::\n', 'of Spain'],
  ['a pair to match', ':::exercise\nJoin each with its home.\n\n- Bee -> Hive of wax\n- Bird -> Nest\n:::\n', 'of wax'],
  ['a word bank', ':::exercise{bank}\nComplete it.\n\n1. The roots take in [[water]].\n\n::bank[stone | wind]\n:::\n', 'wind'],
];

describe.each(CASES)('the caret after spaces typed at the end of %s', (_name, written, word) => {
  it('is drawn a space further on after each, as the worker lays it out', () => {
    let markdown = written;
    let doc = worker(markdown);
    let at = markdown.indexOf(word) + word.length;
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    ahead.edit(doc, markdown, { start: at, end: at, text: '' });
    const first = drawn(doc, markdown, at);
    let before = first;
    for (const key of [' ', ' ']) {
      const result = ahead.edit(doc, markdown, { start: at, end: at, text: key });
      expect(result.refused, `key ${JSON.stringify(key)}`).toBeUndefined();
      markdown = result.markdown!;
      doc = result.document!;
      at++;
      const caret = drawn(doc, markdown, at);
      expect(caret.blockId).toBe(first.blockId);
      expect(caret.from.y).toBeCloseTo(first.from.y, 6);
      expect(caret.from.x).toBeGreaterThan(before.from.x);
      expect(caretRect(worker(markdown), at)).toEqual(caret);
      before = caret;
    }
  });
});
