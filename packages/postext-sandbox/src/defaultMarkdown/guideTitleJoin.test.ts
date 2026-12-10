// #1864: in every chapter of the guide whose title an opener band paints,
// Backspace at the start of the first paragraph joins its words to the
// title, the heading's attributes left at the line's end. The joined
// title keeps its map: the caret after the title's last letter (the join)
// and the caret of every other offset of it stand on a line of the band,
// as long as a line is high, never on the band's edge.

import { beforeAll, describe, expect, it } from 'vitest';
import { buildDocument, caretRect, createMeasurementCache, initMathEngine, type PostextConfig, type Resource, type VDTDocument } from 'postext';
import { loadPostextGuide } from '../presets/index.js';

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

const ATTRS = / \{[^{}]*\}$/;

/** A chapter with its first paragraph joined to its title, and where the
 *  title begins, where the join is and where the joined title ends. */
function joined(markdown: string): { text: string; start: number; join: number; end: number } | undefined {
  const lines = markdown.split('\n');
  let i = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  while (i < lines.length) {
    if (lines[i] === '') { i++; continue; }
    if (lines[i]?.startsWith(':::part')) {
      const close = lines.indexOf(':::', i + 1);
      if (close < 0) return undefined;
      i = close + 1;
      continue;
    }
    break;
  }
  const head = lines[i];
  if (!head?.startsWith('# ')) return undefined;
  let j = i + 1;
  while (lines[j] === '') j++;
  const para = lines[j];
  if (!para || !/^[\p{L}\p{N}]/u.test(para) || (lines[j + 1] ?? '') !== '') return undefined;
  const attrs = ATTRS.exec(head)?.[0] ?? '';
  const before = lines.slice(0, i).join('\n') + (i > 0 ? '\n' : '');
  const title = head.slice(0, head.length - attrs.length);
  const text = `${before}${title}${para}${attrs}\n${lines.slice(j + 1).join('\n')}`;
  const start = before.length + 2;
  const join = before.length + title.length;
  return { text, start, join, end: join + para.length };
}

describe('the guide\'s chapters with their first paragraph joined to the title (#1864)', () => {
  let chapters: string[] = [];
  let config: PostextConfig = {};
  let resources: Resource[] = [];
  const build = (text: string): VDTDocument => buildDocument({ markdown: text, resources, editing: true }, config, createMeasurementCache());
  beforeAll(async () => {
    await initMathEngine();
    const guide = await loadPostextGuide('en');
    chapters = guide.chapters.map((c) => c.markdown);
    config = guide.config;
    resources = guide.resources;
  }, 120_000);

  it('keeps a caret on a line of the band at every offset of the joined title', () => {
    const lost: string[] = [];
    let banded = 0;
    for (const [n, markdown] of chapters.entries()) {
      const found = joined(markdown);
      if (!found) continue;
      const doc = build(found.text);
      const band = doc.pages.find((p) => p.role === 'opener')?.openerBand;
      if (!band) continue;
      banded++;
      const title = band.blocks.find((b) => b.kind === 'text' && b.sourceMap && b.sourceStart! <= found.start && found.end <= b.sourceEnd!);
      if (!title || title.kind !== 'text') {
        lost.push(`chapter ${n + 1}: no title with a map`);
        continue;
      }
      const pitch = title.lines.length > 1 ? Math.abs(title.lines[1]!.baselineY - title.lines[0]!.baselineY) : title.bbox.height;
      for (let offset = found.start; offset <= found.end; offset++) {
        const c = caretRect(doc, offset);
        const length = c ? Math.hypot(c.to.x - c.from.x, c.to.y - c.from.y) : Infinity;
        if (!c || !c.blockId.startsWith('band') || length > pitch * 1.5) lost.push(`chapter ${n + 1}, offset ${offset}`);
      }
      // The join: right after the title's last letter, on its line.
      const join = caretRect(doc, found.join)!;
      const last = caretRect(doc, found.join - 1)!;
      expect(join.from.y, `chapter ${n + 1}`).toBeCloseTo(last.from.y, 6);
      expect(join.from.x, `chapter ${n + 1}`).toBeGreaterThan(last.from.x);
    }
    expect(banded).toBeGreaterThanOrEqual(8);
    expect(lost.slice(0, 10)).toEqual([]);
  }, 300_000);
});
