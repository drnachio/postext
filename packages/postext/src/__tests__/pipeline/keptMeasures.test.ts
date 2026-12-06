// #1824: a block's measure is kept from one placement pass to the next,
// and taken again only while what it read is the same.

import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { buildDocument } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { ContentBlock } from '../../parse/index.js';
import { parseInlineSnippetSpans } from '../../parse/inlineSnippet.js';
import { deriveCalloutResolvedConfig } from '../../pipeline/callouts/calloutLayout/plan.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { measureKept } from '../../pipeline/blocks/measureContentBlock/kept.js';
import { flowIsAsked, leftTheFlow, noted } from '../../pipeline/blocks/measureContentBlock/flowReads.js';
import type { BlockMeasureContext, MeasureContentBlockOptions, MeasuredContentBlock } from '../../pipeline/blocks/measureContentBlock/types.js';
import { withPassTape } from '../../pipeline/build/passTape.js';
import type { PostextConfig, Resource } from '../../types.js';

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

const block = (text: string): ContentBlock => ({ type: 'paragraph', text }) as unknown as ContentBlock;

/** A measure that counts its calls and answers with one line of one word. */
function counter(reads?: (ctx: BlockMeasureContext) => void) {
  const out = {
    calls: 0,
    measure(rawBlock: ContentBlock, blockIdx: number, columnWidth: number, ctx: BlockMeasureContext, _opts?: MeasureContentBlockOptions): MeasuredContentBlock {
      out.calls++;
      reads?.(ctx);
      return {
        kind: 'paragraph',
        contentBlock: rawBlock,
        measured: { lines: [{ bbox: { x: 0, y: 0, width: columnWidth, height: 12 }, segments: [{ text: `word ${blockIdx}` }] }] },
        prefixLen: 0,
        absoluteSourceMap: [0, 1, 2],
      } as unknown as MeasuredContentBlock;
    },
  };
  return out;
}

function setup() {
  const cache = createMeasurementCache();
  const blocks = [block('one'), block('two'), block('three')];
  /** A context a pass would make: every member a new object. */
  const ctx = (over: Record<string, unknown> = {}): BlockMeasureContext => ({
    contentBlocks: blocks,
    cache,
    bodyOffset: 0,
    source: 'one\n\ntwo\n\nthree',
    resolved: { bodyText: { fontSize: { value: 10, unit: 'pt' } } },
    headingNumbers: ['1', '', ''],
    floatedIds: new Set<string>(),
    leftFlow: new Set<number>(),
    dropCapNotes: new Map(),
    ...over,
  }) as unknown as BlockMeasureContext;
  return { cache, blocks, ctx };
}

