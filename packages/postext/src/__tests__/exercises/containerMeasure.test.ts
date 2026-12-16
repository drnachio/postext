import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { calloutAcrossInsetPx } from '../../pipeline/callouts/calloutLayout/acrossInset.js';
import { resolveBodyStyle } from '../../pipeline/styles.js';
import { deriveCalloutResolvedConfig } from '../../pipeline/callouts/calloutLayout/plan.js';
import { exerciseOverflowWarnings } from '../../exercises/overflow.js';
import type { VDTBlock, VDTDocument } from '../../vdt.js';
import type { CalloutStyleConfig, PostextConfig } from '../../types.js';

// Drawn exercise parts fit every box written around the fence (#2206), and
// a part that does not is reported (#2207).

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
const panel: CalloutStyleConfig = {
  id: 'panel', border: { enabled: true, width: pt(0.65) },
  padding: { top: pt(15), right: pt(15), bottom: pt(8), left: pt(15) },
};
const config = (layoutType: 'single' | 'double', calloutStyles: CalloutStyleConfig[] = [panel], extra: PostextConfig = {}): PostextConfig => ({
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType },
  calloutStyles,
  ...extra,
});
const build = (md: string, cfg: PostextConfig): VDTDocument => buildDocument({ markdown: md }, cfg, createMeasurementCache());

const REPORT = `:::callout{type="panel"}

:::exercise{type="match"}
Match each group with its description.
- Refugees -> Left for a neighbouring country
- Internally displaced people -> Moved to another region of the country
:::

:::exercise{type="open" lines=3}
What would you ask?
:::

:::
`;

/** The drawn parts of `doc` (boxes with a design inside an exercise). */
const drawn = (doc: VDTDocument): VDTBlock[] =>
  doc.blocks.filter((b) => b.type === 'callout' && /-(match|grid|area)-\d+/.test(b.callout?.styleId ?? '') && (b.designOverlay?.blocks.length ?? 0) > 0);

/** How far, px, the ink of a drawn part runs past its box's sides. */
function overhang(b: VDTBlock): number {
  const box = b.designOverlay!.bbox;
  let over = 0;
  for (const d of b.designOverlay!.blocks) {
    const spans = d.kind === 'text' ? d.lines.map((l) => [d.bbox.x + l.xOffset, d.bbox.x + l.xOffset + l.width]) : [[d.bbox.x, d.bbox.x + d.bbox.width]];
    for (const [a, z] of spans) over = Math.max(over, box.x - a!, z! - (box.x + box.width));
  }
  return over;
}


