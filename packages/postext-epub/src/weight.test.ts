import { describe, expect, it } from 'vitest';
import { renderToEpub, readEpub, zipEntries, type EpubImageEncoder, type EpubWarning, type EpubWeightReport } from './index.js';
import { LORA, PNG, sampleBook } from './__tests__/sampleBook.js';

const MODIFIED = new Date('2026-01-01T00:00:00Z');
const metadata = { title: 'Sample book', creators: ['Ada Lovelace'], language: 'en-US', modified: MODIFIED };
const fonts = [{ family: 'Lora', weight: 400, style: 'normal' as const, bytes: LORA, format: 'ttf' as const }];

/** A "photo" of `n` bytes with a JPEG signature. */
const jpeg = (n: number): Uint8Array => {
  const b = new Uint8Array(n);
  b.set([0xff, 0xd8, 0xff, 0xe0]);
  return b;
};
const webp = (n: number): Uint8Array => {
  const b = new Uint8Array(n);
  b.set([...'RIFF'].map((c) => c.charCodeAt(0)));
  b.set([...'WEBP'].map((c) => c.charCodeAt(0)), 8);
  return b;
};

/** An encoder that answers a JPEG of `size` bytes and records what it was asked. */
function fakeEncoder(size: number, asked: Parameters<EpubImageEncoder>[1][]): EpubImageEncoder {
  return async (_picture, request) => {
    asked.push(request);
    return request.to === 'image/png' ? { bytes: PNG, mediaType: 'image/png' } : { bytes: jpeg(size), mediaType: 'image/jpeg' };
  };
}

async function write(picture: Uint8Array, options: Partial<Parameters<typeof renderToEpub>[1]> = {}) {
  const warnings: EpubWarning[] = [];
  let report: EpubWeightReport | undefined;
  const bytes = await renderToEpub(sampleBook(), {
    layout: 'reflowable',
    metadata,
    fonts,
    resourceBytes: (fileId) => fileId === 'f1.png' ? { bytes: picture, mediaType: 'image/png' } : undefined,
    onWarning: (w) => warnings.push(w),
    onReport: (r) => { report = r; },
    ...options,
  });
  return { bytes, warnings, report: report! };
}

describe('EPUB weight (#1882)', () => {
  it('reports every file by stored size, the heaviest first', async () => {
    const { bytes, report } = await write(jpeg(300_000));
    expect(report.totalBytes).toBe(bytes.length);
    expect(report.fileCount).toBe(zipEntries(bytes).length);
    expect(report.heaviest[0]!.path).toMatch(/^OEBPS\/images\/.+\.jpg$/);
    expect(report.heaviest[0]!.kind).toBe('image');
    for (let i = 1; i < report.heaviest.length; i++) expect(report.heaviest[i - 1]!.bytes).toBeGreaterThanOrEqual(report.heaviest[i]!.bytes);
    expect(report.byKind.image).toBeGreaterThan(299_000);
    expect(report.byKind.font).toBeGreaterThan(0);
    expect(report.images.changed).toBe(0);
  });

  it('estimates the Amazon.com delivery fee and royalties', async () => {
    const { report } = await write(jpeg(4 * 1024 * 1024));
    const d = report.delivery;
    expect(d.marketplace).toBe('com');
    expect(d.currency).toBe('USD');
    expect(d.megabytes).toBeGreaterThan(4);
    expect(d.fee).toBeCloseTo(Math.round(d.megabytes * 0.15 * 100) / 100, 2);
    const row = d.rows.find((r) => r.listPrice === 4.99)!;
    expect(row.royaltyWithoutFee).toBeCloseTo(3.49, 2);
    expect(row.royalty).toBeCloseTo(Math.round(0.7 * (4.99 - d.fee) * 100) / 100, 2);
  });

  it('takes the store and prices from the book settings', async () => {
    const docs = sampleBook();
    for (const doc of docs) doc.config.epubGeneration = { images: { optimize: false, maxLongSide: 2048, quality: 82, convertWebp: false }, delivery: { report: true, marketplace: 'co.uk', royaltyRate: 0.7, vatRate: 0.2, listPrices: [6], warnAboveMb: 0, heaviest: 3 } };
    let report: EpubWeightReport | undefined;
    await renderToEpub(docs, { layout: 'fixed', metadata, fonts, onReport: (r) => { report = r; } });
    expect(report!.delivery.currency).toBe('GBP');
    expect(report!.delivery.ratePerMb).toBe(0.1);
    expect(report!.heaviest).toHaveLength(3);
    // 6 including 20 % VAT is 5 before it.
    expect(report!.delivery.rows[0]!.royaltyWithoutFee).toBeCloseTo(3.5, 2);
  });

  it('warns above the weight limit', async () => {
    const { warnings } = await write(jpeg(2 * 1024 * 1024), { delivery: { warnAboveMb: 1 } });
    expect(warnings.some((w) => w.kind === 'epubWeight' && w.limit === 1)).toBe(true);
  });
});

