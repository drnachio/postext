import { describe, expect, it } from 'vitest';
import { buildDocument, caretRect, createLayoutAhead, createMeasurementCache, type PostextConfig, type VDTDocument } from 'postext';
import { createSelection } from '../select.js';
import { DEFAULT_LABELS } from '../labels.js';
import type { ViewerState } from '../state.js';

// #1856: a host writes a heading as `text + ' {attrs}'` and a person types
// spaces, then letters, at the end of its title. Each key is laid out
// ahead and the caret the viewer draws stands after it, on the heading's
// line, not at the start of the next paragraph.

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

/** The viewer's state with `doc` shown and the caret at `focus`, placed as
 *  the viewer places it. */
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

describe('the caret after a space typed at the end of a heading with attributes', () => {
  it('is drawn after the space, on the heading\'s line, key after key', () => {
    let markdown = '# Title {lead="x"}\n\nBody';
    let doc = worker(markdown);
    const heading = doc.blocks[0]!;
    expect(heading.type).toBe('heading');
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    let at = '# Title'.length;
    ahead.edit(doc, markdown, { start: at, end: at, text: '' });
    let before = drawn(doc, markdown, at);
    expect(before.blockId).toBe(heading.id);
    for (const key of [' ', ' ', 'B', 'e', 'e', 's']) {
      const result = ahead.edit(doc, markdown, { start: at, end: at, text: key });
      expect(result.refused, `key ${JSON.stringify(key)}`).toBeUndefined();
      markdown = result.markdown!;
      doc = result.document!;
      at++;
      const caret = drawn(doc, markdown, at);
      expect(caret.blockId, `after ${JSON.stringify(key)}`).toBe(heading.id);
      expect(caret.from.y).toBeCloseTo(before.from.y, 6);
      expect(caret.from.x).toBeGreaterThan(before.from.x);
      // The worker's layout of the same text draws it in the same place.
      expect(caretRect(worker(markdown), at)).toEqual(caret);
      before = caret;
    }
    expect(markdown).toBe('# Title  Bees {lead="x"}\n\nBody');
  });
});
