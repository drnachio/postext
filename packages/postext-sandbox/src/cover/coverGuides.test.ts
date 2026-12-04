import { describe, expect, it } from 'vitest';
import { versionSheets, barcodeBoxRect, type VersionSheets } from 'postext/production';
import { coverGuideShapes } from './coverGuides.js';

describe('cover guides', () => {
  const IN = 25.4;
  const s = versionSheets({ id: 'v', name: 'V', binding: 'kdp-paperback-white' }, { width: 6 * IN, height: 9 * IN }, [{ pages: 200, grammage: 80, bulk: 1.6 }]) as VersionSheets;

  it('draws the trim, each fold once, every safe area and the barcode box', () => {
    const box = barcodeBoxRect(s.cover, s.profile.barcodeBox!)!;
    const shapes = coverGuideShapes({ sheet: s.cover, barcodeBox: box });
    expect(shapes.filter((g) => g.family === 'trim')).toHaveLength(1);
    // A softcover without flaps: the two spine folds.
    expect(shapes.filter((g) => g.family === 'folds')).toHaveLength(2);
    expect(shapes.filter((g) => g.family === 'safe')).toHaveLength(s.cover.zones.length);
    expect(shapes.filter((g) => g.family === 'barcode')).toEqual([{ family: 'barcode', kind: 'rect', rect: box, filled: true }]);
    expect(coverGuideShapes({ sheet: s.cover }).some((g) => g.family === 'barcode')).toBe(false);
  });
});
