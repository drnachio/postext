// #1829: a mark that prints nothing (`:index{…}`) at the start or at the
// end of a block of running text is part of that block's Markdown. The
// caret at any of its offsets stands in that block: at the start of its
// first line for a mark that opens it, at the end of its last line for
// one that closes it. Never in the block before or after.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { blockAt, caretRect } from '../../geometry/index.js';
import { parseMarkdown } from '../../parse/index.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: s.length * 7 }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const config: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};

const MARK = ':index{term="Knuth–Plass line breaking"}';
const BEFORE = '## Boxes, glue and penalties\n\n';
const AFTER = '\n\n## The heading after\n\nAnd a paragraph.\n';

/** A block of running text, the mark at its start and at its end. */
const BLOCKS: Record<string, { open: string; close: string; text: string }> = {
  paragraph: { open: '', close: '', text: 'The algorithm sees a paragraph as boxes and glue.' },
  heading: { open: '### ', close: '', text: 'How a line is set' },
  'list item': { open: '- ', close: '', text: 'An item of a list.' },
  quotation: { open: '> ', close: '', text: 'A quotation of two or three words.' },
};

const build = (markdown: string, editing: boolean): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

const AFFINITIES = [undefined, 'upstream', 'downstream'] as const;

/** The block of `doc` written from `start`. */
const blockFrom = (doc: VDTDocument, start: number) => doc.blocks.find((b) => b.sourceStart === start && b.lines.length > 0)!;

describe('a mark that prints nothing at the edge of a block (#1829)', () => {
  it('a paragraph begins at the mark that opens it', () => {
    const markdown = `${BEFORE}${MARK}The algorithm sees a paragraph.${AFTER}`;
    for (const editing of [false, true]) {
      const paragraph = parseMarkdown(markdown, { editing }).find((b) => b.type === 'paragraph')!;
      expect(paragraph.sourceStart).toBe(BEFORE.length);
      expect(paragraph.sourceMap[0]).toBe(BEFORE.length + MARK.length);
    }
  });

  it('a paragraph begins at a line of marks alone right above its text, and not at one a blank line sets apart', () => {
    const joined = `${BEFORE}${MARK}\nThe algorithm sees a paragraph.${AFTER}`;
    expect(parseMarkdown(joined).find((b) => b.type === 'paragraph')!.sourceStart).toBe(BEFORE.length);
    const apart = `${BEFORE}${MARK}\n\nThe algorithm sees a paragraph.${AFTER}`;
    expect(parseMarkdown(apart).find((b) => b.type === 'paragraph')!.sourceStart).toBe(BEFORE.length + MARK.length + 2);
  });

  for (const [name, { open, text }] of Object.entries(BLOCKS)) {
    for (const editing of [false, true]) {
      const mode = editing ? ', editing' : '';

      it(`${name}: the offsets of a mark that opens it stand at the start of its first line${mode}`, () => {
        const markdown = `${BEFORE}${open}${MARK}${text}${AFTER}`;
        const doc = build(markdown, editing);
        const start = BEFORE.length;
        const first = start + open.length + MARK.length;
        const block = blockFrom(doc, start);
        expect(block, 'the block begins where its Markdown begins').toBeDefined();
        for (const affinity of AFFINITIES) {
          const at = caretRect(doc, first, affinity ? { affinity } : undefined)!;
          expect(at.blockId).toBe(block.id);
          for (let offset = start + open.length; offset <= first; offset++) {
            const c = caretRect(doc, offset, affinity ? { affinity } : undefined)!;
            expect(c, `offset ${offset}`).not.toBeNull();
            expect(c.blockId, `offset ${offset}`).toBe(block.id);
            expect(c.from.x, `offset ${offset}`).toBeCloseTo(at.from.x, 3);
            expect(c.from.y, `offset ${offset}`).toBeCloseTo(at.from.y, 3);
            const hit = blockAt(doc, c.pageIndex, c.from.x + 1, (c.from.y + c.to.y) / 2);
            expect(hit?.blockId, `offset ${offset}`).toBe(block.id);
          }
        }
      });

      it(`${name}: the offsets of a mark that closes it stand at the end of its last line${mode}`, () => {
        const markdown = `${BEFORE}${open}${text}${MARK}${AFTER}`;
        const doc = build(markdown, editing);
        const start = BEFORE.length;
        const last = start + open.length + text.length;
        const block = blockFrom(doc, start);
        expect(block.sourceEnd).toBe(last + MARK.length);
        for (const affinity of AFFINITIES) {
          const at = caretRect(doc, last, affinity ? { affinity } : undefined)!;
          expect(at.blockId).toBe(block.id);
          for (let offset = last; offset <= last + MARK.length; offset++) {
            const c = caretRect(doc, offset, affinity ? { affinity } : undefined)!;
            expect(c, `offset ${offset}`).not.toBeNull();
            expect(c.blockId, `offset ${offset}`).toBe(block.id);
            expect(c.from.x, `offset ${offset}`).toBeCloseTo(at.from.x, 3);
            expect(c.from.y, `offset ${offset}`).toBeCloseTo(at.from.y, 3);
            const hit = blockAt(doc, c.pageIndex, c.from.x - 1, (c.from.y + c.to.y) / 2);
            expect(hit?.blockId, `offset ${offset}`).toBe(block.id);
          }
        }
      });
    }
  }

  it('a paragraph divided between pages keeps its first part from the mark that opens it', () => {
    const words = Array.from({ length: 2400 }, (_, i) => `word${i}`).join(' ');
    const markdown = `${BEFORE}${MARK}${words}.${AFTER}`;
    for (const editing of [false, true]) {
      const doc = build(markdown, editing);
      const parts = doc.blocks
        .filter((b) => b.lines.length > 0 && b.sourceStart !== undefined && b.sourceStart >= BEFORE.length && b.sourceStart < BEFORE.length + MARK.length + words.length)
        .sort((x, y) => x.sourceStart! - y.sourceStart!);
      expect(parts.length).toBeGreaterThan(1);
      expect(parts[0]!.sourceStart).toBe(BEFORE.length);
      for (let offset = BEFORE.length; offset <= BEFORE.length + MARK.length; offset++) {
        expect(caretRect(doc, offset)!.blockId, `offset ${offset}`).toBe(parts[0]!.id);
      }
    }
  });
});
