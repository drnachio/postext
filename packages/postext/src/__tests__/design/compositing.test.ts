import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { renderToHtml } from '../../html-backend/html-backend.js';
import { collectConfigWarnings } from '../../checks/configWarnings.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDesignBoxBlock, VDTDesignPathBlock, VDTDesignImageBlock } from '../../vdt.js';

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

describe('compositing in template decoration (#2288)', () => {
  it('resolves opacity, blendMode, rotate, clip, gradient mask, path paint attrs and image crop across VDT and HTML', () => {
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
                id: 'glow',
                kind: 'box',
                placement: {
                  anchor: { to: 'page', edge: 'top-left' },
                  size: { width: mm(50), height: mm(30) },
                },
                style: { backgroundColor: { hex: '#3b82f6', model: 'hex' } },
                opacity: 0.65,
                blendMode: 'multiply',
                rotate: 15,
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
                id: 'ribbon',
                kind: 'path',
                placement: {
                  anchor: { to: 'page', edge: 'bottom-left' },
                  size: { width: mm(60), height: mm(20) },
                },
                d: 'M 0 10 L 100 10 L 100 20 L 0 20 Z M 20 12 L 80 12 L 80 18 L 20 18 Z',
                viewBox: [100, 20],
                fill: { hex: '#10b981', model: 'hex' },
                fillOpacity: 0.4,
                fillRule: 'evenodd',
                stroke: { hex: '#065f46', model: 'hex' },
                strokeOpacity: 0.8,
                width: { value: 2, unit: 'pt' },
                cap: 'round',
                join: 'bevel',
                opacity: 0.9,
              },
              {
                id: 'bg-photo',
                kind: 'image',
                resourceId: 'hero',
                fit: 'contain',
                placement: {
                  anchor: { to: 'page', edge: 'top-right' },
                  size: { width: mm(40), height: mm(40) },
                },
                crop: { x: 0.2, y: 0.1, width: 0.5, height: 0.5 },
                opacity: 0.8,
                blendMode: 'screen',
              },
            ],
          },
        },
      ],
    };

    const doc = buildDocument(
      {
        markdown: '::::page{template="poster"}\n:::frame{#body}\nHello world.\n:::\n::::\n',
        resources: [
          {
            id: 'hero',
            kind: 'bitmap',
            typeId: 'figure',
            createdAt: 0,
            updatedAt: 0,
            bitmap: {
              fileId: 'hero.png',
              format: 'png',
              width: 800,
              height: 600,
            },
            crop: { x: 0.1, y: 0.2, width: 0.8, height: 0.6 },
          },
        ],
      },
      cfg,
      createMeasurementCache(),
    );

    const decoBlocks = doc.pages[0]!.composed?.decoration?.blocks ?? [];
    const box = decoBlocks.find((b): b is VDTDesignBoxBlock => b.kind === 'box');
    const path = decoBlocks.find((b): b is VDTDesignPathBlock => b.kind === 'path');
    const img = decoBlocks.find((b): b is VDTDesignImageBlock => b.kind === 'image');

    expect(box?.compositing?.opacity).toBe(0.65);
    expect(box?.compositing?.blendMode).toBe('multiply');
    expect(box?.compositing?.rotateDeg).toBe(15);
    expect(box?.compositing?.clipPath?.subpaths.length).toBe(1);
    expect(box?.compositing?.maskGradient?.kind).toBe('linear');

    expect(path?.fillOpacity).toBe(0.4);
    expect(path?.fillRule).toBe('evenodd');
    expect(path?.stroke?.opacity).toBe(0.8);
    expect(path?.stroke?.cap).toBe('round');
    expect(path?.stroke?.join).toBe('bevel');
    expect(path?.compositing?.opacity).toBe(0.9);

    // Element-level crop composed inside resource-level crop:
    // x = 0.1 + 0.2 * 0.8 = 0.26, y = 0.2 + 0.1 * 0.6 = 0.26, w = 0.4, h = 0.3
    expect(img?.crop?.x).toBeCloseTo(0.26, 5);
    expect(img?.crop?.y).toBeCloseTo(0.26, 5);
    expect(img?.crop?.width).toBeCloseTo(0.4, 5);
    expect(img?.crop?.height).toBeCloseTo(0.3, 5);
    expect(img?.compositing?.blendMode).toBe('screen');

    const html = renderToHtml(doc);
    expect(html).toContain('opacity:0.65');
    expect(html).toContain('mix-blend-mode:multiply');
    expect(html).toContain('rotate(15deg)');
    expect(html).toContain('clip-path:path(');
    expect(html).toContain('mask-image:linear-gradient(');
    expect(html).toContain('fill-opacity="0.4"');
    expect(html).toContain('stroke-opacity="0.8"');
    expect(html).toContain('fill-rule="evenodd"');
    expect(html).toContain('stroke-linecap="round"');
    expect(html).toContain('stroke-linejoin="bevel"');
  });

  it('warns on invalid blendMode, out-of-range opacity, and bad clip path', () => {
    const warnings = collectConfigWarnings({
      pageTemplates: [
        {
          id: 't',
          frames: [{ name: 'f', width: mm(100), height: mm(100), placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(10), y: mm(10) } } }],
          decoration: {
            elements: [
              {
                id: 'bad',
                kind: 'path',
                placement: { anchor: { to: 'page', edge: 'top-left' }, size: { width: mm(10), height: mm(10) } },
                d: 'M 0 0 L 10 10',
                opacity: 1.5,
                blendMode: 'multply' as unknown as 'multiply',
                fillOpacity: -0.2,
                clip: { kind: 'path', d: 'NOT A PATH' },
              },
            ],
          },
        },
      ],
    });
    const paths = warnings.map((w) => w.path);
    expect(paths).toContain('pageTemplates[0].decoration.elements[0].opacity');
    expect(paths).toContain('pageTemplates[0].decoration.elements[0].blendMode');
    expect(paths).toContain('pageTemplates[0].decoration.elements[0].fillOpacity');
    expect(paths).toContain('pageTemplates[0].decoration.elements[0].clip.d');
  });
});