describe('a block measure kept from one pass to the next (#1824)', () => {
  // These count the measures made: not with every kept one made again
  // (POSTEXT_KEPT_MEASURES_CHECK, `keptMeasures.ts`).
  const check = (globalThis as { __postextKeptMeasuresCheck?: { again?: boolean } }).__postextKeptMeasuresCheck;
  const again = check?.again;
  beforeAll(() => {
    if (check) check.again = false;
  });
  afterAll(() => {
    if (check) check.again = again;
  });

  it('is taken by a pass whose context reads the same, as a copy of its own', () => {
    const { blocks, ctx } = setup();
    const m = counter();
    const first = withPassTape(() => measureKept(m.measure, blocks[0]!, 0, 200, ctx(), {}))!;
    const second = withPassTape(() => measureKept(m.measure, blocks[0]!, 0, 200, ctx(), {}))!;
    expect(m.calls).toBe(1);
    expect(second).toEqual(first);
    expect(second).not.toBe(first);
    expect(second.measured.lines[0]).not.toBe(first.measured.lines[0]);
    expect(second.measured.lines[0]!.bbox).not.toBe(first.measured.lines[0]!.bbox);
    expect(second.measured.lines[0]!.segments).not.toBe(first.measured.lines[0]!.segments);
    expect(second.absoluteSourceMap).not.toBe(first.absoluteSourceMap);
    // The words are shared: nothing writes to a placed word.
    expect(second.measured.lines[0]!.segments![0]).toBe(first.measured.lines[0]!.segments![0]);
  });

  it('is made again when the settings, the numbers or the blocks differ', () => {
    const { blocks, ctx } = setup();
    const m = counter();
    const measure = (c: BlockMeasureContext) => withPassTape(() => measureKept(m.measure, blocks[1]!, 1, 200, c, {}));
    measure(ctx());
    measure(ctx({ resolved: { bodyText: { fontSize: { value: 11, unit: 'pt' } } } }));
    expect(m.calls).toBe(2);
    measure(ctx({ headingNumbers: ['2', '', ''] }));
    expect(m.calls).toBe(3);
    measure(ctx({ floatedIds: new Set(['figure']) }));
    expect(m.calls).toBe(4);
    // A list of its own with the same blocks reads the same; another block
    // in it does not.
    measure(ctx({ contentBlocks: [...blocks] }));
    expect(m.calls).toBe(4);
    measure(ctx({ contentBlocks: [blocks[0], blocks[1], block('another')] }));
    expect(m.calls).toBe(5);
    measure(ctx({ source: 'another text' }));
    expect(m.calls).toBe(6);
    // Each of them was kept.
    measure(ctx());
    measure(ctx({ headingNumbers: ['2', '', ''] }));
    expect(m.calls).toBe(6);
  });

  it('is taken for a block a pass made again, which reads the same', () => {
    const { blocks, ctx } = setup();
    const m = counter();
    const first = withPassTape(() => measureKept(m.measure, blocks[2]!, 2, 200, ctx(), {}))!;
    // The setup of the next pass makes the last block again.
    const again = block('three');
    const second = withPassTape(() => measureKept(m.measure, again, 2, 200, ctx({ contentBlocks: [blocks[0], blocks[1], again] }), {}))!;
    expect(m.calls).toBe(1);
    expect(first.contentBlock).toBe(blocks[2]);
    expect(second.contentBlock).toBe(again);
    // And the pass after it another one.
    const third = block('three');
    expect(withPassTape(() => measureKept(m.measure, third, 2, 200, ctx({ contentBlocks: [blocks[0], blocks[1], third] }), {}))!.contentBlock).toBe(third);
    expect(m.calls).toBe(1);
    // One that reads otherwise is another block.
    const other = block('four');
    withPassTape(() => measureKept(m.measure, other, 2, 200, ctx({ contentBlocks: [blocks[0], blocks[1], other] }), {}));
    expect(m.calls).toBe(2);
  });

  it('tells widths, options and forced styles apart', () => {
    const { blocks, ctx } = setup();
    const m = counter();
    const measure = (width: number, opts: MeasureContentBlockOptions) => withPassTape(() => measureKept(m.measure, blocks[0]!, 0, width, ctx(), opts));
    measure(200, {});
    measure(210, {});
    measure(200, { looseness: 1 });
    measure(200, { looseness: 1, trackingEm: 0.005 });
    expect(m.calls).toBe(4);
    measure(200, { looseness: undefined });
    measure(200, { looseness: 1 });
    expect(m.calls).toBe(4);
    // A container makes the style it forces at every pass.
    measure(200, { styleOverride: { fontSizePx: 12 } as never });
    measure(200, { styleOverride: { fontSizePx: 12 } as never });
    expect(m.calls).toBe(5);
    measure(200, { styleOverride: { fontSizePx: 13 } as never });
    expect(m.calls).toBe(6);
  });

  it('is made again when a box it asked about has left the flow since', () => {
    const { blocks, ctx } = setup();
    const m = counter((c) => {
      if (flowIsAsked(c.leftFlow)) leftTheFlow(c.leftFlow, 1);
    });
    const measure = (left: number[]) => withPassTape(() => measureKept(m.measure, blocks[2]!, 2, 200, ctx({ leftFlow: new Set(left) }), {}));
    measure([]);
    measure([]);
    expect(m.calls).toBe(1);
    measure([1]);
    expect(m.calls).toBe(2);
    // Another box leaving the flow is nothing the measure read.
    measure([1, 0]);
    expect(m.calls).toBe(2);
    measure([0]);
    expect(m.calls).toBe(3);
  });

  it('is not kept when it leaves a note with the pass', () => {
    const { blocks, ctx } = setup();
    const m = counter((c) => {
      noted(c.dropCapNotes)!.set(0, { reason: 'noLetter' });
    });
    const one = ctx();
    const two = ctx();
    withPassTape(() => measureKept(m.measure, blocks[0]!, 0, 200, one, {}));
    withPassTape(() => measureKept(m.measure, blocks[0]!, 0, 200, two, {}));
    expect(m.calls).toBe(2);
    expect(two.dropCapNotes!.get(0)).toEqual({ reason: 'noLetter' });
  });

  it('is not kept outside a pass, nor with options that hold an object', () => {
    const { blocks, ctx } = setup();
    const m = counter();
    measureKept(m.measure, blocks[0]!, 0, 200, ctx(), {});
    measureKept(m.measure, blocks[0]!, 0, 200, ctx(), {});
    expect(m.calls).toBe(2);
    withPassTape(() => measureKept(m.measure, blocks[0]!, 0, 200, ctx(), { lineInsets: [] }));
    withPassTape(() => measureKept(m.measure, blocks[0]!, 0, 200, ctx(), { lineInsets: [] }));
    expect(m.calls).toBe(4);
  });

  it('counts the blocks the measure read on the tape of a pass that counts them', () => {
    const { blocks, ctx } = setup();
    const m = counter((c) => void c.contentBlocks[2]);
    // Kept by a pass that counts nothing: a pass that counts makes it again.
    withPassTape(() => measureKept(m.measure, blocks[0]!, 0, 200, ctx(), {}));
    for (const calls of [2, 2]) {
      withPassTape((tape) => {
        tape.recording = true;
        const counted = ctx({ contentBlocks: tape.counting(blocks) });
        tape.countsReads = true;
        measureKept(m.measure, blocks[0]!, 0, 200, counted, {});
        expect(m.calls).toBe(calls);
        expect(tape.readUpTo).toBe(2);
      });
    }
  });
});

