import { describe, expect, it } from 'vitest';
import { buildDocument, caretRect, createMeasurementCache, type PostextConfig, type VDTDocument } from 'postext';
import { createSelection } from '../select.js';
import { DEFAULT_LABELS } from '../labels.js';
import type { ViewerState } from '../state.js';
import { sevenPixelCells } from './fixtures/caretFont.js';

sevenPixelCells(210);

// #1861: a stanza of verse goes on in the next column after a line feed. A
// person who puts the caret at the start of the line that opens the second
// column sees it there, not at the end of the line before.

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

const STANZA = '**2** Light she was and like a fairy,\n  And her shoes were number nine,\nHerring boxes without topses,\n  Sandals were for Clementine.';

describe('the caret at the start of a verse line that begins a column', () => {
  it('is drawn in that column, apart from the end of the line before', () => {
    const markdown = `:::columns{count=2 gap=4mm}\n:::verse{align=start}\n${STANZA}\n:::\n:::\n`;
    const doc = buildDocument({ markdown, editing: true }, config, createMeasurementCache());
    const parts = doc.blocks.filter((b) => b.lines.length > 0);
    expect(parts).toHaveLength(2);
    const end = markdown.indexOf('number nine,') + 'number nine,'.length;
    const before = drawn(doc, markdown, end);
    const start = drawn(doc, markdown, end + 1);
    expect(before.blockId).toBe(parts[0]!.id);
    expect(start.blockId).toBe(parts[1]!.id);
    expect(start.from.y).toBeLessThan(before.from.y);
    expect(start).toEqual(caretRect(doc, end + 1, { affinity: 'downstream' }));
    expect(drawn(doc, markdown, end + 2).from.x - start.from.x).toBeCloseTo(7, 6);
  });
});
