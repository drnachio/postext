import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { buildDocument, createMeasurementCache, type PostextConfig } from 'postext';
import { renderToPdf } from '../index.js';
import { PDFDocument } from 'pdf-lib';

const fontBytes = new Uint8Array(fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url)));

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

const pt = (value: number) => ({ value, unit: 'pt' as const });

describe('PDF mixed portrait and landscape composed page sizes (#2307)', () => {
  it('emits 400x600pt and 600x400pt MediaBoxes and TrimBoxes for portrait and landscape sheets', async () => {
    const cfg: PostextConfig = {
      locale: 'en',
      page: {
        sizePreset: 'custom',
        width: pt(600),
        height: pt(600),
        cutLines: { enabled: true, bleed: pt(9), markOffset: pt(6), markLength: pt(12) },
      },
      pageTemplates: [
        {
          id: 'portrait',
          page: { sizePreset: 'custom', width: pt(400), height: pt(600) },
          area: 'trim',
          header: false,
          footer: false,
          frames: [
            {
              name: 'a',
              width: pt(120),
              minHeight: pt(28),
              placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(30), y: pt(530) } },
            },
          ],
        },
        {
          id: 'landscape',
          page: { sizePreset: 'custom', width: pt(600), height: pt(400) },
          area: 'trim',
          header: false,
          footer: false,
          frames: [
            {
              name: 'a',
              width: pt(120),
              minHeight: pt(28),
              placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(440), y: pt(30) } },
            },
          ],
        },
      ],
    };

    const md = [
      '::::page{template="portrait"}',
      ':::frame{slot="a"}',
      'Portrait sheet',
      ':::',
      '::::',
      '',
      '::::page{template="landscape"}',
      ':::frame{slot="a"}',
      'Landscape sheet',
      ':::',
      '::::',
    ].join('\n');

    const doc = buildDocument({ markdown: md }, cfg, createMeasurementCache());
    const bytes = await renderToPdf(doc, { accessible: false, fontProvider: async () => fontBytes });
    const pdf = await PDFDocument.load(bytes);

    expect(pdf.getPageCount()).toBe(2);
    const p0 = pdf.getPage(0);
    const p1 = pdf.getPage(1);

    const trim0 = p0.getTrimBox();
    const trim1 = p1.getTrimBox();
    expect(trim0.width).toBeCloseTo(400, 1);
    expect(trim0.height).toBeCloseTo(600, 1);
    expect(trim1.width).toBeCloseTo(600, 1);
    expect(trim1.height).toBeCloseTo(400, 1);
  });
});
