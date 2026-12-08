// #1866: a chapter with floated comic strips, a paragraph cut in two and
// joined again before them and between them. The pass rejoins the pass
// before past the edit and takes its pages, as in a chapter without
// strips (#1813, #1824): the strips' sources (their attributes, `::panel`
// lines, script keys and text panels) pair across the edit, and the lever
// of a paragraph that resumes under a strip's band is read as its block's.

import { describe, expect, it } from 'vitest';
import { buildDocument, createLayoutTapes } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { leverBlock } from '../../pipeline/build/passRenumber.js';
import { balanceKey, flexFigureKey, flexFloatKey } from '../../pipeline/columns/columnBalancing.js';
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
const page = { width: pt(360), height: pt(480), margins: { top: pt(36), bottom: pt(36), left: pt(36), right: pt(36) } };
const config = { page } as PostextConfig;
const para = (n: number) => `Paragraph ${n} with enough words in it to run over several lines of a narrow column, and then a few more to be sure of it. `.repeat(3).trim();

/** A floated strip of two lettered panels. */
const strip = (n: number) => `:::strip{split="* | *" aspect=2.5 placement=top caption="Strip ${n}."}\n::panel\nana{at=top-start}: Hello ${n}!\n::panel\nbo: Bye.\n:::`;
/** A strip with a text panel. */
const textStrip = `:::strip{split="* | *" aspect=2.5}\n::panel{text}\nThe strip says this.\n::panel\nana: Hello!\n:::`;

/** A heading, paragraphs, and the strips among them: 0 the heading, 1–30
 *  paragraphs, 31 a strip, 32–61 paragraphs, 62 a text strip (its text
 *  panel's paragraph 63), then paragraphs, a strip and paragraphs. */
const chapter = (): string[] => [
  '# A chapter',
  ...Array.from({ length: 30 }, (_, i) => para(i)),
  strip(1),
  ...Array.from({ length: 30 }, (_, i) => para(30 + i)),
  textStrip,
  ...Array.from({ length: 30 }, (_, i) => para(60 + i)),
  strip(2),
  ...Array.from({ length: 30 }, (_, i) => para(90 + i)),
];

/** `blocks` with block `at` cut in two at the space nearest its middle. */
function cut(blocks: string[], at: number): string[] {
  const text = blocks[at]!;
  const space = text.indexOf(' ', Math.floor(text.length / 2));
  return [...blocks.slice(0, at), text.slice(0, space), text.slice(space + 1), ...blocks.slice(at + 1)];
}

const build = (blocks: string[], tapes?: ReturnType<typeof createLayoutTapes>) =>
  buildDocument({ markdown: blocks.join('\n\n'), editing: true }, config, createMeasurementCache(), tapes ? { tapes } : undefined);

describe('a pass after Enter in a chapter with comic strips', () => {
  it('pairs the setups before the strips, between them and past the text strip, and gives the pages of a build without tapes', () => {
    const whole = chapter();
    const tapes = createLayoutTapes();
    const pages = build(whole, tapes).pages.length;
    for (const at of [20, 45, 75]) {
      const halves = build(cut(whole, at), tapes);
      expect(JSON.stringify(halves), `cut at ${at}`).toBe(JSON.stringify(build(cut(whole, at))));
      // (Was: ‘contentSetup.dropCapTable changed’, and every pass from block 0.)
      expect(tapes.stats.reasons.join(), `cut at ${at}`).not.toMatch(/changed/);
      const joined = build(whole, tapes);
      expect(JSON.stringify(joined), `join at ${at}`).toBe(JSON.stringify(build(whole)));
      expect(tapes.stats.reasons.join(), `join at ${at}`).not.toMatch(/changed/);
      // Past the first strip, the pass rejoins the pass before after the
      // edit and takes its pages. (Before it, as in a chapter without
      // strips, the pass before left no checkpoint to rejoin past it.)
      if (at < 31) continue;
      for (const blocks of [cut(whole, at), whole]) {
        build(blocks, tapes);
        expect(tapes.stats.rejoinedAt[0], `${blocks.length} blocks, edit at ${at}`).toBeGreaterThan(at);
        expect(tapes.stats.pagesTaken[0], `${blocks.length} blocks, edit at ${at}`).toBeGreaterThan(pages / 4);
      }
    }
  });

  it('starts from a checkpoint before an edit past the strips', () => {
    const whole = chapter();
    const tapes = createLayoutTapes();
    build(whole, tapes);
    build(cut(whole, 75), tapes);
    // (Was 0: the lever of the paragraph that resumes under the first
    // strip's band read as a block after the edit.)
    expect(Math.min(...tapes.stats.startedAt)).toBeGreaterThan(31);
  });
});

describe('the block a balancing lever names', () => {
  it('is the block of a block\'s lever, of a part of it, and of its inline picture', () => {
    expect(leverBlock(balanceKey(14, 0))).toBe(14);
    expect(leverBlock(balanceKey(14, 1))).toBe(14);
    expect(leverBlock(flexFigureKey(14))).toBe(14);
  });

  it('is none for a floated picture', () => {
    expect(leverBlock(flexFloatKey('comic:14'))).toBeUndefined();
  });
});
