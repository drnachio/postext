// #1824: a pass of a build with tapes places again the pages between its
// checkpoint and the edit, and those after the edit until it rejoins the
// pass before. They come out as the pages sent before, in other objects:
// the worker names them by their place, as it does the pages of a build
// whose tapes rest, and the client keeps its own.

import { describe, expect, it } from 'vitest';
import { buildDocument, createLayoutTapes } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { tapesRest } from '../../pipeline/build/passReuse.js';
import { applyDocumentPatch, makePatch, sentWhole, textChange, type SentDocument } from '../../worker/docPatch.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';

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

/** A worker that builds with tapes and its client, as `layout.worker.ts`
 *  answers a chapter being edited. What crosses is cloned, as a message. */
function pair() {
  const tapes = createLayoutTapes();
  const cache = createMeasurementCache();
  let sent: SentDocument | undefined;
  let text = '';
  let seq = 0;
  let held: VDTDocument | undefined;
  return (markdown: string) => {
    const rested = tapesRest(tapes);
    const built = buildDocument({ markdown, editing: true }, config, cache, { tapes });
    const whole = JSON.stringify(built);
    seq++;
    if (sent && held) {
      const before = held.pages.slice();
      const keptByTapes = built.pages.filter((page) => sent!.pages.includes(page)).length;
      const patch = structuredClone(makePatch(built, sent, rested, () => textChange(text, markdown)));
      sent = { seq, pages: [...built.pages], blocks: [...built.blocks] };
      text = markdown;
      held = applyDocumentPatch(patch, held);
      return { doc: held, whole, before, rested, keptByTapes, pagesSent: patch.pages.filter((p) => typeof p !== 'number').length };
    }
    sent = sentWhole(built, seq);
    text = markdown;
    held = structuredClone(built);
    return { doc: held, whole, before: [] as VDTDocument['pages'], rested, keptByTapes: 0, pagesSent: built.pages.length };
  };
}

/** Every block of the list is the block its page holds. */
function blocksOfTheirPages(doc: VDTDocument): boolean {
  const onPages = new Set<object>(doc.pages.flatMap((page) => [...page.columns.flatMap((column) => column.blocks), ...(page.floats ?? [])]));
  return doc.blocks.every((block) => onPages.has(block) || block.pageIndex === undefined || !doc.pages[block.pageIndex]?.columns.some((column) => column.blocks.some((b) => b.id === block.id)));
}

describe('a build with tapes, the pages it placed again sent as they differ from those before', () => {
  const blocks = ['# A chapter', ...Array.from({ length: 360 }, (_, i) => para(i))];

  it('names the pages a letter left as they were, the ones the tapes did not keep too', () => {
    const build = pair();
    const text = blocks.slice();
    const pages = build(text.join('\n\n')).doc.pages.length;
    expect(pages).toBeGreaterThan(24);
    // Tapes that have not rested: the builds after this one record.
    build(text.join('\n\n'));

    let named = 0;
    let byTapes = 0;
    for (const [turn, at] of [240, 240, 240, 120, 120, 300, 30, 30].entries()) {
      // A letter in the middle of a paragraph, then one taken from it.
      const whole = text[at]!;
      const middle = whole.indexOf(' ', Math.floor(whole.length / 2));
      text[at] = turn % 3 === 2 ? `${whole.slice(0, middle - 1)}${whole.slice(middle)}` : `${whole.slice(0, middle)}x${whole.slice(middle)}`;
      const next = build(text.join('\n\n'));
      expect(next.rested, `edit ${turn}`).toBe(false);
      // The client's document is the one built, its places in the source
      // moved once: a paragraph that runs from a page named by what it
      // holds to a page the tapes kept has one list of places for both.
      expect(JSON.stringify(next.doc), `edit ${turn}`).toBe(next.whole);
      expect(blocksOfTheirPages(next.doc), `edit ${turn}`).toBe(true);
      // A letter that leaves its paragraph on its lines changes one page.
      expect(next.pagesSent, `edit ${turn}`).toBeLessThanOrEqual(2);
      expect(next.doc.pages.filter((page, i) => page === next.before[i]).length, `edit ${turn}`).toBe(pages - next.pagesSent);
      named += pages - next.pagesSent;
      byTapes += next.keptByTapes;
    }
    // The tapes alone would have sent the rest.
    expect(named).toBeGreaterThan(byTapes);
  });
});
