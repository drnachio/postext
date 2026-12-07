// #1847: `warnings: false` leaves out the checks that only make content
// warnings. A whole build that is only painted takes it; its pages and
// blocks are those of a build with the checks.

import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../index.js';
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
const para = (n: number) => `Paragraph ${n} with enough words in it to run over several lines of a narrow column. `.repeat(3).trim();

/** A chapter that draws warnings: a reference to nothing, a word longer
 *  than the column, an anchor named twice. */
const markdown = [
  '# A chapter',
  ...Array.from({ length: 30 }, (_, i) => para(i)),
  `See :ref[nothing-here] and :anchor{#twice} then :anchor{#twice} again.`,
  `A word ${'x'.repeat(120)} too long for the line.`,
  ...Array.from({ length: 10 }, (_, i) => para(30 + i)),
].join('\n\n');

describe('a build without its content warnings', () => {
  for (const editing of [false, true]) {
    it(`lays out the same pages${editing ? ' while editing' : ''}`, () => {
      const warned = buildDocument({ markdown, editing }, config, createMeasurementCache());
      const painted = buildDocument({ markdown, editing }, config, createMeasurementCache(), { warnings: false });
      expect(warned.contentWarnings?.length ?? 0).toBeGreaterThan(0);
      expect(painted.contentWarnings ?? []).toEqual([]);
      expect(JSON.stringify(painted.pages)).toBe(JSON.stringify(warned.pages));
      expect(JSON.stringify(painted.blocks)).toBe(JSON.stringify(warned.blocks));
    });
  }
});
