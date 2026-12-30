import { describe, expect, it } from 'vitest';
import { buildDocument, caretRect, createLayoutAhead, createMeasurementCache, type DesignElement, type PostextConfig, type VDTDocument } from 'postext';
import { createSelection } from '../select.js';
import { DEFAULT_LABELS } from '../labels.js';
import type { ViewerState } from '../state.js';
import { sevenPixelCells } from './fixtures/caretFont.js';

sevenPixelCells(350);

// #1858: a chapter title set in an opener band, its heading written
// `text + ' {attrs}'`. A person types spaces, then letters, at the end of
// the title: each key is laid out ahead, and the caret the viewer draws
// stands after it, on the title's line in the band, and every letter of
// the title keeps its caret.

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

const pt = (value: number) => ({ value, unit: 'pt' as const });
const TITLE: DesignElement = {
  kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(20), lineHeight: 1.2,
  placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(30) }, size: { width: pt(250), height: 'auto' } },
};
const LEAD: DesignElement = {
  kind: 'text', id: 'lead', content: '{attr.lead}', fontSize: pt(10), lineHeight: 1.2,
  placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(80) }, size: { width: pt(250), height: 'auto' } },
};
const config: PostextConfig = {
  page: { dpi: 72, width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  layout: { layoutType: 'single' },
  headings: { balancing: { enabled: false }, levels: [{
    level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' },
    advancedDesign: { enabled: true, slot: { elements: [TITLE, LEAD] } },
  }] },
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

describe('the caret after a space typed at the end of a title in an opener band', () => {
  it('is drawn after the space, on the title\'s line, key after key', () => {
    let markdown = '# Setting the line {lead="A lead"}\n\nBody text.\n';
    const start = 2;
    const end = start + 'Setting the line'.length;
    let doc = worker(markdown);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    ahead.edit(doc, markdown, { start: end, end, text: '' });
    const line = drawn(doc, markdown, end);
    expect(line.blockId).toBe('band0');
    let at = end;
    for (const key of [' ', ' ', 'B', 'e', 'e', 's']) {
      const result = ahead.edit(doc, markdown, { start: at, end: at, text: key });
      expect(result.refused, `key ${JSON.stringify(key)}`).toBeUndefined();
      markdown = result.markdown!;
      doc = result.document!;
      at++;
      const caret = drawn(doc, markdown, at);
      expect(caret.blockId, `after ${JSON.stringify(key)}`).toBe('band0');
      expect(caret.from.y).toBeCloseTo(line.from.y, 6);
      expect(caret.to.y).toBeCloseTo(line.to.y, 6);
      // A step after the caret before the key, as the worker's layout of
      // the same text draws it.
      expect(caret.from.x - drawn(doc, markdown, at - 1).from.x, `after ${JSON.stringify(key)}`).toBeCloseTo(7, 6);
      expect(caretRect(worker(markdown), at)).toEqual(caret);
      // Every letter before it keeps its caret on the line, in order.
      for (let offset = start + 1; offset < at; offset++) {
        const letter = drawn(doc, markdown, offset);
        expect(letter.from.y, `offset ${offset} after ${JSON.stringify(key)}`).toBeCloseTo(line.from.y, 6);
        expect(letter.from.x - drawn(doc, markdown, offset - 1).from.x, `offset ${offset} after ${JSON.stringify(key)}`).toBeCloseTo(7, 6);
      }
    }
    expect(markdown).toBe('# Setting the line  Bees {lead="A lead"}\n\nBody text.\n');
  });
});
