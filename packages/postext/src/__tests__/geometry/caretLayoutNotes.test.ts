// #1807: a note the layout writes (a printed link's address, a citation
// set as a note) takes the source range of the block that calls it. The
// caret of an offset of that block stands in the block, whatever its
// affinity.
import { describe, it, expect, beforeAll, afterAll } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect, moveCaret } from '../../geometry/index.js';
import { registerCitationEngine } from '../../citations/registry.js';
import type { CitationEngine } from '../../citations/types.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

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
const BASE: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: pt(400), height: pt(600), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  layout: { layoutType: 'single' },
};

const build = (markdown: string, extra: PostextConfig = {}): VDTDocument =>
  buildDocument({ markdown, editing: true }, { ...BASE, ...extra }, createMeasurementCache());

/** Every offset of `[from, to]` has one caret, in the block that holds the
 *  text, with either affinity and with none. */
function expectCaretsInTheirBlock(doc: VDTDocument, from: number, to: number): void {
  for (let offset = from; offset <= to; offset++) {
    const plain = caretRect(doc, offset)!;
    expect(doc.blocks.find((b) => b.id === plain.blockId)!.footnoteNote, `offset ${offset}`).toBeUndefined();
    for (const affinity of ['downstream', 'upstream'] as const) {
      const sided = caretRect(doc, offset, { affinity })!;
      expect(sided.blockId, `offset ${offset}, ${affinity}`).toBe(plain.blockId);
      // On the same line, or on the one a wrap at the offset puts it on.
      expect(Math.abs(sided.from.y - plain.from.y), `offset ${offset}, ${affinity}`).toBeLessThan(40);
    }
  }
}

describe('the caret of a block that calls a note the layout wrote (#1807)', () => {
  it('stays in a list item that is one link printed as a note', () => {
    const markdown = 'More on the subject:\n\n- [Air pollution](https://example.com/themes/air)\n- [Water and the sea](https://example.com/themes/water)\n';
    const doc = build(markdown, { links: { print: 'notes', show: 'url' } });
    const notes = doc.blocks.filter((b) => b.footnoteNote !== undefined);
    expect(notes.length).toBe(2);
    const item = markdown.indexOf('- [Air');
    // The note takes its item's range: the case the caret must tell apart.
    expect(notes[0]!.sourceStart).toBe(item);
    expectCaretsInTheirBlock(doc, item, markdown.indexOf('\n- [Water'));

    // A click at the item's start answers a caret that is drawn there.
    const first = caretRect(doc, markdown.indexOf('Air'))!;
    const hit = caretAt(doc, first.pageIndex, first.from.x, (first.from.y + first.to.y) / 2)!;
    const back = caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined)!;
    expect(back.from.x).toBeCloseTo(first.from.x, 3);
    expect(back.from.y).toBeCloseTo(first.from.y, 3);

    // Home from inside the link's text stays on the item's line.
    const inside = markdown.indexOf('pollution');
    const home = moveCaret(doc, markdown, { offset: inside }, 'lineStart');
    const at = caretRect(doc, home.offset, { affinity: home.affinity })!;
    expect(at.from.y).toBeCloseTo(caretRect(doc, inside)!.from.y, 3);
  });

  it('stays in a paragraph of several lines whose link prints as a note', () => {
    const words = 'alder birch cedar dogwood elm fir gorse hazel ivy juniper kapok larch maple nettle oak pine';
    const markdown = `${words} ${words} [the official page](https://example.com/docs/start) ${words} ${words} ${words}\n`;
    const doc = build(markdown, { links: { print: 'notes', show: 'url' } });
    expect(doc.blocks.find((b) => b.footnoteNote === undefined)!.lines.length).toBeGreaterThan(2);
    expectCaretsInTheirBlock(doc, 0, markdown.length - 1);
  });

  it('goes from the blank line after such a paragraph to the paragraph, not to its note', () => {
    const markdown = 'Read [the official page](https://example.com/docs/start) first.\n\n\n\nThen the rest.\n';
    const doc = build(markdown, { links: { print: 'notes', show: 'url' } });
    const note = doc.blocks.find((b) => b.footnoteNote !== undefined)!;
    const blank = markdown.indexOf('\n\n') + 1;
    const moved = moveCaret(doc, markdown, { offset: blank }, 'lineStart');
    const at = caretRect(doc, moved.offset, { affinity: moved.affinity })!;
    expect(at.blockId).not.toBe(note.id);
    expect(moved.offset).toBeLessThan(markdown.indexOf('Then'));
  });

  describe('a citation set as a note', () => {
    const engine: CitationEngine = {
      styles: () => [],
      createProcessor: ({ items }) => ({
        kind: 'note',
        numeric: false,
        cite: (clusters) => clusters.map((c) => c.items.map((it) => String(items.find((i) => i.id === it.id)?.title)).join('; ') + '.'),
        bibliography: () => ({ entries: [], hangingIndent: true, labelColumn: false, entrySpacing: 0 }),
        citationNumbers: () => new Map(),
      }),
    };
    beforeAll(() => registerCitationEngine(engine));
    afterAll(() => registerCitationEngine(undefined));

    it('stays in the paragraph that cites', () => {
      const front = '---\nreferences:\n  - {id: howse, title: Greenwich Time, author: [{family: Howse, given: Derek}]}\n---\n';
      const body = 'The clocks agreed [@howse], and the ships kept their time.\n';
      const markdown = front + body;
      const doc = build(markdown, { citations: { bibliography: { auto: false } } });
      expect(doc.blocks.some((b) => b.footnoteNote !== undefined)).toBe(true);
      expectCaretsInTheirBlock(doc, front.length, markdown.length - 1);
    });
  });
});
