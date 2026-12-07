import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import type { LayoutAheadPaint, LayoutAheadResult } from '../../ahead/index.js';
import { subtract } from '../../ahead/moves.js';
import type { BoundingBox, VDTDocument, VDTLine } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, VERTICAL, build } from '../editing/kit.js';

// #1848: after Enter or a join laid out ahead, the areas of a page that
// hold lines of the painting before at another place are told as moves.
// Checked here on a model of the painting, line by line: a page painted
// before, its moves copied and its areas painted, holds the lines of the
// page laid out after the edit, and nothing else.

installSizedStub();

const EPS = 1e-6;
const within = (r: BoundingBox, box: BoundingBox) => r.x >= box.x - EPS && r.y >= box.y - EPS && r.x + r.width <= box.x + box.width + EPS && r.y + r.height <= box.y + box.height + EPS;
const meets = (a: BoundingBox, b: BoundingBox) => a.x < b.x + b.width - EPS && b.x < a.x + a.width - EPS && a.y < b.y + b.height - EPS && b.y < a.y + a.height - EPS;

/** A line as the model paints it: what it prints, where. */
interface Ink { text: string; box: BoundingBox }

function inks(doc: VDTDocument, pageIndex: number): Ink[] {
  return doc.pages[pageIndex]!.columns.flatMap((c) => c.blocks.flatMap((b) => b.lines.map((line: VDTLine) => ({ text: `${line.text}|${line.bbox.width.toFixed(4)}`, box: line.bbox }))));
}

const at = (list: Ink[], text: string, x: number, y: number) => list.some((i) => i.text === text && Math.abs(i.box.x - x) < EPS && Math.abs(i.box.y - y) < EPS);

/** Every page of `after` against `before` painted as `paint` says. */
function expectPaintedRight(before: VDTDocument, after: VDTDocument, paint: readonly LayoutAheadPaint[]): void {
  after.pages.forEach((_, i) => {
    const mine = paint.filter((a) => a.pageIndex === i);
    const now = inks(after, i);
    const then = before.pages[i] ? inks(before, i) : [];
    const painted = mine.filter((a) => !a.from).map((a) => a.box);
    const moves = mine.filter((a) => a.from);
    const reached = (box: BoundingBox) => painted.some((p) => meets(p, box));
    // Each line after the edit is painted, copied from where it stood, or
    // stands where it stood in an area nothing names.
    for (const ink of now) {
      if (reached(ink.box)) continue;
      const move = moves.find((m) => within(ink.box, m.box));
      if (move) {
        const from = inks(before, move.from!.pageIndex);
        expect(at(from, ink.text, ink.box.x - (move.box.x - move.from!.x), ink.box.y - (move.box.y - move.from!.y)), `page ${i + 1}: a line moved from nothing`).toBe(true);
        continue;
      }
      expect(moves.some((m) => meets(m.box, ink.box)), `page ${i + 1}: a line half in a move`).toBe(false);
      expect(at(then, ink.text, ink.box.x, ink.box.y), `page ${i + 1}: line "${ink.text.slice(0, 30)}" not painted`).toBe(true);
    }
    // Nothing of the painting before is left where it no longer stands.
    for (const ink of then) {
      if (reached(ink.box) || moves.some((m) => meets(m.box, ink.box))) continue;
      expect(at(now, ink.text, ink.box.x, ink.box.y), `page ${i + 1}: line "${ink.text.slice(0, 30)}" left over`).toBe(true);
    }
    // What a move copies is what stands at its place now.
    for (const m of moves) {
      const from = inks(before, m.from!.pageIndex);
      const source = { x: m.from!.x, y: m.from!.y, width: m.box.width, height: m.box.height };
      for (const ink of from) {
        if (!meets(ink.box, source)) continue;
        expect(within(ink.box, source), `page ${i + 1}: a move cuts a line`).toBe(true);
        expect(at(now, ink.text, ink.box.x + m.box.x - m.from!.x, ink.box.y + m.box.y - m.from!.y), `page ${i + 1}: a move copies a line that is not there now`).toBe(true);
      }
    }
  });
}

const ROOMY = 1e6;