describe('drawn exercise parts inside boxes (#2206)', () => {
  for (const layoutType of ['single', 'double'] as const) {
    it(`keeps the match and the answer lines inside the box around them (${layoutType})`, () => {
      const doc = build(REPORT, config(layoutType));
      const parts = drawn(doc);
      expect(parts.length).toBe(2);
      // The ink stays inside the box (a rule's half stroke aside).
      for (const p of parts) expect(overhang(p)).toBeLessThan(2);
      // Each part is as wide as the panel's content: the column less the
      // panel's padding (and the frame's line, kept clear).
      const outer = doc.blocks.find((b) => b.callout?.styleId === 'panel')!;
      const dpi = doc.config.page.dpi;
      const inner = outer.bbox.width - (30 * dpi) / 72;
      for (const p of parts) expect(p.designOverlay!.bbox.x + p.designOverlay!.bbox.width).toBeLessThanOrEqual(outer.bbox.x + outer.bbox.width - (15 * dpi) / 72 + 0.01);
      expect(parts[1]!.designOverlay!.bbox.width).toBeCloseTo(inner, 1);
      expect((doc.contentWarnings ?? []).filter((w) => w.kind === 'exerciseOverflow')).toEqual([]);
    });
  }

  it('counts every box around the fence, and the exercise style\'s own', () => {
    const md = `:::callout{type="panel"}\n\n:::callout{type="inner"}\n\n:::exercise{type="open" lines=2 style="card"}\nWhy?\n:::\n\n:::\n\n:::\n`;
    const inner: CalloutStyleConfig = { id: 'inner', padding: { top: pt(4), right: pt(20), bottom: pt(4), left: pt(20) } };
    const card: CalloutStyleConfig = { id: 'card', padding: { top: pt(4), right: pt(10), bottom: pt(4), left: pt(10) } };
    const doc = build(md, config('single', [panel, inner, card], { exerciseStyles: [{ id: 'card', box: 'card' }] }));
    const [area] = drawn(doc);
    expect(area).toBeDefined();
    expect(overhang(area!)).toBeLessThan(2);
    const dpi = doc.config.page.dpi;
    const column = doc.blocks.find((b) => b.callout?.styleId === 'panel')!.bbox.width;
    // Panel 30 pt + its line, inner box 40 pt, the card 20 pt; the area's
    // rules overhang by their half stroke.
    expect(area!.designOverlay!.blocks[0]!.bbox.width).toBeLessThanOrEqual(column - ((30 + 1.3 + 40 + 20) * dpi) / 72 + 3);
  });

  it('narrows a part to one sub-column of a group in a box', () => {
    const md = `:::callout{type="panel"}\n\n:::columns{count=2 gap="12pt"}\n\n:::exercise{type="open" lines=2}\nWhy?\n:::\n\n:::exercise{type="open" lines=2}\nHow?\n:::\n\n:::\n\n:::\n`;
    const doc = build(md, config('single'));
    const parts = drawn(doc);
    expect(parts.length).toBe(2);
    for (const p of parts) expect(overhang(p)).toBeLessThan(2);
    const dpi = doc.config.page.dpi;
    const panelBox = doc.blocks.find((b) => b.callout?.styleId === 'panel')!.bbox.width;
    const sub = (panelBox - (30 * dpi) / 72 - (12 * dpi) / 72) / 2;
    for (const p of parts) expect(p.designOverlay!.blocks[0]!.bbox.width).toBeLessThanOrEqual(sub + 1);
  });

  it('measures a box\'s room across as the box\'s layout does', () => {
    const styles: CalloutStyleConfig[] = [
      { id: 'icon', icon: { kind: 'glyph', glyph: '!' } },
      { id: 'stripe', stripe: { enabled: true, side: 'end', width: pt(6) } },
      { id: 'marker', marker: { kind: 'glyph', glyph: '★', rule: { enabled: true, width: pt(1) } } },
      { id: 'small', padding: { top: { value: 1, unit: 'em' }, right: { value: 2, unit: 'em' }, bottom: { value: 1, unit: 'em' }, left: { value: 2, unit: 'em' } }, body: { fontSize: pt(7) } } as CalloutStyleConfig,
    ];
    const cfg = config('single', styles);
    const resolved = resolveAllConfig(cfg);
    for (const s of styles) {
      const doc = build(`:::callout{type="${s.id}"}\nSome words in the box.\n:::\n`, cfg);
      const box = doc.blocks.find((b) => b.type === 'callout')!;
      const para = doc.blocks.find((b) => b.type === 'paragraph')!;
      const style = resolved.calloutStyles.find((r) => r.id === s.id)!;
      const em = resolveBodyStyle(deriveCalloutResolvedConfig(resolved, style)).fontSizePx;
      // The box's bbox holds its marker column too.
      expect(para.bbox.width, s.id).toBeCloseTo(box.bbox.width - calloutAcrossInsetPx(style, resolved.page.dpi, em), 1);
    }
  });
});

describe('exercise overflow warnings (#2207)', () => {
  it('reports a drawn part past its box with its exercise, block and overhang', () => {
    const doc = build(REPORT, config('single'));
    expect(exerciseOverflowWarnings(doc)).toEqual([]);
    // A part drawn wider than its box, as a frame narrower than the column
    // would leave it.
    const [match] = drawn(doc);
    const text = match!.designOverlay!.blocks.find((d) => d.kind === 'text' && d.lines.length > 0)!;
    text.bbox = { ...text.bbox, x: text.bbox.x + (30 * doc.config.page.dpi) / 72 + match!.designOverlay!.bbox.width };
    const [w] = exerciseOverflowWarnings(doc);
    expect(w).toMatchObject({ kind: 'exerciseOverflow', part: 'grid', exerciseKind: 'match', ordinal: 0, number: '1', blockId: match!.id, pageIndex: 0 });
    expect(w!.kind === 'exerciseOverflow' && w!.overflowPt).toBeGreaterThan(30);
  });

  it('sizes sort sub-column areas from the enclosing box columnGap without overflow (#2261)', () => {
    const md = ':::exercise{type="sort"}\nSort these.\n\n- Hair: sheep, rabbit\n- Feathers: sparrow, parrot\n- Scales: lizard, salmon\n:::\n';
    // 12 pt body on 17 pt leading: default callout columnGap (1.5em = 18 pt) > lineHeightPt (17 pt).
    const doc = build(md, config('single', [], { bodyText: { fontSize: pt(12), lineHeight: pt(17) } }));
    expect((doc.contentWarnings ?? []).filter((w) => w.kind === 'exerciseOverflow')).toEqual([]);
    // Custom exercise box with a wider columnGap (24 pt).
    const wide: CalloutStyleConfig = { id: 'wide', columnGap: pt(24), padding: { top: pt(6), right: pt(10), bottom: pt(6), left: pt(10) } };
    const doc2 = build(md, config('single', [wide], { exerciseStyles: [{ id: 'exercise', box: 'wide' }], bodyText: { fontSize: pt(12), lineHeight: pt(17) } }));
    expect((doc2.contentWarnings ?? []).filter((w) => w.kind === 'exerciseOverflow')).toEqual([]);
  });
});
