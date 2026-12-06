import { describe, expect, it } from 'vitest';
import {
  DEFAULT_GUIDE_FAMILIES,
  GUIDE_COLOR,
  GUIDE_FAMILIES,
  barcodeBoxRect,
  coverGuideShapes,
  paintGuides,
  promoSheet,
  versionSheets,
  type GuideCanvas,
  type GuideShape,
  type ProductionSheet,
  type ProductionVersion,
  type VersionSheets,
} from '../../production/index.js';

// The bleed guide (#1799): the sheet's own edge, only when it is asked for.

const IN = 25.4;
const trim = { width: 6 * IN, height: 9 * IN };
const sheets = (binding: string, extra: Partial<ProductionVersion> = {}) =>
  versionSheets({ id: 'v', name: 'V', binding, ...extra }, trim, [{ pages: 240, grammage: 90, bulk: 1.25 }]) as VersionSheets;
const bleedOf = (sheet: ProductionSheet) => coverGuideShapes({ sheet }, GUIDE_FAMILIES).filter((s) => s.family === 'bleed');
const edge = (sheet: ProductionSheet): GuideShape => ({ family: 'bleed', kind: 'rect', rect: { x: 0, y: 0, width: sheet.width, height: sheet.height } });

describe('the bleed guide (#1799)', () => {
  it('is a family with a colour of its own, outside the default set', () => {
    expect(GUIDE_FAMILIES).toEqual(['trim', 'folds', 'safe', 'barcode', 'bleed']);
    expect(DEFAULT_GUIDE_FAMILIES).toEqual(['trim', 'folds', 'safe', 'barcode']);
    expect(Object.keys(GUIDE_COLOR).sort()).toEqual([...GUIDE_FAMILIES].sort());
    expect(new Set(Object.values(GUIDE_COLOR)).size).toBe(GUIDE_FAMILIES.length);
  });

  it('is the sheet\'s edge on a paperback wrap, 0.125 in outside the trim on KDP', () => {
    const { cover } = sheets('kdp-paperback-cream');
    expect(bleedOf(cover)).toEqual([edge(cover)]);
    const b = 0.125 * IN;
    expect(cover.trim).toEqual({ x: b, y: b, width: cover.width - 2 * b, height: cover.height - 2 * b });
    // With flaps, the wider sheet's.
    const flaps = sheets('perfect', { flaps: true }).cover;
    expect(bleedOf(flaps)).toEqual([edge(flaps)]);
    expect(flaps.width).toBeGreaterThan(sheets('perfect').cover.width);
  });

  it('is the end of the turn-in on a case', () => {
    const { cover, measures } = sheets('kdp-hardcover-cream');
    expect(cover.kind).toBe('case');
    expect(bleedOf(cover)).toEqual([edge(cover)]);
    expect(cover.trim.x).toBeCloseTo(measures.turnIn, 9);
    expect(cover.width - cover.trim.x - cover.trim.width).toBeCloseTo(measures.turnIn, 9);
    expect(cover.height - cover.trim.y - cover.trim.height).toBeCloseTo(measures.turnIn, 9);
  });

  it('is the sheet\'s edge on a jacket and on an endpaper', () => {
    const s = sheets('case-flat', { flaps: true });
    const jacket = s.jacket!;
    expect(jacket.kind).toBe('jacket');
    expect(bleedOf(jacket)).toEqual([edge(jacket)]);
    expect(jacket.trim.x).toBeCloseTo(s.measures.jacketBleed, 9);
    const endpaper = s.endpapers!.front;
    expect(bleedOf(endpaper)).toEqual([edge(endpaper)]);
  });

  it('is on a sheet bound on the right too, and not on one without bleed', () => {
    const rtl = versionSheets({ id: 'v', name: 'V', binding: 'kdp-paperback-cream' }, trim, [{ pages: 240, grammage: 90, bulk: 1.25 }], { rtl: true }) as VersionSheets;
    expect(bleedOf(rtl.cover)).toEqual([edge(rtl.cover)]);
    expect(bleedOf(promoSheet(trim, 'square', 5))).toEqual([]);
  });

  it('comes first, and only when it is asked for', () => {
    const s = sheets('kdp-paperback-cream');
    const built = { sheet: s.cover, barcodeBox: barcodeBoxRect(s.cover, s.profile.barcodeBox!)! };
    const plain = coverGuideShapes(built);
    const all = coverGuideShapes(built, GUIDE_FAMILIES);
    // No family named: what the function gave before there was a bleed
    // family, shape for shape.
    expect(plain.some((g) => g.family === 'bleed')).toBe(false);
    expect(plain).toEqual(coverGuideShapes(built, DEFAULT_GUIDE_FAMILIES));
    expect(plain.map((g) => g.family)).toEqual(['trim', 'folds', 'folds', 'safe', 'safe', 'safe', 'barcode']);
    expect(all).toEqual([edge(s.cover), ...plain]);
    expect(coverGuideShapes(built, ['bleed'])).toEqual([edge(s.cover)]);
    expect(coverGuideShapes(built, ['bleed', 'trim']).map((g) => g.family)).toEqual(['bleed', 'trim']);
    expect(coverGuideShapes(built, [])).toEqual([]);
  });
});