describe('EPUB pictures made lighter (#1882)', () => {
  it('leaves pictures alone unless asked', async () => {
    const asked: Parameters<EpubImageEncoder>[1][] = [];
    const { report } = await write(jpeg(500_000), { imageEncoder: fakeEncoder(1000, asked) });
    expect(asked).toHaveLength(0);
    expect(report.images.changed).toBe(0);
  });

  it('re-encodes a picture that comes out lighter, with the limits asked', async () => {
    const asked: Parameters<EpubImageEncoder>[1][] = [];
    const { bytes, report } = await write(jpeg(500_000), { images: { optimize: true, maxLongSide: 1600, quality: 70 }, imageEncoder: fakeEncoder(40_000, asked) });
    expect(asked).toEqual([{ maxLongSide: 1600, quality: 70, to: 'image/jpeg' }]);
    expect(report.images).toMatchObject({ changed: 1, converted: 0, savedBytes: 460_000 });
    const image = [...readEpub(bytes).files].find(([path]) => path.includes('/images/'));
    expect(image?.[1].length).toBe(40_000);
  });

  it('keeps the original when the new bytes weigh more', async () => {
    const { report } = await write(jpeg(1000), { images: { optimize: true }, imageEncoder: fakeEncoder(5000, []) });
    expect(report.images.changed).toBe(0);
  });

  it('writes WebP as JPEG when asked, even without optimising', async () => {
    const asked: Parameters<EpubImageEncoder>[1][] = [];
    const { bytes, report } = await write(webp(10_000), { images: { convertWebp: true }, imageEncoder: fakeEncoder(20_000, asked) });
    expect(asked).toEqual([{ maxLongSide: 0, quality: 82, to: 'auto' }]);
    expect(report.images).toMatchObject({ changed: 1, converted: 1 });
    const opf = [...readEpub(bytes).files].find(([path]) => path.endsWith('.opf'))!;
    const text = new TextDecoder().decode(opf[1]);
    expect(text).not.toContain('image/webp');
    expect(text).toMatch(/href="images\/[^"]+\.jpg" media-type="image\/jpeg"/);
  });

  it('never shrinks the cover below 2560 px', async () => {
    const asked: Parameters<EpubImageEncoder>[1][] = [];
    await write(PNG, { images: { optimize: true, maxLongSide: 1200 }, imageEncoder: fakeEncoder(10, asked), cover: { bytes: jpeg(900_000), mediaType: 'image/jpeg' } });
    expect(asked.map((r) => r.maxLongSide)).toContain(2560);
  });

  it('warns when there is no encoder to make them lighter', async () => {
    const { warnings } = await write(jpeg(1000), { images: { optimize: true } });
    expect(warnings.some((w) => w.kind === 'imagesNotOptimized')).toBe(true);
  });
});
