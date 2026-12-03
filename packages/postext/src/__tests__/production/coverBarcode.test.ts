import { describe, it, expect } from 'vitest';
import { coverPage, resolveBindingMeasures, softcoverSheet, type CoverConfig } from '../../production/index.js';
import { collectConfigWarnings } from '../../checks/configWarnings.js';
import type { PostextConfig } from '../../types.js';

const trim = { width: 170, height: 240 };
const m = resolveBindingMeasures({ id: 'x', name: 'X', style: 'perfect' }, trim);
const sheet = softcoverSheet(trim, 20, m, false);
const isbn = '978-0-306-40615-7';

/** The barcode's box, mm from the trim's corner. */
function issues(cover?: CoverConfig): string[] {
  return coverPage(sheet, { ...(cover ? { cover } : {}), isbn, resources: [] }).issues.map((i) => i.kind);
}
function barcode(cover?: CoverConfig): { x: number; y: number; width: number; height: number } {
  const el = (coverPage(sheet, { ...(cover ? { cover } : {}), isbn, resources: [] }).template.decoration!.elements as {
    id: string; placement: { offset: { x: { value: number }; y: { value: number } }; size: { width: { value: number }; height: { value: number } } };
  }[]).find((e) => e.id === 'cover-isbn')!;
  const p = el.placement;
  return { x: p.offset.x.value, y: p.offset.y.value, width: p.size.width.value, height: p.size.height.value };
}
const zone = (name: string) => {
  const z = sheet.zones.find((c) => c.name === name)!;
  return { x: z.safe.x - sheet.trim.x, y: z.safe.y - sheet.trim.y, width: z.safe.width, height: z.safe.height };
};

describe('the ISBN barcode’s place on the cover', () => {
  it('stands in the back cover’s corner by the spine and the foot by default', () => {
    const b = barcode();
    const s = zone('back');
    expect(b.x + b.width).toBeCloseTo(s.x + s.width, 3);
    expect(b.y + b.height).toBeCloseTo(s.y + s.height, 3);
    expect(barcode({ barcode: {} })).toEqual(b);
  });

  it('stands where the design places it: by a corner of a zone’s safe area, moved by x and y', () => {
    const s = zone('back');
    const b = barcode({ barcode: { edge: 'bottom-left', x: 4, y: -30 } });
    expect(b.x).toBeCloseTo(s.x + 4, 3);
    expect(b.y + b.height).toBeCloseTo(s.y + s.height - 30, 3);
    const f = zone('front');
    const c = barcode({ barcode: { zone: 'front', edge: 'top' } });
    expect(c.x + c.width / 2).toBeCloseTo(f.x + f.width / 2, 3);
    expect(c.y).toBeCloseTo(f.y, 3);
  });

  it('stands by the board of a flap the sheet has not, and by default where its corner is no corner', () => {
    const b = barcode({ barcode: { zone: 'flapBack', edge: 'bottom-left' } });
    expect(b.x).toBeCloseTo(zone('back').x, 3);
    expect(barcode({ barcode: { edge: 'middle' as never } })).toEqual(barcode());
  });

  it('warns of a place it cannot follow', () => {
    const config = { cover: { barcode: { zone: 'lid', edge: 'middle', x: 'far', depth: 2 } } } as unknown as PostextConfig;
    const paths = collectConfigWarnings(config).map((w) => w.path);
    expect(paths).toEqual(expect.arrayContaining(['cover.barcode.zone', 'cover.barcode.edge', 'cover.barcode.x', 'cover.barcode.depth']));
    const fine = { cover: { barcode: { zone: 'back', edge: 'bottom-left', x: 4, y: -30 } } } as unknown as PostextConfig;
    expect(collectConfigWarnings(fine).filter((w) => w.path.startsWith('cover.barcode'))).toEqual([]);
  });

  it('says so when the place asked runs past the zone’s safe area, and keeps it there', () => {
    expect(issues()).not.toContain('coverBarcodeOutside');
    expect(issues({ barcode: { edge: 'bottom-left', x: 4, y: -30 } })).not.toContain('coverBarcodeOutside');
    const s = zone('back');
    const moved = { barcode: { x: 6 } };
    expect(issues(moved)).toContain('coverBarcodeOutside');
    expect(barcode(moved).x + barcode(moved).width).toBeCloseTo(s.x + s.width + 6, 3);
    // The spine of a 20 mm book is narrower than the symbol.
    expect(issues({ barcode: { zone: 'spine', edge: 'center' } })).toContain('coverBarcodeOutside');
  });
});
