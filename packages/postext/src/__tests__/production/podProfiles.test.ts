import { describe, it, expect } from 'vitest';
import { buildCover, findBindingProfile, versionSheets, type BuiltCover, type ProductionVersion, type VersionSheets } from '../../production/index.js';
import { importProductionProfiles, exportProductionProfiles } from '../../production/exchange.js';
import { POD_BINDING_PROFILES } from '../../defaults/output/podProfiles.js';
import type { PostextConfig } from '../../types.js';

// Print-on-demand profiles (#1774): the spine and the sheet match each
// platform's published figures, whatever paper the book itself names.

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext() {
    return { font: '', measureText: (t: string) => ({ width: t.length * 7 }) };
  }
};

const IN = 25.4;
const sixByNine = { width: 6 * IN, height: 9 * IN };
// The book's own paper, which a platform's thickness per page replaces.
const runs = (pages: number) => [{ pages, grammage: 90, bulk: 1.25 }];
const sheets = (binding: string, pages: number, trim = sixByNine, extra: Partial<ProductionVersion> = {}) =>
  versionSheets({ id: 'v', name: 'V', binding, ...extra }, trim, runs(pages)) as VersionSheets;
const inches = (mm: number) => mm / IN;
const kinds = (s: { warnings: { kind: string }[] }) => s.warnings.map((w) => w.kind);

describe('KDP paperback', () => {
  it('sizes the spine and the sheet as KDP\'s formula does', () => {
    const s = sheets('kdp-paperback-white', 300);
    expect(inches(s.spine.used)).toBeCloseTo(0.6756, 4);
    expect(inches(s.cover.width)).toBeCloseTo(12.9256, 4);
    expect(inches(s.cover.height)).toBeCloseTo(9.25, 4);
    expect(inches(sheets('kdp-paperback-cream', 200).spine.used)).toBeCloseTo(0.5, 4);
    expect(inches(sheets('kdp-paperback-premium-color', 300).spine.used)).toBeCloseTo(0.7041, 4);
    expect(inches(sheets('kdp-paperback-groundwood', 400).spine.used)).toBeCloseTo(0.94, 4);
  });

  it('keeps text 0.125 in inside the trim and 0.0625 in inside the spine folds', () => {
    const s = sheets('kdp-paperback-white', 300);
    const front = s.cover.zones.find((z) => z.name === 'front')!;
    const spine = s.cover.zones.find((z) => z.name === 'spine')!;
    expect(front.safe.x - front.rect.x).toBeCloseTo(3.175, 6);
    expect(spine.safe.x - spine.rect.x).toBeCloseTo(1.5875, 6);
  });

  it('rounds an odd count to even, warns below 79 pages for spine text and outside the page range', () => {
    expect(sheets('kdp-paperback-white', 301).spine.pages).toBe(302);
    expect(kinds(sheets('kdp-paperback-white', 78))).toContain('spineTextTooFewPages');
    expect(kinds(sheets('kdp-paperback-white', 80))).not.toContain('spineTextTooFewPages');
    // KDP letters a 4.5 mm spine: the generic 6 mm minimum does not apply.
    expect(kinds(sheets('kdp-paperback-white', 80))).not.toContain('spineTooThinForText');
    expect(sheets('kdp-paperback-white', 20).warnings).toContainEqual({ kind: 'pagesOutOfRange', profile: 'kdp-paperback-white', pages: 20, limit: 24, side: 'min' });
    expect(kinds(sheets('kdp-paperback-cream', 800))).toContain('pagesOutOfRange');
    expect(kinds(sheets('kdp-paperback-standard-color', 60))).toContain('pagesOutOfRange');
  });
});

