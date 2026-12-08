import { describe, expect, it } from 'vitest';
import type { VDTDocument, VDTPage } from 'postext';
import { hostPaints, paintsByAreas } from '../host.js';

// #1854: a host painter for some pages only. The viewer painting the other
// pages by areas and moves, and the host's page whole, is driven in Chrome
// (e2e/moves/host.mjs).

const doc = { pages: [{ dieCut: undefined }, { dieCut: { shapes: [] } }, {}] } as unknown as VDTDocument;
const [plain, cut] = doc.pages as [VDTPage, VDTPage];
const paintPage = () => {};
const onlyCut = (page: VDTPage) => !!(page as { dieCut?: unknown }).dieCut;

describe('hostPaints', () => {
  it('leaves every page to the viewer without a host painter', () => {
    expect(hostPaints({}, plain, doc)).toBe(false);
    // `paintsPage` alone paints nothing.
    expect(hostPaints({ paintsPage: () => true }, cut, doc)).toBe(false);
  });

  it('gives the host every page when it does not say which', () => {
    expect(hostPaints({ paintPage }, plain, doc)).toBe(true);
    expect(hostPaints({ paintPage }, cut, doc)).toBe(true);
  });

  it('gives the host only the pages it takes', () => {
    expect(hostPaints({ paintPage, paintsPage: onlyCut }, cut, doc)).toBe(true);
    expect(hostPaints({ paintPage, paintsPage: onlyCut }, plain, doc)).toBe(false);
  });

  it('leaves the page to the host when its answer throws', () => {
    const errors: unknown[] = [];
    const boom = new Error('no answer');
    expect(hostPaints({ paintPage, paintsPage: () => { throw boom; } }, plain, doc, (e) => errors.push(e))).toBe(true);
    expect(errors).toEqual([boom]);
  });
});

describe('paintsByAreas', () => {
  it('makes over by areas only a painting of the viewer that stays the viewer\'s', () => {
    expect(paintsByAreas(false, false)).toBe(true);
    // A move onto the host's page: painted whole.
    expect(paintsByAreas(false, true)).toBe(false);
    // The host's painting handed back to the viewer: painted whole.
    expect(paintsByAreas(true, false)).toBe(false);
    expect(paintsByAreas(true, true)).toBe(false);
  });
});
