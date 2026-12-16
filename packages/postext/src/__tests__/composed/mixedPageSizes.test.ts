import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { collectConfigWarnings } from '../../checks/configWarnings.js';
import { preflightDocument } from '../../checks/preflight.js';
import { renderToHtml } from '../../html-backend/html-backend.js';
import type { PostextConfig } from '../../types.js';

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

describe('per-template composed page trim dimensions (#2307)', () => {
  it('lays out portrait (400x600pt) and landscape (600x400pt) composed sheets with own bounds, no warnings, and preflight mixedPageSizes diagnostic', () => {
    const cfg: PostextConfig = {
      locale: 'en',
      page: { sizePreset: 'custom', width: pt(600), height: pt(600), dpi: 72 },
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
              width: pt(66),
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
              width: pt(66),
              minHeight: pt(28),
              placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(520), y: pt(30) } },
            },
          ],
        },
        {
          id: 'inherited-landscape',
          extends: 'landscape',
        },
      ],
    };

    expect(collectConfigWarnings(cfg)).toEqual([]);

    const md = [
      '::::page{template="portrait"}',
      ':::frame{slot="a"}',
      'Portrait text.',
      ':::',
      '::::',
      '',
      '::::page{template="landscape"}',
      ':::frame{slot="a"}',
      'Landscape text.',
      ':::',
      '::::',
      '',
      '::::page{template="inherited-landscape"}',
      ':::frame{slot="a"}',
      'Inherited landscape.',
      ':::',
      '::::',
    ].join('\n');

    const doc = buildDocument({ markdown: md }, cfg, createMeasurementCache());
    expect(doc.pages.length).toBe(3);

    // At 72 dpi, 1 pt === 1 px.
    expect(doc.pages[0]!.width).toBeCloseTo(400, 3);
    expect(doc.pages[0]!.height).toBeCloseTo(600, 3);
    expect(doc.pages[1]!.width).toBeCloseTo(600, 3);
    expect(doc.pages[1]!.height).toBeCloseTo(400, 3);
    expect(doc.pages[2]!.width).toBeCloseTo(600, 3);
    expect(doc.pages[2]!.height).toBeCloseTo(400, 3);

    // Frame placement stays inside each sheet's trim bounds.
    const f0 = doc.pages[0]!.composed!.frames[0]!;
    const f1 = doc.pages[1]!.composed!.frames[0]!;
    expect(f0.rect.x).toBeCloseTo(30, 2);
    expect(f0.rect.y).toBeCloseTo(530, 2);
    expect(f1.rect.x).toBeCloseTo(520, 2);
    expect(f1.rect.y).toBeCloseTo(30, 2);

    // HTML output reflects per-page width/height.
    const html = renderToHtml(doc);
    expect(html).toContain('width:400px;height:600px');
    expect(html).toContain('width:600px;height:400px');

    // Print preflight reports mixedPageSizes warning for uniform-trim print jobs.
    const issues = preflightDocument(doc);
    const mixed = issues.find((i) => i.kind === 'mixedPageSizes');
    expect(mixed).toBeDefined();
    expect(mixed!.severity).toBe('warning');
    expect(mixed!.pageIndex).toBe(1);
  });

  it('validates invalid page override keys and warns when page is set on a module template', () => {
    const warnings = collectConfigWarnings({
      pageTemplates: [
        {
          id: 'mod',
          role: 'module',
          page: { width: pt(300), height: pt(300) },
          frames: [{ name: 'a', width: pt(100), height: pt(50) }],
        },
        {
          id: 'bad',
          page: { sizePreset: 'bogus' as unknown as 'custom', width: pt(-10) },
          frames: [{ name: 'a', width: pt(100), height: pt(50) }],
        },
      ],
    });
    const paths = warnings.map((w) => w.path);
    expect(paths).toContain('/pageTemplates/0/page');
    expect(paths).toContain('/pageTemplates/1/page/sizePreset');
    expect(paths).toContain('/pageTemplates/1/page/width');
  });
});
