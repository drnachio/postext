import { describe, it, expect, beforeAll } from 'vitest';
import {
  buildDocument,
  computeNineSlice,
  formatWarning,
  renderToHtml,
  type PostextConfig,
  type Resource,
  type VDTDesignImageBlock,
} from '../../index.js';

beforeAll(() => {
  (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
    getContext() {
      return { font: '', measureText: (s: string) => ({ width: s.length * 6, fontBoundingBoxAscent: 9, fontBoundingBoxDescent: 3 }) };
    }
  };
});

const pt = (value: number) => ({ value, unit: 'pt' as const });

function borderResource(id = 'border', width = 120, height = 40): Resource {
  return {
    id,
    typeId: 'figure',
    kind: 'bitmap',
    createdAt: 0,
    updatedAt: 0,
    bitmap: { fileId: `${id}.png`, format: 'png', width, height, resolution: 72 },
    altText: '',
  };
}

describe('nine-slice image scaling (#2310)', () => {
  it('preserves exact corner geometry at original size and when growing on either axis', () => {
    // Original size 120x40 with 10px square insets.
    const orig = computeNineSlice({
      box: { x: 30, y: 30, width: 120, height: 40 },
      naturalWidth: 120,
      naturalHeight: 40,
      insets: { top: 10, right: 10, bottom: 10, left: 10 },
    });
    expect(orig.clamped).toBeUndefined();
    expect(orig.patches).toHaveLength(9);

    // Grown on Y axis (120x80 — issue #2310 reproduction).
    const tall = computeNineSlice({
      box: { x: 30, y: 30, width: 120, height: 80 },
      naturalWidth: 120,
      naturalHeight: 40,
      insets: { top: 10, right: 10, bottom: 10, left: 10 },
    });
    expect(tall.clamped).toBeUndefined();
    expect(tall.patches).toHaveLength(9);
    // Top-left corner: 10x10 at (30, 30)
    expect(tall.patches[0]!.dst).toEqual({ x: 30, y: 30, width: 10, height: 10 });
    expect(tall.patches[0]!.src.width).toBeCloseTo(10 / 120);
    expect(tall.patches[0]!.src.height).toBeCloseTo(10 / 40);
    // Left edge stretched to 60 tall at (30, 40)
    expect(tall.patches[3]!.dst).toEqual({ x: 30, y: 40, width: 10, height: 60 });
    expect(tall.patches[3]!.src.y).toBeCloseTo(10 / 40);
    expect(tall.patches[3]!.src.height).toBeCloseTo(20 / 40);
    // Bottom-left corner: 10x10 at (30, 100)
    expect(tall.patches[6]!.dst).toEqual({ x: 30, y: 100, width: 10, height: 10 });
    expect(tall.patches[6]!.src.y).toBeCloseTo(30 / 40);
    expect(tall.patches[6]!.src.height).toBeCloseTo(10 / 40);

    // Grown on X axis (200x40) with non-square insets.
    const wide = computeNineSlice({
      box: { x: 0, y: 0, width: 200, height: 40 },
      naturalWidth: 120,
      naturalHeight: 40,
      insets: { top: 6, right: 14, bottom: 8, left: 10 },
    });
    expect(wide.clamped).toBeUndefined();
    expect(wide.patches[0]!.dst).toEqual({ x: 0, y: 0, width: 10, height: 6 });
    expect(wide.patches[1]!.dst).toEqual({ x: 10, y: 0, width: 176, height: 6 });
    expect(wide.patches[2]!.dst).toEqual({ x: 186, y: 0, width: 14, height: 6 });
    expect(wide.patches[8]!.dst).toEqual({ x: 186, y: 32, width: 14, height: 8 });
  });

  it('clamps proportionally when box is smaller than opposing insets and reports clamped diagnostic', () => {
    const small = computeNineSlice({
      box: { x: 0, y: 0, width: 120, height: 10 },
      naturalWidth: 120,
      naturalHeight: 40,
      insets: { top: 10, right: 10, bottom: 10, left: 10 },
    });
    expect(small.clamped).toBeDefined();
    expect(small.clamped!.axis).toBe('y');
    // Middle row has 0 height and is skipped: only top + bottom rows (6 patches) remain, meeting seamlessly at y=5.
    expect(small.patches).toHaveLength(6);
    expect(small.patches[0]!.dst).toEqual({ x: 0, y: 0, width: 10, height: 5 });
    expect(small.patches[3]!.dst).toEqual({ x: 0, y: 5, width: 10, height: 5 });
  });

  it('tiles edges and center cleanly when edges/center are repeat, and omits center when none', () => {
    const rep = computeNineSlice({
      box: { x: 0, y: 0, width: 120, height: 70 },
      naturalWidth: 120,
      naturalHeight: 40,
      insets: { top: 10, right: 10, bottom: 10, left: 10 },
      edges: 'repeat',
      center: 'none',
    });
    // Left & right edges each span 50px with 20px natural center height => 3 tiles (20, 20, 10) each.
    // Plus 4 corners + 1 top edge + 1 bottom edge = 4 + 2 + 6 = 12 patches (center omitted).
    expect(rep.patches).toHaveLength(12);
    const leftEdgeTiles = rep.patches.filter((p) => p.dst.x === 0 && p.dst.y >= 10 && p.dst.y < 60);
    expect(leftEdgeTiles.map((p) => p.dst.height)).toEqual([20, 20, 10]);
    // Last partial tile samples half the natural vertical center slice (no distortion).
    expect(leftEdgeTiles[2]!.src.height).toBeCloseTo(10 / 40);
  });

  it('tracks a growing frame in a composed page while preserving corner size and emitting imageSliceClamped on undersized boxes', () => {
    const makeConfig = (heightSpec: 'auto' | number): PostextConfig => ({
      locale: 'en',
      page: { dpi: 72 },
      pageTemplates: [{
        id: 'card',
        area: 'trim',
        header: false,
        footer: false,
        decoration: {
          elements: [{
            id: 'panel',
            kind: 'image',
            resourceId: 'border',
            fit: 'slice',
            slice: { top: pt(10), right: pt(10), bottom: pt(10), left: pt(10) },
            placement: {
              anchor: { to: '#copy', edge: 'top-left' },
              offset: { x: pt(-5), y: pt(-5) },
              size: {
                width: pt(120),
                height: heightSpec === 'auto' ? { to: '#copy', edge: 'bottom' } : pt(heightSpec),
              },
            },
          }],
        },
        frames: [{
          name: 'copy',
          width: pt(110),
          placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(35), y: pt(35) } },
        }],
      }],
    });

    const shortDoc = buildDocument({ markdown: '::::page{template="card"}\n\n:::frame{slot="copy"}\nShort line one.\n\nShort line two.\n:::\n\n::::\n', resources: [borderResource()] }, makeConfig('auto'));
    const longDoc = buildDocument({ markdown: '::::page{template="card"}\n\n:::frame{slot="copy"}\nLine one.\n\nLine two.\n\nLine three.\n\nLine four.\n:::\n\n::::\n', resources: [borderResource()] }, makeConfig('auto'));

    const shortImg = shortDoc.pages[0]!.composed!.decoration!.blocks.find((b): b is VDTDesignImageBlock => b.kind === 'image')!;
    const longImg = longDoc.pages[0]!.composed!.decoration!.blocks.find((b): b is VDTDesignImageBlock => b.kind === 'image')!;

    expect(longImg.bbox.height).toBeGreaterThan(shortImg.bbox.height);
    expect(shortImg.slices).toBeDefined();
    expect(longImg.slices).toBeDefined();
    // Top-left and bottom-left corners stay 10x10 pt even after the frame grows.
    expect(shortImg.slices![0]!.dst.height).toBeCloseTo(10);
    expect(longImg.slices![0]!.dst.height).toBeCloseTo(10);
    expect(longImg.slices![longImg.slices!.length - 1]!.dst.height).toBeCloseTo(10);

    // HTML rendering emits clipped tiles.
    const html = renderToHtml(longDoc, { resourceImageUrl: (id) => `https://example.test/${id}` });
    expect(html).toContain('https://example.test/border.png');
    expect(html.match(/https:\/\/example\.test\/border\.png/g)?.length).toBe(longImg.slices!.length);

    // Undersized box triggers imageSliceClamped content warning.
    const tinyDoc = buildDocument({ markdown: '::::page{template="card"}\n\n:::frame{slot="copy"}\nHi\n:::\n\n::::\n', resources: [borderResource()] }, makeConfig(10));
    const clampWarn = (tinyDoc.contentWarnings ?? []).find((w) => w.kind === 'imageSliceClamped');
    expect(clampWarn).toBeDefined();
    expect(formatWarning(clampWarn!)).toContain('Nine-slice insets');
  });

  it('leaves existing contain and cover fit modes unchanged', () => {
    const config: PostextConfig = {
      locale: 'en',
      page: { dpi: 72 },
      pageTemplates: ['contain', 'cover'].map((mode) => ({
        id: mode,
        area: 'trim',
        header: false,
        footer: false,
        decoration: {
          elements: [{
            id: 'panel',
            kind: 'image',
            resourceId: 'border',
            fit: mode as 'contain' | 'cover',
            placement: {
              anchor: { to: 'page', edge: 'top-left' },
              offset: { x: pt(30), y: pt(30) },
              size: { width: pt(120), height: pt(80) },
            },
          }],
        },
        frames: [{ name: 'copy', width: pt(110), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(35), y: pt(55) } } }],
      })),
    };
    const doc = buildDocument(
      { markdown: '::::page{template="contain"}\n\n:::frame{slot="copy"}\nA\n:::\n\n::::\n\n::::page{template="cover"}\n\n:::frame{slot="copy"}\nB\n:::\n\n::::\n', resources: [borderResource()] },
      config,
    );
    const containImg = doc.pages[0]!.composed!.decoration!.blocks.find((b): b is VDTDesignImageBlock => b.kind === 'image')!;
    const coverImg = doc.pages[1]!.composed!.decoration!.blocks.find((b): b is VDTDesignImageBlock => b.kind === 'image')!;
    expect(containImg.slices).toBeUndefined();
    expect(containImg.bbox.height).toBeCloseTo(40);
    expect(coverImg.slices).toBeUndefined();
    expect(coverImg.bbox.height).toBeCloseTo(80);
    expect(coverImg.crop).toBeDefined();
  });
});
