import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/build.js';
import { createMeasurementCache } from '../../../measure/index.js';
import { renderToHtml } from '../../../index.js';
import type { PageTemplate } from '../../../composed/types.js';
import type { PostextConfig } from '../../../index.js';

// #2245: for RTL (mirrored) and vertical composed pages, layer-0 template
// decoration (page grounds, title tabs) must be emitted before `.pt-flow`
// so it paints underneath frames rather than covering them.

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
const pt = (value: number) => ({ value, unit: 'pt' as const });

const TEMPLATE: PageTemplate = {
  id: 'sheet',
  frames: [
    { name: 'body', flow: true, width: mm(140), placement: { anchor: { to: 'container', edge: 'top-left' } } },
  ],
  decoration: {
    elements: [
      {
        kind: 'box',
        id: 'ground',
        placement: { anchor: { to: 'bleed', edge: 'top-left' }, size: { width: 'fill', height: 'fill' } },
        style: { backgroundColor: { hex: '#d3e8f6', model: 'hex' } },
      } as never,
    ],
  },
};

function renderFlowHtml(overrides: Partial<PostextConfig>): string {
  const config: PostextConfig = {
    page: { width: mm(210), height: mm(280), dpi: 150, margins: { top: mm(18), bottom: mm(18), left: mm(14), right: mm(12) } } as never,
    bodyText: { fontSize: pt(12), lineHeight: pt(18), firstLineIndent: pt(0) } as never,
    pageTemplates: [TEMPLATE],
    ...overrides,
  };
  const doc = buildDocument(
    { markdown: '::::page{template="sheet"}\n\nHello composed page.\n\n::::' },
    config,
    createMeasurementCache(),
  );
  return renderToHtml(doc, { mode: 'single' });
}

describe('HTML paint order of composed-page decoration under .pt-flow (#2245)', () => {
  it('paints decorationUnder before .pt-flow-mirrored in RTL (Arabic)', () => {
    const html = renderFlowHtml({ locale: 'ar' });
    const groundIdx = html.indexOf('#d3e8f6');
    const flowIdx = html.indexOf('class="pt-flow pt-flow-mirrored"');
    expect(groundIdx).toBeGreaterThan(-1);
    expect(flowIdx).toBeGreaterThan(-1);
    expect(groundIdx).toBeLessThan(flowIdx);
  });

  it('paints decorationUnder before .pt-flow in vertical-rl (CJK)', () => {
    const html = renderFlowHtml({ locale: 'ja', layout: { layoutType: 'single', writingMode: 'vertical-rl' } as never });
    const groundIdx = html.indexOf('#d3e8f6');
    const flowIdx = html.indexOf('class="pt-flow"');
    expect(groundIdx).toBeGreaterThan(-1);
    expect(flowIdx).toBeGreaterThan(-1);
    expect(groundIdx).toBeLessThan(flowIdx);
  });
});
