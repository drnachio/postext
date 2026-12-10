import { describe, expect, it } from 'vitest';
import type { VDTDocument } from 'postext';
import { overResolvedPictureWarnings } from './overResolved.js';

// #1931: a book whose figures print at 1000–1500 ppi lost some of them to
// memory in whole-book builds. The check names those that carry far more
// pixels than print needs.

type Placed = { id: string; kind: 'bitmap' | 'svg'; widthPx: number; bitmap?: { width: number; height: number }; fileId?: string; crop?: number };

/** A laid-out document at 72 px per inch setting each picture `widthPx`
 *  wide: the first in a page's column, the rest as its floats. */
function docOf(placed: Placed[]): VDTDocument {
  const block = (b: Placed) => ({
    resourceBlock: {
      kind: b.kind,
      bodyRect: { x: 0, y: 0, width: b.widthPx, height: 100 },
      ...(b.crop ? { bodySource: { x: 0, y: 0, width: b.crop, height: b.crop } } : {}),
      resource: { id: b.id, kind: b.kind, ...(b.bitmap ? { bitmap: { fileId: `f-${b.id}`, ...b.bitmap } } : {}), ...(b.fileId ? { svg: { fileId: b.fileId } } : {}) },
    },
  });
  const [first, ...rest] = placed.map(block);
  return {
    config: { page: { dpi: 72 } },
    blocks: [],
    pages: [{ columns: [{ blocks: first ? [first] : [] }], floats: rest }],
  } as unknown as VDTDocument;
}

describe('overResolvedPictureWarnings (#1931)', () => {
  it('names a bitmap set at over twice the print resolution, measured where it is largest', () => {
    // 6000 px across 3 in (216 px at 72 dpi) is 2000 ppi; elsewhere 6 in.
    const doc = docOf([
      { id: 'photo', kind: 'bitmap', widthPx: 216, bitmap: { width: 6000, height: 4000 } },
      { id: 'photo', kind: 'bitmap', widthPx: 432, bitmap: { width: 6000, height: 4000 } },
    ]);
    expect(overResolvedPictureWarnings(doc, 300).map((w) => w.payload)).toEqual([
      { kind: 'pictureOverResolved', resourceId: 'photo', ppi: 1000, target: 300, megapixels: 24, neededMegapixels: 2.2 },
    ]);
  });

  it('leaves alone a picture near the print resolution, a small one, and a crop that uses its pixels', () => {
    const doc = docOf([
      // 3000 px across 6 in: 500 ppi.
      { id: 'fair', kind: 'bitmap', widthPx: 432, bitmap: { width: 3000, height: 2000 } },
      // An icon at 2400 ppi: 0.6 megapixels.
      { id: 'icon', kind: 'bitmap', widthPx: 36, bitmap: { width: 1200, height: 500 } },
      // A quarter of 8000 px across 4 in: 500 ppi.
      { id: 'crop', kind: 'bitmap', widthPx: 288, bitmap: { width: 8000, height: 6000 }, crop: 0.25 },
    ]);
    expect(overResolvedPictureWarnings(doc, 300)).toEqual([]);
  });

  it('measures each photo an SVG embeds across the share of the figure it is drawn on', () => {
    const doc = docOf([{ id: 'plate', kind: 'svg', widthPx: 360, fileId: 'svg-1' }]);
    const surveys = new Map([['svg-1', [
      // Half of a 5 in figure: 4000 px across 2.5 in, 1600 ppi.
      { pxWidth: 4000, pxHeight: 3000, share: 0.5 },
      // A quarter: 600 px across 1.25 in, 480 ppi, under the limit.
      { pxWidth: 600, pxHeight: 400, share: 0.25 },
    ]]]);
    expect(overResolvedPictureWarnings(doc, 300, surveys).map((w) => w.payload)).toEqual([
      { kind: 'pictureOverResolved', resourceId: 'plate', ppi: 1600, target: 300, megapixels: 12, neededMegapixels: 0.4 },
    ]);
    expect(overResolvedPictureWarnings(doc, 300)).toEqual([]);
  });
});
