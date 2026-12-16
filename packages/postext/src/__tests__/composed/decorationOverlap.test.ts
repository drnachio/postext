/**
 * `decorationOverlap` (#2276): a text of a composed page's decoration that
 * the content of a frame meets once it is laid (a running label under a
 * frame that grows with its text), or that a frame's fill or picture hides.
 */
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { formatWarning } from '../../pipeline/contentWarnings.js';
import { collectConfigWarnings } from '../../checks/configWarnings.js';
import { decorationOverlapChecks, type DecorationFrame } from '../../composed/overlap/decoration.js';
import type { PageTemplate } from '../../composed/types.js';
import type { ContentWarning, DesignElement, PostextConfig, VDTBlock, VDTDesignSlot, VDTDocument, VDTFrame, VDTPage } from '../../index.js';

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

type Overlap = Extract<ContentWarning, { kind: 'decorationOverlap' }>;
const pt = (value: number) => ({ value, unit: 'pt' as const });
const mm = (value: number) => ({ value, unit: 'mm' as const });
const overlaps = (doc: VDTDocument): Overlap[] => (doc.contentWarnings ?? []).filter((w): w is Overlap => w.kind === 'decorationOverlap');

// The issue's page: 300 × 400 pt, a flowing frame from y = 344 pt that grows
// with its text, a running label at y = 368 pt.
const running = (extra: Record<string, unknown> = {}): DesignElement => ({
  kind: 'text', id: 'running', content: '{attr.foot}', fontSize: pt(11), lineHeight: 1, align: 'left', verticalAlign: 'top', overflow: 'wrap',
  placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: pt(30), y: pt(368) }, size: { width: pt(240) } },
  ...extra,
} as unknown as DesignElement);
const sheet = (frame: Record<string, unknown> = {}, label: Record<string, unknown> = {}): PageTemplate => ({
  id: 'sheet', area: 'trim', header: false, footer: false,
  frames: [{ name: 'story', flow: true, width: pt(240), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(30), y: pt(344) } }, ...frame }],
  decoration: { elements: [running(label)] },
} as unknown as PageTemplate);
const CONFIG: PostextConfig = {
  locale: 'en',
  page: { sizePreset: 'custom', width: pt(300), height: pt(400) } as never,
  bodyText: { fontSize: pt(12) } as never,
};
const page = (paragraphs: number): string => [
  '::::page{template="sheet" foot="Running label at the foot"}',
  '',
  ...['The first line of the text.', 'The second paragraph.'].slice(0, paragraphs).flatMap((p) => [p, '']),
  '::::',
].join('\n');
const build = (markdown: string, tpl: PageTemplate = sheet(), extra: PostextConfig = {}): VDTDocument =>
  buildDocument({ markdown }, { ...CONFIG, ...extra, pageTemplates: [tpl] }, createMeasurementCache());

describe('decorationOverlap on the issue page (#2276)', () => {
  it('reports nothing while the text stays above the label', () => {
    expect(overlaps(build(page(1)))).toEqual([]);
  });

  it('reports the second paragraph on the label: frame, element, page', () => {
    const doc = build(page(2));
    const found = overlaps(doc);
    expect(found).toHaveLength(1);
    const w = found[0]!;
    expect(w).toMatchObject({
      template: 'sheet', frame: 'story', configPath: '/pageTemplates/0/frames/0',
      element: 'running', elementPath: '/pageTemplates/0/decoration/elements/0',
      decorationText: 'Running label at the foot', fenceIndex: 0, pageIndex: 0, locale: 'en',
    });
    expect(w.text).toContain('second paragraph');
    expect(w.overlapMm2).toBeGreaterThanOrEqual(1);
    expect(w.sourceStart).toBeTypeOf('number');
    const message = formatWarning(w);
    expect(message).toContain('"running"');
    expect(message).toContain('"story"');
    expect(message).toContain('page 1');
  });

  it("leaves the pair out with overlap: 'allow' on the element, or on the frame", () => {
    expect(overlaps(build(page(2), sheet({}, { overlap: 'allow' })))).toEqual([]);
    expect(overlaps(build(page(2), sheet({ overlap: 'allow' })))).toEqual([]);
    // 'check' is the default.
    expect(overlaps(build(page(2), sheet({}, { overlap: 'check' })))).toHaveLength(1);
  });

  it("reports text over text even when the label is painted over the frames", () => {
    expect(overlaps(build(page(2), sheet({}, { over: true })))).toHaveLength(1);
  });

  it('flags an unknown overlap value in the configuration', () => {
    const warnings = collectConfigWarnings({ ...CONFIG, pageTemplates: [sheet({}, { overlap: 'alow' })] } as PostextConfig);
    const bad = warnings.find((w) => w.kind === 'unknownConfigValue' && w.path.endsWith('.overlap'));
    expect(bad).toMatchObject({ value: 'alow', used: 'check', suggestion: 'allow' });
  });
});

