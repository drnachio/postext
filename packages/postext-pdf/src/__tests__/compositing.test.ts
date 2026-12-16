import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { buildDocument, createMeasurementCache, type PostextConfig } from 'postext';
import { renderToPdf } from '../index.js';
import { PDFDocument, PDFDict, PDFName } from 'pdf-lib';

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

const mm = (value: number) => ({ value, unit: 'mm' as const });

describe('PDF compositing for template decoration (#2288)', () => {
  it('emits page transparency /Group, /BM blend mode, /SMask gradient mask and fill/stroke alpha', async () => {
    const cfg: PostextConfig = {
      headings: { balancing: { enabled: false } },
      page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
      pageTemplates: [
        {
          id: 'poster',
          frames: [{ name: 'body', width: mm(118), height: mm(170), placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(15), y: mm(20) } } }],
          decoration: {
            elements: [
              {
                id: 'blend-box',
                kind: 'box',
                placement: {
                  anchor: { to: 'page', edge: 'top-left' },
                  size: { width: mm(50), height: mm(30) },
                },
                style: { backgroundColor: { hex: '#3b82f6', model: 'hex' } },
                opacity: 0.5,
                blendMode: 'multiply',
                rotate: 20,
                clip: { kind: 'path', d: 'M 0 0 L 100 0 L 80 100 L 0 100 Z', viewBox: [100, 100] },
                mask: {
                  kind: 'gradient',
                  gradient: {
                    kind: 'linear',
                    angle: 90,
                    stops: [
                      { offset: 0, color: { hex: '#000000', model: 'hex' } },
                      { offset: 1, color: { hex: '#00000000', model: 'hex' } },
                    ],
                  },
                },
              },
              {
                id: 'path-alpha',
                kind: 'path',
                placement: {
                  anchor: { to: 'page', edge: 'bottom-left' },
                  size: { width: mm(40), height: mm(20) },
                },
                d: 'M 0 0 L 100 0 L 100 50 L 0 50 Z',
                viewBox: [100, 50],
                fill: { hex: '#10b981', model: 'hex' },
                fillOpacity: 0.35,
                stroke: { hex: '#065f46', model: 'hex' },
                strokeOpacity: 0.75,
                width: { value: 2, unit: 'pt' },
                cap: 'round',
                join: 'bevel',
              },
            ],
          },
        },
      ],
    };

    const doc = buildDocument(
      { markdown: '::::page{template="poster"}\n:::frame{#body}\nHello.\n:::\n::::\n' },
      cfg,
      createMeasurementCache(),
    );
    const bytes = await renderToPdf(doc, { accessible: false, fontProvider: async () => fontBytes });
    const pdf = await PDFDocument.load(bytes);
    const page = pdf.getPage(0);

    // Page transparency group is set whenever non-normal blend modes or SMasks are emitted.
    const group = page.node.lookupMaybe(PDFName.of('Group'), PDFDict);
    expect(group).toBeDefined();
    expect(group!.get(PDFName.of('S'))).toEqual(PDFName.of('Transparency'));

    const resources = page.node.normalizedEntries().Resources;
    const extGState = resources.lookupMaybe(PDFName.of('ExtGState'), PDFDict);
    expect(extGState).toBeDefined();

    let hasMultiply = false;
    let hasSmask = false;
    for (const k of extGState!.keys()) {
      const gs = extGState!.lookupMaybe(k, PDFDict);
      if (!gs) continue;
      if (gs.get(PDFName.of('BM'))?.toString() === '/Multiply') hasMultiply = true;
      if (gs.has(PDFName.of('SMask'))) hasSmask = true;
    }
    expect(hasMultiply).toBe(true);
    expect(hasSmask).toBe(true);
  });
});