describe('KDP hardcover (case laminate)', () => {
  // KDP's cover calculator, as measured by two independent studies: spine
  // pages × caliper + 4.8 mm, board trim + 5 × trim + 6 mm, 15 mm wrap.
  it('matches the cover calculator on every trim', () => {
    const s = sheets('kdp-hardcover-white', 300);
    expect(inches(s.spine.caseSpine!)).toBeCloseTo(0.8646, 4);
    expect(s.cover.width).toBeCloseTo(366.76, 2);
    expect(s.cover.height).toBeCloseTo(264.6, 2);
    const fullWidth: [number, number, number][] = [
      [5.5, 8.5, 13.4394],
      [6.14, 9.21, 14.7194],
      [7, 10, 16.4394],
      [8.25, 11, 18.9394],
    ];
    for (const [w, h, expected] of fullWidth) {
      expect(inches(sheets('kdp-hardcover-white', 300, { width: w * IN, height: h * IN }).cover.width)).toBeCloseTo(expected, 3);
    }
    expect(inches(sheets('kdp-hardcover-cream', 300).spine.caseSpine!)).toBeCloseTo(0.939, 3);
    expect(inches(sheets('kdp-hardcover-premium-color', 550).spine.caseSpine!)).toBeCloseTo(1.4798, 3);
  });

  it('keeps the 10 mm hinge beside the spine clear and asks for 75–550 pages', () => {
    const s = sheets('kdp-hardcover-white', 300);
    const front = s.cover.zones.find((z) => z.name === 'front')!;
    const back = s.cover.zones.find((z) => z.name === 'back')!;
    expect(front.safe.x - front.rect.x).toBeCloseTo(10 + 0.125 * IN - 2, 6);
    expect(back.rect.x + back.rect.width - (back.safe.x + back.safe.width)).toBeCloseTo(10 + 0.125 * IN - 2, 6);
    // Fore-edge: 0.125 in inside the board edge.
    expect(front.rect.x + front.rect.width - (front.safe.x + front.safe.width)).toBeCloseTo(0.125 * IN, 6);
    expect(kinds(sheets('kdp-hardcover-white', 70))).toContain('pagesOutOfRange');
    expect(kinds(sheets('kdp-hardcover-white', 560))).toContain('pagesOutOfRange');
  });
});

describe('IngramSpark and Lulu', () => {
  it('marks IngramSpark\'s spine as an estimate until the template\'s is set', () => {
    const s = sheets('ingramspark-paperback-creme', 300);
    expect(inches(s.spine.used)).toBeCloseTo(300 / 444, 4);
    expect(kinds(s)).toContain('spineEstimated');
    expect(kinds(sheets('ingramspark-paperback-creme', 300, sixByNine, { spineOverride: 17 }))).not.toContain('spineEstimated');
    expect(kinds(sheets('ingramspark-paperback-creme', 40))).toContain('spineTextTooFewPages');
    expect(kinds(sheets('ingramspark-paperback-creme', 50))).not.toContain('spineTextTooFewPages');
  });

  it('lays IngramSpark\'s case laminate out as its file guide gives it', () => {
    const s = sheets('ingramspark-hardcover-white', 300, sixByNine, { spineOverride: 15 });
    // 0.625 + board + 0.5 + spine + 0.5 + board + 0.625 in, the board
    // 0.185 in narrower and 0.25 in taller than the trim.
    const board = (6 - 0.185) * IN;
    const spine = s.spine.caseSpine!;
    expect(s.cover.width).toBeCloseTo(2 * 0.625 * IN + 2 * board + 2 * 0.5 * IN + spine, 6);
    expect(s.cover.height).toBeCloseTo(2 * 0.625 * IN + (9 + 0.25) * IN, 6);
  });

  it('gives Lulu\'s paperback pages ÷ 444 + 0.06 in, and its casewrap spine from the table', () => {
    expect(inches(sheets('lulu-paperback', 200).spine.used)).toBeCloseTo(200 / 444 + 0.06, 6);
    const cw = sheets('lulu-casewrap', 300);
    expect(inches(cw.spine.caseSpine!)).toBeCloseTo(0.9375, 6);
    expect(inches(sheets('lulu-casewrap', 84).spine.caseSpine!)).toBeCloseTo(0.25, 6);
    expect(inches(sheets('lulu-casewrap', 85).spine.caseSpine!)).toBeCloseTo(0.5, 6);
    expect(cw.cover.width).toBeCloseTo(2 * 0.75 * IN + 2 * (6 + 0.125) * IN + 0.9375 * IN, 6);
    expect(cw.cover.height).toBeCloseTo(2 * 0.75 * IN + 9.25 * IN, 6);
  });
});

describe('platform profiles as data', () => {
  it('are found by id and survive an export and import, negative setback included', () => {
    for (const p of POD_BINDING_PROFILES) expect(findBindingProfile(p.id)).toBe(p);
    const { bindings, issues } = importProductionProfiles(JSON.parse(JSON.stringify(exportProductionProfiles([], POD_BINDING_PROFILES))));
    expect(issues).toEqual([]);
    expect(bindings).toEqual(POD_BINDING_PROFILES);
  });

  it('leaves the spine of a book on too few pages unlettered', () => {
    const config = {
      page: { sizePreset: 'custom', width: { value: 6 * IN, unit: 'mm' }, height: { value: 9 * IN, unit: 'mm' } },
      production: { versions: [{ id: 'kdp', name: 'KDP', binding: 'kdp-paperback-white' }] },
    } as PostextConfig;
    const frames = (pages: number) => (buildCover({ config, version: 'kdp', pages, metadata: { title: 'T', author: 'A' } }) as BuiltCover).config.pageTemplates![0]!.frames!.map((f) => f.name);
    expect(frames(60)).not.toContain('spine');
    expect(frames(120)).toContain('spine');
  });
});