describe('decorationOverlap: a frame fill over the label', () => {
  const CARD: PostextConfig = {
    calloutStyles: [{ id: 'card', backgroundEnabled: true, background: { hex: '#e6f3b4', model: 'hex' }, border: { enabled: false }, padding: { top: mm(3), right: mm(3), bottom: mm(3), left: mm(3) } }] as never,
  };
  // A card from y = 300 pt, 90 pt high: its one line sits near its top, its
  // fill reaches over the label at y = 368 pt.
  const card = (label: Record<string, unknown> = {}, frame: Record<string, unknown> = {}): PageTemplate =>
    sheet({ style: 'card', height: pt(90), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(30), y: pt(300) } }, ...frame }, label);
  const md = page(1);

  it('reports the label painted under the fill', () => {
    const found = overlaps(build(md, card(), CARD));
    expect(found).toHaveLength(1);
    expect(found[0]).toMatchObject({ frame: 'story', element: 'running' });
    expect(found[0]!.text).toBeUndefined();
    expect(formatWarning(found[0]!)).toContain('its fill or a picture');
  });

  it('leaves a label painted over the fill alone', () => {
    expect(overlaps(build(md, card({ over: true }), CARD))).toEqual([]);
  });

  it('leaves a frame painted under the decoration (layer below 0) alone', () => {
    expect(overlaps(build(md, card({}, { layer: -1 }), CARD))).toEqual([]);
  });
});

describe('decorationOverlap on a spread', () => {
  const W = 200;
  const SPREAD: PageTemplate = {
    id: 'tl', spread: true, gutter: mm(10), grid: { columns: 4, rows: 4, columnGap: mm(12) },
    frames: [
      { name: 'left', grid: { col: 1, row: 2 } },
      { name: 'right', grid: { col: 4, row: 2 } },
    ],
    // A label set on the right card's text.
    decoration: { elements: [{ kind: 'text', id: 'tag', content: 'TAG TAG TAG', placement: { anchor: { to: '#right', edge: 'top-left' } } }] },
  } as unknown as PageTemplate;
  const MD = ['::::page{template="tl" spread}', ':::frame{slot="left"}', 'Left card', ':::', '', ':::frame{slot="right"}', 'Right card words', ':::', '::::'].join('\n');

  it('puts the warning on the page holding the frame', () => {
    const doc = buildDocument({ markdown: MD }, {
      page: { width: mm(W), height: mm(260), margins: { top: mm(20), bottom: mm(20), left: mm(20), right: mm(20) } } as never,
      pageTemplates: [SPREAD],
    }, createMeasurementCache());
    const found = overlaps(doc);
    expect(found).toHaveLength(1);
    const holder = doc.pages.find((p) => p.composed?.frames.some((f) => f.name === 'right' && !f.facingBlocks));
    expect(found[0]).toMatchObject({ frame: 'right', element: 'tag', pageIndex: holder!.index });
    expect(holder!.composed!.spread).toBeDefined();
  });
});

