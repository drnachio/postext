import { afterEach, describe, expect, it } from 'vitest';
import type { VDTDocument } from 'postext';
import { followEditorCaret, followsCaret } from './viewerSelection.js';
import { clearPageSelection, pageSelectionNow, setPageSelection } from './selectionStore.js';

afterEach(() => clearPageSelection());

const docA = { pages: [], blocks: [] } as unknown as VDTDocument;
const docB = { pages: [], blocks: [] } as unknown as VDTDocument;
const deps = { dispatch: () => () => {}, activePanel: () => null, sourceOfPage: () => null };
const picked = (origin: 'editor' | 'page') => ({ pageIndex: 0, chain: [], level: 0, point: { x: 0, y: 0 }, origin });

describe('the caret followed on a page (#2257)', () => {
  it('follows a new layout again when the caret was not found on the last one', () => {
    // The caret stood in lines the last layout did not hold: nothing picked.
    expect(followsCaret({ key: 'c:9:9:9', doc: docA, pending: true }, 'c:9:9:9', docB)).toBe(true);
    // Found, and picked by a click since: the click's pick stays.
    setPageSelection(picked('page'), docA);
    expect(followsCaret({ key: 'c:9:9:9', doc: docA }, 'c:9:9:9', docB)).toBe(false);
    // The same layout is not read twice.
    expect(followsCaret({ key: 'c:9:9:9', doc: docA, pending: true }, 'c:9:9:9', docA)).toBe(false);
  });

  it('lets go of the block it picked when the caret is in lines the page does not hold yet', () => {
    setPageSelection(picked('editor'), docA);
    expect(followEditorCaret(docA, 12, deps, undefined, undefined, true)).toBe(false);
    expect(pageSelectionNow()).toBeNull();
    // A block picked on the page is the reader's: it stays.
    setPageSelection(picked('page'), docA);
    followEditorCaret(docA, 12, deps, undefined, undefined, true);
    expect(pageSelectionNow()?.selection.origin).toBe('page');
  });
});