/** A canvas that writes down what is drawn on it. */
function recorder(): GuideCanvas & { calls: string[] } {
  const calls: string[] = [];
  const n = (v: number) => Math.round(v * 1000) / 1000;
  const g = {
    calls,
    lineWidth: 7,
    strokeStyle: 'was' as unknown,
    fillStyle: 'was' as unknown,
    beginPath: () => {},
    moveTo: (x: number, y: number) => void calls.push(`move ${n(x)} ${n(y)} ${String(g.strokeStyle)}`),
    lineTo: (x: number, y: number) => void calls.push(`line ${n(x)} ${n(y)}`),
    stroke: () => {},
    strokeRect: (x: number, y: number, w: number, h: number) => void calls.push(`rect ${n(x)} ${n(y)} ${n(w)} ${n(h)} ${String(g.strokeStyle)}`),
    fillRect: (x: number, y: number, w: number, h: number) => void calls.push(`fill ${n(x)} ${n(y)} ${n(w)} ${n(h)} ${String(g.fillStyle)}`),
    setLineDash: (segments: number[]) => void calls.push(`dash ${segments.length}`),
  };
  return g;
}

describe('painting the bleed guide (#1799)', () => {
  const s = sheets('kdp-paperback-cream');
  const built = { sheet: s.cover, barcodeBox: barcodeBoxRect(s.cover, s.profile.barcodeBox!)! };
  const k = 4;

  it('draws its line inside the sheet\'s edge, whole on a proof of the sheet', () => {
    const g = recorder();
    paintGuides(g, coverGuideShapes(built, ['bleed']), k);
    // k × 0.25 = 1 px wide, so half a pixel in from each edge.
    expect(g.calls).toEqual(['dash 0', `rect 0.5 0.5 ${Math.round((s.cover.width * k - 1) * 1000) / 1000} ${Math.round((s.cover.height * k - 1) * 1000) / 1000} ${GUIDE_COLOR.bleed}`, 'dash 0']);
    expect([g.lineWidth, g.strokeStyle, g.fillStyle]).toEqual([7, 'was', 'was']);
  });

  it('paints the other guides as it did, with or without the bleed before them', () => {
    const plain = recorder();
    paintGuides(plain, coverGuideShapes(built), k);
    const all = recorder();
    paintGuides(all, coverGuideShapes(built, GUIDE_FAMILIES), k);
    expect(plain.calls.some((c) => c.includes(GUIDE_COLOR.bleed))).toBe(false);
    // The first two calls of `all` are the bleed's dash and rectangle.
    expect(all.calls.slice(2)).toEqual(plain.calls);
    // The trim is stroked on its own line, not moved inwards.
    const b = 0.125 * IN * k;
    expect(plain.calls[1]).toBe(`rect ${Math.round(b * 1000) / 1000} ${Math.round(b * 1000) / 1000} ${Math.round(s.cover.trim.width * k * 1000) / 1000} ${Math.round(s.cover.trim.height * k * 1000) / 1000} ${GUIDE_COLOR.trim}`);
  });
});
