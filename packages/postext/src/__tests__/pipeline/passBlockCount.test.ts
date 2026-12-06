// #1813: a paragraph cut in two, two joined, a block added or taken out.
// The number of content blocks changes, and with it the number of every
// block after the edit: the passes still start from the last checkpoint
// before it, and the document is the one a build without tapes gives.

import { describe, expect, it } from 'vitest';
import { buildDocument, createLayoutTapes } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { sameHintReads, type Pairing, type PassSetup } from '../../pipeline/build/passSetups.js';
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
const para = (n: number) => `Paragraph ${n} with enough words in it to run over several lines of a narrow column, and then a few more to be sure of it. `.repeat(3).trim();
const chapter = (paragraphs: number) => ['# A chapter', ...Array.from({ length: paragraphs }, (_, i) => para(i))];

function both(blocks: string[], config: PostextConfig, tapes: ReturnType<typeof createLayoutTapes>) {
  const markdown = blocks.join('\n\n');
  const plain = JSON.stringify(buildDocument({ markdown, editing: true }, config, createMeasurementCache()));
  const taped = JSON.stringify(buildDocument({ markdown, editing: true }, config, createMeasurementCache(), { tapes }));
  return { plain, taped, stats: tapes.stats };
}

/** `blocks` with block `at` cut in two at the space nearest its middle. */
function cut(blocks: string[], at: number): string[] {
  const text = blocks[at]!;
  const space = text.indexOf(' ', Math.floor(text.length / 2));
  return [...blocks.slice(0, at), text.slice(0, space), text.slice(space + 1), ...blocks.slice(at + 1)];
}

describe('a build with tapes after the number of blocks changed', () => {
  it('starts each pass from a checkpoint before a paragraph cut in two, and before the two joined again', () => {
    const config = { page } as PostextConfig;
    const whole = chapter(120);
    const tapes = createLayoutTapes();
    both(whole, config, tapes);
    // The first cut leaves a pass fewer than the build before had, and
    // that build is done again from its first block.
    const first = both(cut(whole, 100), config, tapes);
    expect(first.taped).toBe(first.plain);
    expect(first.stats.reasons).not.toContain('the number of blocks changed');
    expect(both(whole, config, tapes).taped).toBe(first.plain === '' ? '' : both(whole, config, createLayoutTapes()).plain);
    for (const at of [70, 110, 60]) {
      const halves = both(cut(whole, at), config, tapes);
      expect(halves.taped, `cut at ${at}`).toBe(halves.plain);
      expect(halves.stats.reasons, `cut at ${at}`).not.toContain('the number of blocks changed');
      expect(halves.stats.startedAt[0], `cut at ${at}`).toBeGreaterThan(30);
      // Every block after the cut has another number: the pass places them all.
      expect(halves.stats.rejoinedAt.filter((b) => b !== undefined)).toEqual([]);
      expect(halves.stats.apartAt[0]).toBe('the number of blocks changed');

      const joined = both(whole, config, tapes);
      expect(joined.taped, `join at ${at}`).toBe(joined.plain);
      expect(joined.stats.reasons, `join at ${at}`).not.toContain('the number of blocks changed');
      expect(joined.stats.startedAt[0], `join at ${at}`).toBeGreaterThan(30);
    }
  });

  it('gives the pages a build without tapes gives after a letter early in the chapter and then a cut late in it', () => {
    const config = { page } as PostextConfig;
    let blocks = chapter(80);
    const tapes = createLayoutTapes();
    both(blocks, config, tapes);
    // The letter moves every place after it: the pages after it are taken
    // from the build before, and the checkpoints that hold them are that
    // build's.
    blocks[4] = `${blocks[4]}x`;
    const letter = both(blocks, config, tapes);
    expect(letter.taped).toBe(letter.plain);
    expect(Math.max(...letter.stats.pagesTaken)).toBeGreaterThan(0);
    for (const at of [70, 40, 72, 20]) {
      const before = blocks;
      blocks = cut(blocks, at);
      expect(both(blocks, config, tapes).taped, `cut at ${at}`).toBe(both(blocks, config, createLayoutTapes()).plain);
      blocks[at] = `${blocks[at]} and a word`;
      expect(both(blocks, config, tapes).taped, `letter after the cut at ${at}`).toBe(both(blocks, config, createLayoutTapes()).plain);
      blocks = before;
      expect(both(blocks, config, tapes).taped, `join at ${at}`).toBe(both(blocks, config, createLayoutTapes()).plain);
    }
  });

  it('gives the same pages in two balanced columns with headings, lists, a box and notes written after the edit', () => {
    const config = { page, layout: { layoutType: 'double' } } as PostextConfig;
    const whole = [
      '# A chapter', ...Array.from({ length: 10 }, (_, i) => para(i)), '## A section', para(11), '- one\n- two\n- three',
      'Text with a note[^a] and another[^b], in a paragraph long enough to be cut in two between its words and still leave two paragraphs of a line or more each.',
      ':::callout\nA box with a paragraph of its own, which the edit may come before or after, and which is long enough to be cut in two as well.\n:::',
      '## Another', ...Array.from({ length: 40 }, (_, i) => para(20 + i)),
      '[^a]: The first note, long enough to take two lines at the foot of its column.\n[^b]: The second.',
    ];
    const tapes = createLayoutTapes();
    expect(both(whole, config, tapes).taped).toBe(both(whole, config, createLayoutTapes()).plain);
    for (const at of [45, 30, 14, 8, 50, 3]) {
      const halves = both(cut(whole, at), config, tapes);
      expect(halves.taped, `cut at block ${at}`).toBe(halves.plain);
      const joined = both(whole, config, tapes);
      expect(joined.taped, `join at block ${at}`).toBe(joined.plain);
    }
    // A block added, and taken out again; two taken out at once.
    const more = [...whole.slice(0, 40), 'A new paragraph between two others.', ...whole.slice(40)];
    const added = both(more, config, tapes);
    expect(added.taped).toBe(added.plain);
    const fewer = [...whole.slice(0, 33), ...whole.slice(35)];
    const removed = both(fewer, config, tapes);
    expect(removed.taped).toBe(removed.plain);
  });
});

