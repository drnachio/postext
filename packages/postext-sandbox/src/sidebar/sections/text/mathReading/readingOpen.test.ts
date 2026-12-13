// A formula picked on a page stays with the Formula reading tab (#1978).
import { describe, expect, it } from 'vitest';
import type { VDTDocument } from 'postext';
import type { PageSelection } from '../../../../selection/pageSelection.js';
import { formulaReadingHolds, holdFormulaReading } from './readingOpen.js';

const doc = { pages: [{ index: 0, columns: [], floats: [] }], blocks: [
  { id: 'm', type: 'mathDisplay', bbox: { x: 0, y: 0, width: 10, height: 10 }, lines: [], mathRender: { tex: 'x' } },
  { id: 'p', type: 'paragraph', bbox: { x: 0, y: 20, width: 10, height: 10 }, lines: [] },
] } as unknown as VDTDocument;
const sel = (id: string, origin: 'page' | 'editor' = 'page') => ({ pageIndex: 0, chain: [{ level: 'block', id, source: { kind: 'markdown', start: 0, end: 1 } }], level: 0, point: { x: 1, y: 1 }, origin }) as unknown as PageSelection;

describe('formulaReadingHolds', () => {
  it('keeps a formula picked on a page while the tab is on screen', () => {
    expect(formulaReadingHolds(doc, sel('m'))).toBe(false);
    const release = holdFormulaReading();
    expect(formulaReadingHolds(doc, sel('m'))).toBe(true);
    // Not a paragraph without formulas, nor a selection following the caret.
    expect(formulaReadingHolds(doc, sel('p'))).toBe(false);
    expect(formulaReadingHolds(doc, sel('m', 'editor'))).toBe(false);
    release();
    expect(formulaReadingHolds(doc, sel('m'))).toBe(false);
  });
});
