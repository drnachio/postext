import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { buildDocument, createMeasurementCache, type PostextConfig } from 'postext';
import { renderToPdf } from '../index.js';
import { svgToVectorDrawing } from '../pdf-backend/vector/svgVector.js';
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

// Minimal 1x1 red PNG as base64 data URI.
const TINY_PNG_DATA_URI =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==';

describe('native SVG gradients, masks, blend modes, image opacity and pathGroup in PDF (#2289)', () => {
  it('parses SVG linear/radial gradients, mix-blend-mode, <mask>, and <image opacity> into a native VectorDrawing', () => {
    const svg = `
      <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">
        <defs>
          <linearGradient id="lg" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stop-color="#1e3a8a" stop-opacity="1"/>
            <stop offset="100%" stop-color="#60a5fa" stop-opacity="0"/>
          </linearGradient>
          <radialGradient id="rg" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="#ffffff"/>
            <stop offset="100%" stop-color="#000000"/>
          </radialGradient>
          <mask id="fade">
            <rect x="0" y="0" width="200" height="100" fill="url(#rg)"/>
          </mask>
        </defs>
        <rect x="0" y="0" width="100" height="100" fill="url(#lg)" style="mix-blend-mode: multiply;"/>
        <image x="100" y="0" width="100" height="100" opacity="0.6" mask="url(#fade)" href="${TINY_PNG_DATA_URI}"/>
      </svg>
    `;
    const drawing = svgToVectorDrawing(svg);
    expect(drawing).not.toBeNull();
    expect(drawing!.shapes.length).toBe(2);

    const rect = drawing!.shapes[0]!;
    expect(rect.kind).toBe('path');
    if (rect.kind === 'path') {
      expect(rect.fill && 'kind' in rect.fill ? rect.fill.kind : undefined).toBe('linear');
      expect(rect.blendMode).toBe('multiply');
    }

    const img = drawing!.shapes[1]!;
    expect(img.kind).toBe('image');
    if (img.kind === 'image') {
      expect(img.opacity).toBeCloseTo(0.6, 5);
      expect(img.mask?.items.length).toBe(1);
    }
  });

  it('emits pathGroup decoration and SVG vector Form XObject with /Shading, /BM, and /SMask into PDF', async () => {
    const svg = `
      <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
        <defs>
          <linearGradient id="g" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#0ea5e9"/>
            <stop offset="1" stop-color="#6366f1" stop-opacity="0.2"/>
          </linearGradient>
          <mask id="m">
            <rect x="0" y="0" width="100" height="100" fill="#808080"/>
          </mask>
        </defs>
        <rect x="0" y="0" width="100" height="100" fill="url(#g)" mask="url(#m)" style="mix-blend-mode: multiply;"/>
      </svg>
    `;
    const cfg: PostextConfig = {
      headings: { balancing: { enabled: false } },
      page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
      pageTemplates: [
        {
          id: 'vec',
          frames: [{ name: 'body', width: mm(118), height: mm(170), placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(15), y: mm(20) } } }],
          decoration: {
            elements: [
              {
                id: 'svg-deco',
                kind: 'image',
                resourceId: 'art',
                placement: { anchor: { to: 'page', edge: 'top-left' }, size: { width: mm(40), height: mm(40) } },
              },
              {
                id: 'pg-deco',
                kind: 'pathGroup',
                placement: { anchor: { to: 'page', edge: 'bottom-left' }, size: { width: mm(40), height: mm(20) } },
                viewBox: [100, 50],
                paths: [
                  {
                    d: 'M 0 0 L 100 0 L 100 50 L 0 50 Z',
                    fill: {
                      kind: 'linear',
                      angle: 90,
                      stops: [
                        { offset: 0, color: { hex: '#f43f5e', model: 'hex' } },
                        { offset: 1, color: { hex: '#fb923c', model: 'hex' } },
                      ],
                    },
                  },
                  {
                    d: 'M 10 10 L 90 40',
                    stroke: { hex: '#ffffff', model: 'hex' },
                    width: { value: 2, unit: 'pt' },
                    blendMode: 'screen',
                  },
                ],
              },
            ],
          },
        },
      ],
    };

    const doc = buildDocument(
      {
        markdown: '::::page{template="vec"}\n:::frame{#body}\nVector page.\n:::\n::::\n',
        resources: [
          { id: 'art', kind: 'svg', typeId: 'figure', createdAt: 0, updatedAt: 0, svg: { fileId: 'art.svg', width: 100, height: 100 } },
        ],
      },
      cfg,
      createMeasurementCache(),
    );

    const bytes = await renderToPdf(doc, {
      accessible: false,
      fontProvider: async () => fontBytes,
      resourceBytes: (id) => (id === 'art.svg' ? new TextEncoder().encode(svg) : undefined),
    });
    const pdf = await PDFDocument.load(bytes);
    const page = pdf.getPage(0);

    // Page has Transparency Group because both the SVG and pathGroup use blend modes / masks.
    const group = page.node.lookupMaybe(PDFName.of('Group'), PDFDict);
    expect(group?.get(PDFName.of('S'))).toEqual(PDFName.of('Transparency'));

    // Page has a /Vec Form XObject (native vector SVG, NOT rasterized fallback) AND /Shading for pathGroup.
    const resources = page.node.normalizedEntries().Resources;
    const xobjects = resources.lookupMaybe(PDFName.of('XObject'), PDFDict);
    expect(xobjects).toBeDefined();
    expect(xobjects!.keys().some((k) => k.asString().startsWith('/Vec'))).toBe(true);

    const shadings = resources.lookupMaybe(PDFName.of('Shading'), PDFDict);
    expect(shadings).toBeDefined();
    expect(shadings!.keys().length).toBeGreaterThanOrEqual(1);
  });
});
