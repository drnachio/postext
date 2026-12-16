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

describe('PDF gradient shading for callouts and paths (#2293)', () => {
  it('emits PDF Axial and Radial /Shading resources and luminosity /SMask for alpha stops', async () => {
    const cfg: PostextConfig = {
      headings: { balancing: { enabled: false } },
      page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
      layout: { layoutType: 'single' },
      calloutStyles: [
        {
          id: 'fade',
          backgroundEnabled: true,
          borderRadius: mm(3),
          background: {
            kind: 'linear',
            angle: 90,
            stops: [
              { offset: 0, color: { hex: '#1e3a8a', model: 'hex' } },
              { offset: 0.5, color: { hex: '#3b82f680', model: 'hex' } },
              { offset: 1, color: { hex: '#93c5fd00', model: 'hex' } },
            ],
          },
          label: {
            joined: true,
            ownBackground: true,
            background: {
              kind: 'radial',
              center: [0.5, 0.5],
              radius: 0.5,
              stops: [
                { offset: 0, color: { hex: '#fef08a', model: 'hex' } },
                { offset: 1, color: { hex: '#f97316', model: 'hex' } },
              ],
            },
            color: { hex: '#111111', model: 'hex' },
          },
        },
      ],
    };

    const doc = buildDocument(
      { markdown: ':::callout{type="fade" label="Hi"}\nShaded box.\n:::\n' },
      cfg,
      createMeasurementCache(),
    );
    const bytes = await renderToPdf(doc, { accessible: false, fontProvider: async () => fontBytes });
    const pdf = await PDFDocument.load(bytes);
    const page = pdf.getPage(0);
    const resources = page.node.normalizedEntries().Resources;
    const shadings = resources.lookupMaybe(PDFName.of('Shading'), PDFDict);
    expect(shadings).toBeDefined();
    expect(shadings!.keys().length).toBeGreaterThanOrEqual(2);
    // Varying alpha stops created a luminosity SMask ExtGState.
    const extGState = resources.lookupMaybe(PDFName.of('ExtGState'), PDFDict);
    expect(extGState).toBeDefined();
    const hasSmask = extGState!.keys().some((k) => {
      const gs = extGState!.lookupMaybe(k, PDFDict);
      return gs?.has(PDFName.of('SMask'));
    });
    expect(hasSmask).toBe(true);
  });
});