describe('decorationOverlapChecks (pure)', () => {
  const DPI = 96;
  const PAGE = { index: 0 } as unknown as VDTPage;
  const frame = (extra: Partial<VDTFrame> = {}): VDTFrame => ({
    id: 'cp0:f', name: 'f', rect: { x: 100, y: 100, width: 200, height: 100 }, rotate: 0, scale: 1, layer: 0, overflowPx: 0,
    blockIds: ['b'], configPath: '/pageTemplates/0/frames/0', ...extra,
  } as unknown as VDTFrame);
  const block = (lines: { x: number; y: number; width: number; height: number }[]): VDTBlock => ({
    id: 'b', bbox: { x: 100, y: 100, width: 200, height: 100 },
    lines: lines.map((bbox) => ({ text: 'frame words', bbox })),
  } as unknown as VDTBlock);
  /** A decoration line of 16 px whose box runs from `top` to `top + 16`. */
  const label = (x: number, top: number, width = 100): VDTDesignSlot => ({
    bbox: { x: 0, y: 0, width: 1000, height: 1000 },
    blocks: [{ kind: 'text', elementId: 'lab', configPath: '/pageTemplates/0/decoration/elements/0', bbox: { x, y: top, width, height: 16 }, fontString: '16px Test', color: '#000', clip: false, lines: [{ text: 'Label', xOffset: 0, baselineY: top + 0.8 * 16, width }] }],
  } as unknown as VDTDesignSlot);
  const check = (decoration: VDTDesignSlot, frames: DecorationFrame[], allow: string[] = []) => decorationOverlapChecks({
    template: { id: 't', frames: [{ name: 'f' }] }, decoration, frames, allowElements: new Set(allow), dpi: DPI, fenceIndex: 0,
  });

  it('a touch under the depth threshold is not reported', () => {
    // The frame's line ends 1 px into the label (0.26 mm < 0.3 mm).
    const f = frame();
    const w = check(label(100, 149), [{ frame: f, blocks: [block([{ x: 100, y: 130, width: 200, height: 20 }])], page: PAGE, dx: 0 }]);
    expect(w).toEqual([]);
  });

  it('an area under 1 mm² is not reported', () => {
    // 2 px deep over 5 px: 10 px² ≈ 0.7 mm².
    const f = frame();
    const w = check(label(295, 148, 100), [{ frame: f, blocks: [block([{ x: 100, y: 130, width: 200, height: 20 }])], page: PAGE, dx: 0 }]);
    expect(w).toEqual([]);
  });

  it('a clear overlap is reported, and allowElements leaves it out', () => {
    const f = frame();
    const frames = [{ frame: f, blocks: [block([{ x: 100, y: 130, width: 200, height: 20 }])], page: PAGE, dx: 0 }];
    expect(check(label(120, 135), frames)).toHaveLength(1);
    expect(check(label(120, 135), frames, ['lab'])).toEqual([]);
  });

  it('reads a turned frame through its matrix', () => {
    // A line along the top of a 100 × 50 frame at (300, 300), turned a
    // quarter: it stands upright at x 365–375, y 275–375.
    const f = frame({ rect: { x: 300, y: 300, width: 100, height: 50 }, rotate: 90 });
    const frames = [{ frame: f, blocks: [block([{ x: 300, y: 300, width: 100, height: 10 }])], page: PAGE, dx: 0 }];
    expect(check(label(360, 330, 20), frames)).toHaveLength(1);
    // Where the line would lie unturned, nothing.
    expect(check(label(300, 296, 40), frames)).toEqual([]);
  });

  it('reads a scaled frame through its matrix', () => {
    // Scaled by half about its top-left corner (100, 100): a line laid at
    // y 200–210 is painted at y 150–155.
    const f = frame({ scale: 0.5 });
    const frames = [{ frame: f, blocks: [block([{ x: 100, y: 200, width: 100, height: 10 }])], page: PAGE, dx: 0 }];
    expect(check(label(100, 145, 50), frames)).toHaveLength(1);
    expect(check(label(100, 198, 100), frames)).toEqual([]);
  });

  it('puts a frame of the right page of a sheet on that page', () => {
    const right = { index: 7 } as unknown as VDTPage;
    const f = frame();
    const frames = [{ frame: f, blocks: [block([{ x: 100, y: 130, width: 200, height: 20 }])], page: right, dx: 500 }];
    expect(check(label(120, 135), frames)).toEqual([]);
    expect(check(label(620, 135), frames)).toMatchObject([{ pageIndex: 7, frame: 'f', element: 'lab' }]);
  });
});
