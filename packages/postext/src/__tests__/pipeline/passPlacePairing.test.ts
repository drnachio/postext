// #1847: after a paragraph cut in two or two joined (#1813), a build with
// tapes pairs the blocks after the edit with those of the build before,
// their places in the source moved by the edit. Some blocks keep places of
// their own that no page holds: the character an index mark or an anchor
// is attached to, the ranges of inline code, the lines of a listing. Moved
// like the rest, every pass still starts from a checkpoint before the
// edit, and the document is the one a build without tapes gives.

import { describe, expect, it } from 'vitest';
import { buildDocument, createLayoutTapes } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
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
const config = { page: { width: pt(360), height: pt(480), margins: { top: pt(36), bottom: pt(36), left: pt(36), right: pt(36) } } } as PostextConfig;
const para = (n: number) => `Paragraph ${n} with enough words in it to run over several lines of a narrow column, and then a few more to be sure of it. `.repeat(3).trim();

/** What a block after the edit keeps besides its text, by kind. */
const KINDS: { name: string; block: (n: number) => string }[] = [
  { name: 'an index mark', block: (n) => `${para(n)} A term:index[term ${n}] filed in the index.` },
  { name: 'an anchor', block: (n) => `${para(n)} A place :anchor{#place-${n}} to refer to.` },
  { name: 'inline code', block: (n) => `${para(n)} Written as \`code ${n}\` in the line.` },
  { name: 'a listing', block: (n) => `\`\`\`\nlisting ${n}\nits second line\n\`\`\`` },
];

/** A chapter of `count` paragraphs with a heading every ten, and from
 *  `from` on a block of `kind` every fifth. */
function chapter(count: number, kind: (n: number) => string, from: number): string[] {
  const blocks = ['# A chapter'];
  for (let i = 0; i < count; i++) {
    if (i > 0 && i % 10 === 0) blocks.push(`## Section ${i / 10}`);
    blocks.push(i >= from && i % 5 === 0 ? kind(i) : para(i));
  }
  return blocks;
}

/** `blocks` with block `at` cut in two at the space nearest its middle. */
function cut(blocks: string[], at: number): string[] {
  const text = blocks[at]!;
  const space = text.indexOf(' ', Math.floor(text.length / 2));
  return [...blocks.slice(0, at), text.slice(0, space), text.slice(space + 1), ...blocks.slice(at + 1)];
}

function both(blocks: string[], tapes: ReturnType<typeof createLayoutTapes>) {
  const markdown = blocks.join('\n\n');
  const plain = JSON.stringify(buildDocument({ markdown, editing: true }, config, createMeasurementCache()));
  const taped = JSON.stringify(buildDocument({ markdown, editing: true }, config, createMeasurementCache(), { tapes }));
  return { plain, taped, stats: tapes.stats };
}

describe('Enter and a join before blocks that keep places of their own', () => {
  for (const { name, block } of KINDS) {
    it(`start every pass from a checkpoint before the edit (${name} after it)`, () => {
      const whole = chapter(90, block, 70);
      const at = whole.indexOf(para(66));
      expect(at).toBeGreaterThan(0);
      const tapes = createLayoutTapes();
      both(whole, tapes);
      for (const blocks of [cut(whole, at), whole]) {
        const built = both(blocks, tapes);
        expect(built.taped).toBe(built.plain);
        expect(built.stats.reasons.filter((r) => r !== '')).toEqual([]);
        for (const start of built.stats.startedAt) expect(start).toBeGreaterThan(30);
      }
    });
  }
});
