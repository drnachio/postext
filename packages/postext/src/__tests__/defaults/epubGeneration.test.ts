import { describe, expect, it } from 'vitest';
import {
  buildDocument,
  estimateEpubDelivery,
  KDP_DELIVERY_RATES,
  resolveEpubGenerationConfig,
  stripConfigDefaults,
  stripEpubGenerationDefaults,
} from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';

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

describe('epubGeneration (#1882)', () => {
  it('fills the defaults and clamps what is out of range', () => {
    const r = resolveEpubGenerationConfig({ images: { quality: 400, maxLongSide: -3 }, delivery: { royaltyRate: 2, listPrices: [] } });
    expect(r.images).toEqual({ optimize: false, maxLongSide: 0, quality: 100, convertWebp: false });
    expect(r.delivery).toMatchObject({ report: true, marketplace: 'com', royaltyRate: 1, listPrices: [2.99, 4.99, 9.99, 12.99], heaviest: 10 });
    expect(resolveEpubGenerationConfig({ delivery: { marketplace: 'nowhere' as 'com' } }).delivery.marketplace).toBe('com');
  });

  it('strips what restates a default, and the whole key when nothing is left', () => {
    expect(stripEpubGenerationDefaults({ images: { optimize: false, quality: 82 }, delivery: { marketplace: 'com', listPrices: [2.99, 4.99, 9.99, 12.99] } })).toBeUndefined();
    expect(stripEpubGenerationDefaults({ images: { optimize: true, quality: 82 }, delivery: { marketplace: 'de' } }))
      .toEqual({ images: { optimize: true }, delivery: { marketplace: 'de' } });
    expect(stripConfigDefaults({ epubGeneration: { images: { convertWebp: false } } }).epubGeneration).toBeUndefined();
    expect(stripConfigDefaults({ epubGeneration: { images: { convertWebp: true } } }).epubGeneration).toEqual({ images: { convertWebp: true } });
  });

  it('carries the resolved settings in the document', () => {
    const doc = buildDocument({ markdown: 'Hello' }, { epubGeneration: { delivery: { marketplace: 'co.jp' } } }, createMeasurementCache());
    expect(doc.config.epubGeneration?.delivery.marketplace).toBe('co.jp');
    expect(buildDocument({ markdown: 'Hello' }, {}, createMeasurementCache()).config.epubGeneration).toBeUndefined();
  });

  it('charges KDP rates per MB, rounded up to the kilobyte, with a minimum', () => {
    const fourMb = estimateEpubDelivery(4 * 1024 * 1024);
    expect(fourMb).toMatchObject({ currency: 'USD', ratePerMb: 0.15, megabytes: 4, fee: 0.6 });
    // 70 % of (2.99 − 0.60).
    expect(fourMb.rows[0]).toEqual({ listPrice: 2.99, royalty: 1.67, royaltyWithoutFee: 2.09 });
    expect(estimateEpubDelivery(1).fee).toBe(0.01);
    expect(estimateEpubDelivery(1025).megabytes).toBe(2 / 1024);
    expect(estimateEpubDelivery(2 * 1024 * 1024, { marketplace: 'co.uk' })).toMatchObject({ currency: 'GBP', fee: 0.2 });
    expect(estimateEpubDelivery(2 * 1024 * 1024, { ratePerMb: 0.5 }).fee).toBe(1);
    // amazon.co.jp charges no delivery from 10 MB.
    expect(estimateEpubDelivery(11 * 1024 * 1024, { marketplace: 'co.jp' }).fee).toBe(0);
    expect(Object.keys(KDP_DELIVERY_RATES)).toHaveLength(13);
  });
});
