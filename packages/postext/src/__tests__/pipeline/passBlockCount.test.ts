// #1813: a paragraph cut in two, two joined, a block added or taken out.
// The number of content blocks changes, and with it the number of every
// block after the edit: the passes still start from the last checkpoint
// before it, and the document is the one a build without tapes gives.
//
// #1824: such a pass rejoins the pass before it past the edit, as a pass
// after a letter does, and takes that pass's pages with the numbers their
// blocks have now; a host that holds the document before is sent those
// pages by their place.

import { describe, expect, it } from 'vitest';
import { buildDocument, createLayoutTapes } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { movesMadeOn } from '../../pipeline/build/passMade.js';
import { bothSpent, canRenumber, renumberCopy, renumberMade, undoRenumbering } from '../../pipeline/build/passRenumber.js';
import { sameHintReads, type Pairing, type PassSetup } from '../../pipeline/build/passSetups.js';
import { applyDocumentPatch, makeDocumentPatch, sentWhole } from '../../worker/docPatch.js';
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

describe('a pass after the number of blocks changed rejoins the pass before', () => {
  const config = { page } as PostextConfig;
  const build = (blocks: string[], tapes?: ReturnType<typeof createLayoutTapes>) => buildDocument({ markdown: blocks.join('\n\n'), editing: true }, config, createMeasurementCache(), tapes ? { tapes } : undefined);

  it('past a paragraph cut in two and past the two joined again, and takes the pages after it', () => {
    const whole = chapter(120);
    const tapes = createLayoutTapes();
    const pages = build(whole, tapes).pages.length;
    for (const at of [30, 61]) {
      const halves = build(cut(whole, at), tapes);
      expect(JSON.stringify(halves), `cut at ${at}`).toBe(JSON.stringify(build(cut(whole, at))));
      expect(tapes.stats.rejoinedAt[0], `cut at ${at}`).toBeGreaterThan(at);
      expect(tapes.stats.pagesTaken[0], `cut at ${at}`).toBeGreaterThan(pages / 4);
      // A letter in the second half: the pass starts before it and
      // rejoins after it, in the numbers the cut left.
      const typed = cut(whole, at);
      typed[at + 1] = `${typed[at + 1]} and more`;
      expect(JSON.stringify(build(typed, tapes)), `letter after the cut at ${at}`).toBe(JSON.stringify(build(typed)));
      expect(tapes.stats.rejoinedAt[0], `letter after the cut at ${at}`).toBeGreaterThan(at);
      const joined = build(whole, tapes);
      expect(JSON.stringify(joined), `join at ${at}`).toBe(JSON.stringify(build(whole)));
      expect(tapes.stats.rejoinedAt[0], `join at ${at}`).toBeGreaterThan(at);
      expect(tapes.stats.pagesTaken[0], `join at ${at}`).toBeGreaterThan(pages / 4);
    }
  });

  it('sends a host the pages after the cut by their place, their blocks to be given other numbers', () => {
    // One pass a build: its pages are the pages of the pass that rejoined.
    const onePass = { page, headings: { balancing: { enabled: false } } } as PostextConfig;
    const one = (blocks: string[], tapes: ReturnType<typeof createLayoutTapes>) => buildDocument({ markdown: blocks.join('\n\n'), editing: true }, onePass, createMeasurementCache(), { tapes });
    const whole = chapter(120);
    const tapes = createLayoutTapes();
    const first = one(whole, tapes);
    let sent = sentWhole(first, 1);
    let held = structuredClone(first);
    let seq = 1;
    for (const blocks of [cut(whole, 30), whole, cut(whole, 61)]) {
      const doc = one(blocks, tapes);
      const patch = structuredClone(makeDocumentPatch(doc, sent));
      sent = { seq: ++seq, pages: [...doc.pages], blocks: [...doc.blocks] };
      held = applyDocumentPatch(patch, held);
      expect(JSON.stringify(held), `${blocks.length} blocks`).toBe(JSON.stringify(doc));
      // The pages after the cut cross as a number, with a move that gives
      // their blocks the numbers of now.
      expect(tapes.stats.pagesTaken[0], `${blocks.length} blocks`).toBeGreaterThan(2);
      expect(patch.pages.filter((p) => typeof p === 'number').length, `${blocks.length} blocks`).toBeGreaterThanOrEqual(tapes.stats.pagesTaken[0]!);
      expect(patch.moves.some((m) => m.list.some((move) => move.blocks !== undefined) && m.pages.length > 0), `${blocks.length} blocks`).toBe(true);
    }
  });

  it('gives made pages the numbers of now in place, tells it against each, and takes both back', () => {
    const doc = build(chapter(60));
    const was = JSON.stringify(doc.pages);
    const last = doc.pages[doc.pages.length - 1]!;
    // Blocks 12 and 13 were made one: every block after them is one less.
    const made = doc.blocks.find((b) => b.contentIndex === 13)!;
    const n = Number(/^block-(\d+)/.exec(made.id)![1]);
    const r = { cut: 12, tail: 14, shift: -1, idCut: n - 1, idTail: n + 1, idShift: -1 };
    const pages = doc.pages.slice(-2);
    expect(canRenumber(doc.pages, r)).toBe(false);
    expect(canRenumber(pages, r)).toBe(true);
    const copy = structuredClone(pages);
    const told = renumberMade(pages, r);
    expect(JSON.stringify(doc.pages)).not.toBe(was);
    expect(movesMadeOn(last)).toEqual([{ at: 0, delta: 0, blocks: r }]);
    // A host's copy of the pages, given the same numbers.
    const seen = new Set<object>();
    for (const page of copy) renumberCopy(page, r, seen);
    expect(JSON.stringify(copy)).toBe(JSON.stringify(pages));
    const blocks = JSON.stringify(pages).match(/"contentIndex":\d+/g)!.map((text) => Number(text.slice(15)));
    expect(Math.max(...blocks)).toBe(59);
    expect(undoRenumbering([told])).toBe(true);
    expect(JSON.stringify(doc.pages)).toBe(was);
    expect(movesMadeOn(last) ?? []).toEqual([]);
    // Frozen since (the checks freeze the pages a pass takes): nothing is
    // put back, and the caller is told.
    const again = renumberMade(pages, r);
    const given = JSON.stringify(doc.pages);
    for (const column of last.columns) for (const block of column.blocks) Object.freeze(block);
    expect(undoRenumbering([again])).toBe(false);
    expect(JSON.stringify(doc.pages)).toBe(given);
  });

  it('reads a gap owed after a block as spent once another block was placed, whichever block it names', () => {
    // Only the block placed next asks for the gap: `afterIdx === idx - 1`.
    const at = { live: 41, old: 40 };
    expect(bothSpent(20, 12, 'afterIdx', at)).toBe(true);
    // Owed to the block about to be placed, in either pass: not spent.
    expect(bothSpent(40, 12, 'afterIdx', at)).toBe(false);
    expect(bothSpent(20, 39, 'afterIdx', at)).toBe(false);
    // Any other member is compared as the number it is.
    expect(bothSpent(20, 12, 'contentIndex', at)).toBe(false);
  });

  it('leaves the pages of the build before as they were when the build does not end', () => {
    const whole = chapter(120);
    const tapes = createLayoutTapes();
    const before = build(whole, tapes);
    const was = JSON.stringify(before);
    // The first pass of four rejoins the pass before at block 42 and gives
    // the pages it takes the numbers of now; the build is cancelled in a
    // pass after it (a pass asks before each block).
    for (const calls of [70, 200]) {
      let asked = 0;
      expect(() => buildDocument({ markdown: cut(whole, 30).join('\n\n'), editing: true }, config, createMeasurementCache(), { tapes, shouldCancel: () => ++asked > calls })).toThrow();
      expect(JSON.stringify(before), `cancelled after ${calls} blocks`).toBe(was);
    }
    // The next build pairs with the build before the cancelled ones.
    expect(JSON.stringify(build(cut(whole, 61), tapes))).toBe(JSON.stringify(build(cut(whole, 61))));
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
    expect(sameHintReads(before, { captionUnder: new Set(), balanceExtraPx: new Map([[9, 25.5]]) }, pairing(0)).same).toBe(0);
    expect(sameHintReads(before, { captionUnder: new Set() }, pairing(0)).same).toBe(2);
  });

  it('stops at the first read that names a block from the cut on when the number of blocks changed', () => {
    const caps = () => new Map([[12, { lines: 30 }], [31, { lines: 14 }]]);
    const before = setup({ caps: caps() }, [['caps', 5], ['caps', 12], ['caps', 31], ['caps', 33]]);
    expect(sameHintReads(before, { caps: caps() }, pairing(0))).toEqual({ same: 4, last: -1 });
    // Block 31 is block 32 now: what the pass before read at 31 says
    // nothing of this pass.
    expect(sameHintReads(before, { caps: caps() }, pairing(1)).same).toBe(2);
  });
});
