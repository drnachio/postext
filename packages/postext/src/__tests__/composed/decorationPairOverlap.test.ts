import { describe, it, expect, beforeAll } from 'vitest';
import { buildDocument, formatWarning, type PostextConfig, type Resource } from '../../index.js';

beforeAll(() => {
  (globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
    getContext() {
      return { font: '', measureText: (s: string) => ({ width: s.length * 6, fontBoundingBoxAscent: 9, fontBoundingBoxDescent: 3 }) };
    }
  };
});

const pt = (value: number) => ({ value, unit: 'pt' as const });

function makeResources(): Resource[] {
  return [
    { id: 'photo', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, bitmap: { fileId: 'photo.png', format: 'png', width: 130, height: 44, resolution: 72 }, altText: '' },
    { id: 'footer', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, bitmap: { fileId: 'footer.png', format: 'png', width: 130, height: 8, resolution: 72 }, altText: '' },
  ];
}

function makeConfig(opts: {
  avoid?: string[];
  footerAvoid?: string[];
  footerY?: number;
  footerWhen?: string;
} = {}): PostextConfig {
  return {
    locale: 'en',
    page: { dpi: 72 },
    bodyText: { fontSize: pt(10), lineHeight: pt(12), paragraphSpacing: pt(0) },
    pageTemplates: [{
      id: 'sheet',
      area: 'trim',
      header: false,
      footer: false,
      frames: [{
        name: 'story',
        width: pt(130),
        placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(40), y: pt(40) } },
      }],
      decoration: {
        elements: [
          {
            id: 'photo',
            kind: 'image',
            resourceId: 'photo',
            ...(opts.avoid ? { avoidOverlapWith: opts.avoid } : {}),
            placement: {
              anchor: { to: '#story', edge: 'below' },
              offset: { x: pt(0), y: pt(3) },
              size: { width: pt(130), height: pt(44) },
            },
          },
          {
            id: 'footer',
            kind: 'image',
            resourceId: 'footer',
            ...(opts.footerAvoid ? { avoidOverlapWith: opts.footerAvoid } : {}),
            ...(opts.footerWhen ? { when: opts.footerWhen } : {}),
            placement: {
              anchor: { to: 'page', edge: 'top-left' },
              offset: { x: pt(40), y: pt(opts.footerY ?? 108) },
              size: { width: pt(130), height: pt(8) },
            },
          },
        ],
      },
    }],
  };
}

describe('opt-in decoration pair overlap check (#2312)', () => {
  it('emits no warning before overlap and emits decorationPairOverlap after the frame grows', () => {
    const config = makeConfig({ avoid: ['footer'] });
    const onePara = buildDocument({ markdown: '::::page{template="sheet"}\n\n:::frame{slot="story"}\nSample\n:::\n\n::::\n', resources: makeResources() }, config);
    expect((onePara.contentWarnings ?? []).filter((w) => w.kind === 'decorationPairOverlap')).toHaveLength(0);

    const twoParas = buildDocument({ markdown: '::::page{template="sheet"}\n\n:::frame{slot="story"}\nSample\n\nExtra\n:::\n\n::::\n', resources: makeResources() }, config);
    const warnings = (twoParas.contentWarnings ?? []).filter((w) => w.kind === 'decorationPairOverlap');
    expect(warnings).toHaveLength(1);
    const w = warnings[0]!;
    if (w.kind !== 'decorationPairOverlap') throw new Error('expected decorationPairOverlap');
    expect(w.template).toBe('sheet');
    expect(w.element).toBe('photo');
    expect(w.withElement).toBe('footer');
    expect(w.pageIndex).toBe(0);
    expect(w.overlapMm2).toBeGreaterThan(0);
    expect(w.displacementPt).toBeGreaterThan(0);
    expect(w.displacementMm).toBeGreaterThan(0);
    expect(w.direction).toBe('up');
    expect(formatWarning(w)).toContain('photo');
    expect(formatWarning(w)).toContain('footer');
  });

  it('does not trigger on touching edges', () => {
    // Measure exact bottom of photo with two paragraphs, place footer right at that y.
    const probe = buildDocument({ markdown: '::::page{template="sheet"}\n\n:::frame{slot="story"}\nSample\n\nExtra\n:::\n\n::::\n', resources: makeResources() }, makeConfig({ avoid: ['footer'] }));
    const photoBlock = probe.pages[0]!.composed!.decoration!.blocks.find((b) => b.elementId === 'photo')!;
    const exactTouchY = photoBlock.bbox.y + photoBlock.bbox.height;
    const touching = buildDocument({ markdown: '::::page{template="sheet"}\n\n:::frame{slot="story"}\nSample\n\nExtra\n:::\n\n::::\n', resources: makeResources() }, makeConfig({ avoid: ['footer'], footerY: exactTouchY }));
    expect((touching.contentWarnings ?? []).filter((w) => w.kind === 'decorationPairOverlap')).toHaveLength(0);
  });

  it('keeps intentional overlaps warning-free when avoidOverlapWith is omitted', () => {
    const doc = buildDocument({ markdown: '::::page{template="sheet"}\n\n:::frame{slot="story"}\nSample\n\nExtra\n:::\n\n::::\n', resources: makeResources() }, makeConfig());
    expect((doc.contentWarnings ?? []).filter((w) => w.kind === 'decorationPairOverlap')).toHaveLength(0);
  });

  it('emits no warning when the target decoration is absent on the page, and deduplicates symmetric pairs', () => {
    const noFooter = buildDocument({ markdown: '::::page{template="sheet"}\n\n:::frame{slot="story"}\nSample\n\nExtra\n:::\n\n::::\n', resources: makeResources() }, makeConfig({ avoid: ['footer'], footerWhen: 'hasFooter' }));
    expect((noFooter.contentWarnings ?? []).filter((w) => w.kind === 'decorationPairOverlap')).toHaveLength(0);

    const symmetric = buildDocument({ markdown: '::::page{template="sheet"}\n\n:::frame{slot="story"}\nSample\n\nExtra\n:::\n\n::::\n', resources: makeResources() }, makeConfig({ avoid: ['footer'], footerAvoid: ['photo'] }));
    expect((symmetric.contentWarnings ?? []).filter((w) => w.kind === 'decorationPairOverlap')).toHaveLength(1);
  });
});
