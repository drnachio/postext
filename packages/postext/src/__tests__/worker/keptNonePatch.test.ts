// #1803: a build with tapes that an edit made start every pass from its
// first block (Enter cuts a paragraph in two, a key joins two: one block
// more or less) keeps no page of the build before by identity. Its pages
// are then told from those sent by what they hold, and the ones before
// the edit stay the client's.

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

/** A worker that builds with tapes and its client, without the thread
 *  between them, as `layout.worker.ts` answers a chapter being edited.
 *  What crosses is cloned, as a message. */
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
      const patch = structuredClone(makePatch(built, sent, rested, () => textChange(text, markdown)));
      sent = { seq, pages: [...built.pages], blocks: [...built.blocks] };
      text = markdown;
      held = applyDocumentPatch(patch, held);
      return { doc: held, whole, before, rested, pagesSent: patch.pages.filter((p) => typeof p !== 'number').length };
    }
    sent = sentWhole(built, seq);
    text = markdown;
    held = structuredClone(built);
    return { doc: held, whole, before: [] as VDTDocument['pages'], rested, pagesSent: built.pages.length };
  };
}

describe('a build with tapes that kept no page, sent as it differs from the one before', () => {
  const blocks = ['# A chapter', ...Array.from({ length: 360 }, (_, i) => para(i))];

  it('leaves the client the pages before a paragraph cut in two, and before two joined', () => {
    const build = pair();
    const text = blocks.slice();
    const first = build(text.join('\n\n'));
    const pages = first.doc.pages.length;
    expect(pages).toBeGreaterThan(24);
    // Tapes that have not rested: the builds after this one record.
    build(text.join('\n\n'));

    // Enter in the middle of a paragraph two thirds of the way.
    const at = 240;
    const whole = text[at]!;
    const cut = whole.indexOf(' ', Math.floor(whole.length / 2));
    text.splice(at, 1, whole.slice(0, cut), whole.slice(cut + 1));
    const entered = build(text.join('\n\n'));
    expect(entered.rested).toBe(false);
    expect(JSON.stringify(entered.doc)).toBe(entered.whole);
    expect(entered.pagesSent).toBeLessThan(pages / 2);
    expect(entered.pagesSent).toBeGreaterThan(0);
    const keptAfterEnter = entered.doc.pages.filter((page, i) => page === entered.before[i]).length;
    expect(keptAfterEnter).toBe(entered.doc.pages.length - entered.pagesSent);
    expect(keptAfterEnter).toBeGreaterThan(pages / 2);

    // The key that joins them again.
    text.splice(at, 2, whole);
    const joined = build(text.join('\n\n'));
    expect(JSON.stringify(joined.doc)).toBe(joined.whole);
    expect(joined.pagesSent).toBeLessThan(pages / 2);
    expect(joined.doc.pages.filter((page, i) => page === joined.before[i]).length).toBeGreaterThan(pages / 2);

    // Letters after it: the tapes keep pages again, and the client's
    // document is still the one built whole.
    for (let turn = 1; turn <= 3; turn++) {
      text[at] = `${text[at]}x`;
      const next = build(text.join('\n\n'));
      expect(JSON.stringify(next.doc), `letter ${turn}`).toBe(next.whole);
      expect(next.pagesSent, `letter ${turn}`).toBeLessThan(pages / 2);
    }

    // A paragraph cut near the start: the pages after it are new ones.
    const early = text[3]!;
    const earlyCut = early.indexOf(' ', Math.floor(early.length / 2));
    text.splice(3, 1, early.slice(0, earlyCut), early.slice(earlyCut + 1));
    const top = build(text.join('\n\n'));
    expect(JSON.stringify(top.doc)).toBe(top.whole);
    text[270] = `${text[270]}y`;
    const after = build(text.join('\n\n'));
    expect(JSON.stringify(after.doc)).toBe(after.whole);
  });
});
