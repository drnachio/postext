import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { renderToHtml } from '../../html-backend/html-backend.js';
import { resolveGradientFill, gradientCss, gradientSvgDef, linearEndpointsFromAngle } from '../../design/gradient.js';
import { drawBoxBackground, renderPathBlock } from '../../canvas-backend/headerFooter.js';
import { stripCalloutStylesDefaults } from '../../defaults/boxes/calloutStyles.js';
import type { PostextConfig, LinearGradientFill, RadialGradientFill } from '../../types.js';
import type { VDTDesignBoxBlock, VDTDesignPathBlock } from '../../vdt.js';

class StubCtx {
  font = '';
  fillStyle: unknown = '';
  strokeStyle: unknown = '';
  lineWidth = 1;
  lineCap = 'butt';
  lineJoin = 'miter';
  gradients: Array<{ kind: string; args: number[]; stops: Array<[number, string]> }> = [];
  fills = 0;
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
  save() {}
  restore() {}
  beginPath() {}
  closePath() {}
  moveTo() {}
  lineTo() {}
  arcTo() {}
  bezierCurveTo() {}
  quadraticCurveTo() {}
  rect() {}
  clip() {}
  fill() { this.fills++; }
  fillRect() { this.fills++; }
  stroke() {}
  strokeRect() {}
  setLineDash() {}
  createLinearGradient(x0: number, y0: number, x1: number, y1: number) {
    const g = { kind: 'linear', args: [x0, y0, x1, y1], stops: [] as Array<[number, string]>, addColorStop(o: number, c: string) { g.stops.push([o, c]); } };
    this.gradients.push(g);
    return g;
  }
  createRadialGradient(x0: number, y0: number, r0: number, x1: number, y1: number, r1: number) {
    const g = { kind: 'radial', args: [x0, y0, r0, x1, y1, r1], stops: [] as Array<[number, string]>, addColorStop(o: number, c: string) { g.stops.push([o, c]); } };
    this.gradients.push(g);
    return g;
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });

const linearGrad: LinearGradientFill = {
  kind: 'linear',
  angle: 90,
  stops: [
    { offset: 0, color: { hex: '#1e3a8a', model: 'hex' } },
    { offset: 0.5, color: { hex: '#3b82f6', model: 'hex' } },
    { offset: 1, color: { hex: '#93c5fd00', model: 'hex' } },
  ],
};

const radialGrad: RadialGradientFill = {
  kind: 'radial',
  center: [0.3, 0.4],
  radius: 0.6,
  stops: [
    { offset: 0, color: { hex: '#fef08a', model: 'hex' } },
    { offset: 1, color: { hex: '#f97316', model: 'hex' } },
  ],
};

describe('gradient fills for callouts, label tabs and decoration (#2293)', () => {
  it('computes CSS-matching linear endpoints and formats CSS and SVG defs', () => {
    const ep90 = linearEndpointsFromAngle(90);
    expect(ep90.x0).toBeCloseTo(0, 5);
    expect(ep90.y0).toBeCloseTo(0.5, 5);
    expect(ep90.x1).toBeCloseTo(1, 5);
    expect(ep90.y1).toBeCloseTo(0.5, 5);

    const lin = resolveGradientFill(linearGrad)!;
    expect(gradientCss(lin)).toContain('linear-gradient(90deg, #1e3a8a 0%, #3b82f6 50%, #93c5fd00 100%)');
    const svg = gradientSvgDef(lin, 'g1');
    expect(svg).toContain('<linearGradient id="g1"');
    expect(svg).toContain('stop-color="#93c5fd" stop-opacity="0"');

    const rad = resolveGradientFill(radialGrad)!;
    expect(gradientCss(rad)).toContain('radial-gradient(circle at 30% 40%, #fef08a 0%, #f97316 100%)');
    expect(gradientSvgDef(rad, 'g2')).toContain('<radialGradient id="g2" cx="0.3" cy="0.4"');
  });

  it('renders gradient callout backgrounds, label tabs and joined tabs across VDT, HTML and Canvas', () => {
    const cfg: PostextConfig = {
      headings: { balancing: { enabled: false } },
      page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
      layout: { layoutType: 'single' },
      colorPalette: [{ id: 'brand', name: 'Brand', value: { hex: '#cc0044', model: 'hex' } }],
      calloutStyles: [
        {
          id: 'banner',
          backgroundEnabled: true,
          background: {
            kind: 'linear',
            angle: 135,
            stops: [
              { offset: 0, color: { hex: '#000000', model: 'hex', paletteId: 'brand' } },
              { offset: 1, color: { hex: '#ffffff', model: 'hex' } },
            ],
          },
          label: {
            background: radialGrad,
            color: { hex: '#111111', model: 'hex' },
          },
        },
        {
          id: 'joined-card',
          backgroundEnabled: true,
          background: linearGrad,
          borderRadius: mm(3),
          label: {
            joined: true,
            ownBackground: true,
            background: radialGrad,
            color: { hex: '#111111', model: 'hex' },
          },
        },
      ],
    };

    const md = [
      ':::callout{type="banner" label="Tip"}',
      'Gradient callout body.',
      ':::',
      '',
      ':::callout{type="joined-card" label="Note"}',
      'Joined tab gradient card.',
      ':::',
    ].join('\n');

    const doc = buildDocument({ markdown: md }, cfg, createMeasurementCache());
    const overlays = doc.blocks.flatMap((b) => b.designOverlay?.blocks ?? []);

    // Palette-linked stop inside banner gradient resolved to #cc0044!
    const boxBlocks = overlays.filter((b): b is VDTDesignBoxBlock => b.kind === 'box' && !!b.box.backgroundGradient);
    expect(boxBlocks.length).toBeGreaterThanOrEqual(2);
    expect(boxBlocks[0]!.box.backgroundGradient!.stops[0]!.color).toBe('#cc0044');

    // Joined card emitted VDTDesignPathBlocks with fillGradient for card + tab!
    const pathBlocks = overlays.filter((b): b is VDTDesignPathBlock => b.kind === 'path' && !!b.fillGradient);
    expect(pathBlocks.length).toBeGreaterThanOrEqual(2);
    expect(pathBlocks[0]!.fillGradient!.kind).toBe('linear');
    expect(pathBlocks[1]!.fillGradient!.kind).toBe('radial');

    // HTML output includes CSS gradients for boxes and SVG <defs> gradients for paths.
    const html = renderToHtml(doc);
    expect(html).toContain('linear-gradient(');
    expect(html).toContain('radial-gradient(');
    expect(html).toContain('<linearGradient id="pt-g-');
    expect(html).toContain('<radialGradient id="pt-g-');

    // Canvas backend creates CanvasGradient for both box and path blocks.
    const ctx = new StubCtx();
    drawBoxBackground(ctx as unknown as CanvasRenderingContext2D, 10, 20, 100, 50, boxBlocks[0]!.box);
    renderPathBlock(ctx as unknown as CanvasRenderingContext2D, pathBlocks[0]!);
    expect(ctx.gradients.length).toBe(2);
    expect(ctx.gradients[0]!.kind).toBe('linear');
    expect(ctx.fills).toBeGreaterThanOrEqual(2);

    // Strip defaults preserves gradient background cleanly.
    const stripped = stripCalloutStylesDefaults(cfg.calloutStyles);
    expect(stripped?.[0]?.background).toEqual(cfg.calloutStyles![0]!.background);
  });
});
