import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/build.js';
import { createMeasurementCache } from '../../../measure/index.js';
import type { VDTBlock, VDTDocument } from '../../../vdt.js';
import type { PostextConfig } from '../../../types.js';

// `headings.balancing.shrinkListSpacing` (#1768): a list's top margin and
// item spacing are off the grid, so the list item at a column's foot can be
// a fraction of a line short of one more line. With the lever on, that
// space is taken back in the column and the line stays.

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

const words = 'alpha beta gamma delta epsilon zeta eta theta iota kappa lambda omicron sigma tau upsilon'.split(' ');
const text = (n: number, seed: number): string =>
  Array.from({ length: n }, (_, i) => words[(i * 5 + seed) % words.length]).join(' ');

const pt = (value: number) => ({ value, unit: 'pt' as const });
/** One column, 10 grid lines of 15 pt (20 px at 96 dpi). */
const config = (lists: { marginTop: number; itemSpacing: number; snapTopToGrid?: boolean }, shrinkListSpacing?: boolean): PostextConfig => ({
  page: { dpi: 96, width: pt(300), height: pt(190), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  layout: { layoutType: 'single' },
  bodyText: { textAlign: 'left', fontSize: pt(10), lineHeight: pt(15), hyphenation: { enabled: false }, firstLineIndent: pt(0) },
  orderedLists: { marginTop: pt(lists.marginTop), marginBottom: pt(0), itemSpacing: pt(lists.itemSpacing), ...(lists.snapTopToGrid ? { snapTopToGrid: true } : {}) },
  ...(shrinkListSpacing === undefined ? {} : { headings: { balancing: { shrinkListSpacing } } }),
});
const build = (markdown: string, cfg: PostextConfig): VDTDocument =>
  buildDocument({ markdown }, cfg, createMeasurementCache());

const firstPage = (doc: VDTDocument): VDTBlock[] => doc.pages[0]!.columns[0]!.blocks.filter((b) => !b.hidden);
const lastOnFirstPage = (doc: VDTDocument): VDTBlock => firstPage(doc).at(-1)!;
/** Lines the list's last item keeps on the first page (0 when it moved on whole). */
const itemLinesOnFirst = (doc: VDTDocument, contentIndex: number): number =>
  firstPage(doc).filter((b) => b.contentIndex === contentIndex).reduce((n, b) => n + b.lines.length, 0);
const words_ = (doc: VDTDocument): string =>
  doc.pages.flatMap((p) => p.columns.flatMap((c) => c.blocks.flatMap((b) => b.lines.map((l) => l.text.trim())))).join(' ');

// A paragraph, then a list whose last item runs over the page break.
const topMarginDoc = `${text(60, 0)}\n\n1. ${text(150, 3)}\n`;
const itemSpacingDoc = `${text(40, 0)}\n\n1. ${text(3, 1)}\n2. ${text(3, 2)}\n3. ${text(3, 4)}\n4. ${text(150, 3)}\n`;

describe('headings.balancing.shrinkListSpacing (#1768)', () => {
  it('is off by default: the list keeps its top margin and the line moves on', () => {
    const plain = build(topMarginDoc, config({ marginTop: 6, itemSpacing: 0 }));
    const off = build(topMarginDoc, config({ marginTop: 6, itemSpacing: 0 }, false));
    expect(itemLinesOnFirst(plain, 1)).toBe(itemLinesOnFirst(off, 1));
    expect(plain.blocks.some((b) => b.balancing?.levers.includes('listSpacing'))).toBe(false);
  });

  it('takes back the list top margin so the item keeps one more line', () => {
    const off = build(topMarginDoc, config({ marginTop: 6, itemSpacing: 0 }, false));
    const on = build(topMarginDoc, config({ marginTop: 6, itemSpacing: 0 }, true));
    const itemOn = lastOnFirstPage(on);
    expect(itemOn.type).toBe('listItem');
    // Off, the 8 px margin leaves room for one line, which the orphan rule
    // will not leave alone: the item moves on whole. On, two lines stay.
    expect(itemLinesOnFirst(off, 1)).toBe(0);
    expect(itemLinesOnFirst(on, 1)).toBe(2);
    expect(itemOn.balancing?.levers).toContain('listSpacing');
    // 6 pt = 8 px was the margin; the line needed what the 8 px left the
    // column short of a 20 px line, no more.
    const para = firstPage(on)[0]!;
    const gap = itemOn.bbox.y - (para.bbox.y + para.bbox.height);
    expect(gap).toBeGreaterThanOrEqual(-0.01);
    expect(gap).toBeLessThan(8);
    expect(gap + itemOn.balancing!.spaceTaken!).toBeCloseTo(8, 1);
    // The last line ends at the column's foot.
    const col = on.pages[0]!.columns[0]!;
    const foot = itemOn.lines.at(-1)!.bbox.y + itemOn.lines.at(-1)!.bbox.height;
    expect(foot).toBeLessThanOrEqual(col.bbox.y + col.bbox.height + 0.01);
    // No word is lost or repeated.
    expect(words_(on)).toBe(words_(off));
  });

  it('takes the space between items evenly when the top margin is not enough', () => {
    const off = build(itemSpacingDoc, config({ marginTop: 0, itemSpacing: 4 }, false));
    const on = build(itemSpacingDoc, config({ marginTop: 0, itemSpacing: 4 }, true));
    expect(itemLinesOnFirst(off, 4)).toBe(0);
    expect(itemLinesOnFirst(on, 4)).toBe(2);
    expect(lastOnFirstPage(on).balancing?.spaceTaken).toBeCloseTo(16, 3);
    const items = firstPage(on).filter((b) => b.type === 'listItem');
    const gaps = items.slice(1).map((b, i) => b.bbox.y - (items[i]!.bbox.y + items[i]!.bbox.height));
    // Equal shares: every gap was 4 pt and every one gave the same.
    for (const g of gaps) expect(g).toBeCloseTo(gaps[0]!, 3);
    expect(gaps[0]!).toBeLessThan(16 / 3 - 0.01);
    expect(words_(on)).toBe(words_(off));
  });

  it('leaves a list that opens on the grid as it is', () => {
    const on = build(topMarginDoc, config({ marginTop: 6, itemSpacing: 0, snapTopToGrid: true }, true));
    const off = build(topMarginDoc, config({ marginTop: 6, itemSpacing: 0, snapTopToGrid: true }, false));
    expect(itemLinesOnFirst(on, 1)).toBe(itemLinesOnFirst(off, 1));
    expect(on.blocks.some((b) => b.balancing?.levers.includes('listSpacing'))).toBe(false);
  });
});