describe('a build that keeps its measures (#1824)', () => {
  const pt = (value: number) => ({ value, unit: 'pt' as const });
  const page = { width: pt(360), height: pt(480), margins: { top: pt(36), bottom: pt(36), left: pt(36), right: pt(36) } };
  const para = (n: number) => `Paragraph ${n} with enough words in it to run over several lines of a narrow column, and then a few more to be sure of it. `.repeat(2 + (n % 3)).trim();
  const chapter = (): string => {
    const blocks = ['# A chapter'];
    for (let i = 0; i < 60; i++) {
      if (i % 9 === 4) blocks.push(`## Section ${i}`);
      if (i % 13 === 6) blocks.push('- one\n- two\n- three');
      if (i % 17 === 8) blocks.push(`Text with a note[^n${i}] in a paragraph of its own.\n\n[^n${i}]: The note ${i}, at the foot of its column.`);
      if (i % 19 === 3) blocks.push(':::note\nA box with a paragraph in it.\n:::');
      blocks.push(para(i));
    }
    return blocks.join('\n\n');
  };

  it('gives the document a build that measures every block at every pass gives', () => {
    const flags = globalThis as { __postextNoKeptMeasures?: boolean };
    for (const config of [{ page }, { page, layout: { layoutType: 'double' } }] as PostextConfig[]) {
      let passes = 0;
      const kept = JSON.stringify(buildDocument({ markdown: chapter(), editing: true }, config, createMeasurementCache(), { onPass: () => void passes++ }));
      flags.__postextNoKeptMeasures = true;
      try {
        expect(kept).toBe(JSON.stringify(buildDocument({ markdown: chapter(), editing: true }, config, createMeasurementCache())));
      } finally {
        flags.__postextNoKeptMeasures = false;
      }
      if (config.layout) expect(passes).toBeGreaterThan(1);
    }
  });
});