function laidOut(config: PostextConfig, markdown: string, start: number, end: number, text: string, from?: VDTDocument): { before: VDTDocument; result: LayoutAheadResult } {
  const before = from ?? build(markdown, config, true);
  const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
  ahead.edit(before, markdown, { start: start, end: start, text: '' });
  return { before, result: ahead.edit(before, markdown, { start, end, text }) };
}

describe('Enter and the join told as moves', () => {
  const { a, long, b } = JUSTIFIED;
  for (const columns of [1, 2]) {
    const config = { ...JUSTIFIED.config, layout: { columns } } as PostextConfig;
    const markdown = [a, ...Array.from({ length: 30 }, (_, i) => `${i} ${long}`), b].join('\n\n');
    for (const share of [0.1, 0.5, 0.9]) {
      it(`in a chapter of ${columns} column${columns > 1 ? 's' : ''}, ${share * 100} % of the way`, () => {
        const block = markdown.indexOf(`${Math.floor(share * 30)} ${long}`);
        const place = block + 40;
        const { before, result } = laidOut(config, markdown, place, place, '\n\n');
        expect(result.document).toBeTruthy();
        // Near the start the lines after the key cross pages: built whole,
        // and moved. Further on the column takes them; with no room between
        // paragraphs the lines after the one cut stand where they stood.
        const paint = result.paint!;
        if (share < 0.5) {
          expect(result.whole).toBe(true);
          expect(paint.some((p) => p.from)).toBe(true);
        }
        expectPaintedRight(before, result.document!, paint);
        // A move is never laid onto another area of its page.
        for (const m of paint.filter((p) => p.from)) for (const other of paint) if (other !== m && other.pageIndex === m.pageIndex) expect(meets(m.box, other.box)).toBe(false);
        // And the join that undoes it, on the worker's layout of the text
        // after Enter, as the page shows it by then.
        const shown = build(result.markdown!, config, true);
        const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
        ahead.edit(shown, result.markdown!, { start: place, end: place, text: '' });
        const joined = ahead.edit(shown, result.markdown!, { start: place, end: place + 2, text: '' });
        expect(joined.refused).toBeUndefined();
        if (share < 0.5) expect(joined.paint!.some((p) => p.from)).toBe(true);
        expectPaintedRight(shown, joined.document!, joined.paint!);
      });
    }
  }

  it('in the column of the edit, when it takes the new line', () => {
    const markdown = `${a}\n\n${long}\n\n${long}\n\n${long}\n\n${b}`;
    const place = markdown.indexOf(long) + 40;
    const { before, result } = laidOut(JUSTIFIED.config, markdown, place, place, '\n\n');
    expect(result.whole).toBeUndefined();
    expect(result.paint!.some((p) => p.from)).toBe(true);
    expectPaintedRight(before, result.document!, result.paint!);
  });

  it('on a vertical page: painted, nothing moved', () => {
    const { a: va, long: vlong, b: vb, config } = VERTICAL;
    const markdown = [va, ...Array.from({ length: 12 }, () => vlong), vb].join('\n\n');
    const place = markdown.indexOf(vlong) + 12;
    const { before, result } = laidOut(config, markdown, place, place, '\n\n');
    expect(result.document).toBeTruthy();
    expect(result.paint!.some((p) => p.from)).toBe(false);
    for (const p of result.paint!) expect(p.box).toEqual({ x: 0, y: 0, width: before.pages[p.pageIndex]!.width, height: before.pages[p.pageIndex]!.height });
  });
});

describe('an area less its holes', () => {
  it('is cut in bands, the bands of one span joined', () => {
    const base = { x: 0, y: 0, width: 100, height: 100 };
    expect(subtract(base, [])).toEqual([base]);
    expect(subtract(base, [{ x: 0, y: 20, width: 100, height: 30 }])).toEqual([
      { x: 0, y: 0, width: 100, height: 20 },
      { x: 0, y: 50, width: 100, height: 50 },
    ]);
    const out = subtract(base, [{ x: 10, y: 10, width: 20, height: 20 }]);
    const area = out.reduce((s, r) => s + r.width * r.height, 0);
    expect(area).toBe(100 * 100 - 20 * 20);
    for (const r of out) expect(meets(r, { x: 10, y: 10, width: 20, height: 20 })).toBe(false);
  });
});
