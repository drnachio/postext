import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { renderToHtml } from '../../html-backend/html-backend.js';
import { collectConfigWarnings } from '../../checks/configWarnings.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDesignPathGroupBlock } from '../../vdt.js';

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

describe('compact multi-path vector element kind: pathGroup (#2289)', () => {
  it('lays out a pathGroup into one VDT block and emits one <svg> with multiple <path>s and shared <defs>', () => {
    const cfg: PostextConfig = {
      headings: { balancing: { enabled: false } },
      page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
      pageTemplates: [
        {
          id: 'card',
          frames: [{ name: 'body', width: mm(118), height: mm(170), placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(15), y: mm(20) } } }],
          decoration: {
            elements: [
              {
                id: 'emblem',
                kind: 'pathGroup',
                placement: {
                  anchor: { to: 'page', edge: 'top-left' },
                  size: { width: mm(50), height: mm(50) },
                },
                viewBox: [100, 100],
                preserveAspectRatio: 'meet',
                paths: [
                  {
                    d: 'M 0 0 L 100 0 L 100 100 L 0 100 Z',
                    fill: {
                      kind: 'linear',
                      angle: 90,
                      stops: [
                        { offset: 0, color: { hex: '#1d4ed8', model: 'hex' } },
                        { offset: 1, color: { hex: '#60a5fa', model: 'hex' } },
                      ],
                    },
                  },
                  {
                    d: 'M 20 20 L 80 20 L 50 80 Z',
                    fill: { hex: '#facc15', model: 'hex' },
                    fillOpacity: 0.7,
                    blendMode: 'multiply',
                    stroke: { hex: '#854d0e', model: 'hex' },
                    width: { value: 1.5, unit: 'pt' },
                    cap: 'round',
                  },
                ],
              },
            ],
          },
        },
      ],
    };

    const doc = buildDocument(
      { markdown: '::::page{template="card"}\n:::frame{#body}\nHello.\n:::\n::::\n' },
      cfg,
      createMeasurementCache(),
    );

    const decoBlocks = doc.pages[0]!.composed?.decoration?.blocks ?? [];
    const group = decoBlocks.find((b): b is VDTDesignPathGroupBlock => b.kind === 'pathGroup');
    expect(group).toBeDefined();
    expect(group!.items.length).toBe(2);
    expect(group!.items[0]!.fillGradient?.kind).toBe('linear');
    expect(group!.items[1]!.blendMode).toBe('multiply');
    expect(group!.items[1]!.fillOpacity).toBe(0.7);

    const html = renderToHtml(doc);
    // Exactly one <svg> emitted for the pathGroup, containing both <path> elements and <defs>.
    const svgMatches = html.match(/<svg\b/g) ?? [];
    expect(svgMatches.length).toBe(1);
    const pathMatches = html.match(/<path\b/g) ?? [];
    expect(pathMatches.length).toBe(2);
    expect(html).toContain('<linearGradient id="pt-g-');
    expect(html).toContain('mix-blend-mode:multiply');
  });

  it('validates pathGroup item keys, path data, opacity and blendMode', () => {
    const warnings = collectConfigWarnings({
      pageTemplates: [
        {
          id: 't',
          frames: [{ name: 'f', width: mm(100), height: mm(100), placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(10), y: mm(10) } } }],
          decoration: {
            elements: [
              {
                id: 'g',
                kind: 'pathGroup',
                placement: { anchor: { to: 'page', edge: 'top-left' }, size: { width: mm(20), height: mm(20) } },
                paths: [
                  {
                    d: 'INVALID',
                    opacity: 2,
                    blendMode: 'scrn' as unknown as 'screen',
                  },
                ],
              },
            ],
          },
        },
      ],
    });
    const paths = warnings.map((w) => w.path);
    expect(paths).toContain('pageTemplates[0].decoration.elements[0].paths[0].d');
    expect(paths).toContain('pageTemplates[0].decoration.elements[0].paths[0].opacity');
    expect(paths).toContain('pageTemplates[0].decoration.elements[0].paths[0].blendMode');
  });
});