describe('what a box and a table read once (#1824)', () => {
  const pt = (value: number) => ({ value, unit: 'pt' as const });
  const page = { width: pt(360), height: pt(480), margins: { top: pt(36), bottom: pt(36), left: pt(36), right: pt(36) } };

  it('derives the settings of a box once for a style, and for a style made again that reads the same', () => {
    const resolved = resolveAllConfig({ page } as PostextConfig);
    const style = resolved.calloutStyles[0]!;
    const derived = deriveCalloutResolvedConfig(resolved, style);
    expect(derived).not.toBe(resolved);
    expect(deriveCalloutResolvedConfig(resolved, style)).toBe(derived);
    // A box the build makes gets its style at every pass.
    expect(deriveCalloutResolvedConfig(resolved, { ...style, body: { ...style.body }, lists: { ...style.lists } })).toBe(derived);
    const larger = deriveCalloutResolvedConfig(resolved, { ...style, body: { ...style.body, fontSize: pt(14) } });
    expect(larger).not.toBe(derived);
    expect(larger.bodyText.fontSize).toEqual(pt(14));
    expect(derived.bodyText.fontSize).toEqual(style.body.fontSize);
    // Other settings derive their own.
    expect(deriveCalloutResolvedConfig(resolveAllConfig({ page } as PostextConfig), style)).not.toBe(derived);
    // Nothing writes to what every box of the style reads.
    expect(Object.isFrozen(derived.bodyText)).toBe(true);
  });

  it('reads the text of a cell or a caption once', () => {
    const spans = parseInlineSnippetSpans('**Bold** and *italic* in a cell');
    expect(spans.map((s) => s.text).join('')).toBe('Bold and italic in a cell');
    expect(parseInlineSnippetSpans('**Bold** and *italic* in a cell')).toBe(spans);
    expect(Object.isFrozen(spans) && Object.isFrozen(spans[0])).toBe(true);
    // A caption reads its citations, a cell does not; `++` underlines only
    // where the body's does.
    const cited = parseInlineSnippetSpans('As in [@knuth] and ++here++', { citations: true });
    expect(cited.some((s) => s.citation)).toBe(true);
    expect(parseInlineSnippetSpans('As in [@knuth] and ++here++').some((s) => s.citation)).toBe(false);
    expect(parseInlineSnippetSpans('As in [@knuth] and ++here++', { citations: true, plusUnderline: true })).not.toBe(cited);
  });

  it('measures the cells of a table set in the text, or in a box, through the cache', () => {
    const table: Resource = {
      id: 'prices', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0,
      caption: 'The prices of *this* year',
      table: { model: { headerRowCount: 1, rows: [[{ content: 'Item', isHeader: true }, { content: 'Price', isHeader: true }], [{ content: 'A **widget** of some length' }, { content: '129' }]] } },
      placement: { position: 'here' },
    };
    for (const markdown of ['Before.\n\n::resource{id="prices"}\n\nAfter.', 'Before.\n\n:::note\nIn a box.\n\n::resource{id="prices"}\n:::\n\nAfter.']) {
      const cache = createMeasurementCache();
      const snippets = () => [...cache._blocks.keys()].filter((key) => key.startsWith('S')).length;
      const first = buildDocument({ markdown, resources: [table] }, { page } as PostextConfig, cache);
      expect(first.blocks.some((b) => b.resourceBlock?.table)).toBe(true);
      const kept = snippets();
      expect(kept).toBeGreaterThanOrEqual(4);
      // The second build takes every cell from the cache, and reads as the first.
      expect(JSON.stringify(buildDocument({ markdown, resources: [table] }, { page } as PostextConfig, cache))).toBe(JSON.stringify(first));
      expect(snippets()).toBe(kept);
    }
  });
});