describe('the hints of two passes compared', () => {
  const pairing = (shift: number): Pairing => ({
    at: 100, delta: shift === 0 ? 1 : 2, pairs: new Map(), changed: [18], tracksBefore: () => false, tracksNow: () => false,
    shift, cut: 18, tail: 19, counts: [40, 40 + shift],
  });
  const setup = (hints: Record<string, unknown>, hintReads: PassSetup['hintReads']): PassSetup => ({ roots: { hints }, body: '', tracks: () => false, hintReads });

  it('counts no read as the same when the pass before was not given a collection this pass is', () => {
    // The pass before read nothing of `balanceExtraPx`: it had none. What
    // it would have asked of this one is not known.
    const before = setup({ captionUnder: new Set() }, [['captionUnder', 3], ['captionUnder', 9]]);
    expect(sameHintReads(before, { captionUnder: new Set(), balanceExtraPx: new Map([[9, 25.5]]) }, pairing(0))).toBe(0);
    expect(sameHintReads(before, { captionUnder: new Set() }, pairing(0))).toBe(2);
  });

  it('stops at the first read that names a block from the cut on when the number of blocks changed', () => {
    const caps = () => new Map([[12, { lines: 30 }], [31, { lines: 14 }]]);
    const before = setup({ caps: caps() }, [['caps', 5], ['caps', 12], ['caps', 31], ['caps', 33]]);
    expect(sameHintReads(before, { caps: caps() }, pairing(0))).toBe(4);
    // Block 31 is block 32 now: what the pass before read at 31 says
    // nothing of this pass.
    expect(sameHintReads(before, { caps: caps() }, pairing(1))).toBe(2);
  });
});
