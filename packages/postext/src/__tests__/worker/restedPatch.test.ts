// #1792: a short chapter is laid out whole on every key, each page a new
// object. Sent as it differs from the document before, the pages a key
// left as they were stay the client's.

import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { applyDocumentPatch, makeRestedPatch, sentWhole, textChange, type SentDocument } from '../../worker/docPatch.js';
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

/** A worker that lays the chapter out whole and its client, without the
 *  thread between them. What crosses is cloned, as a message. */
function pair() {
  const cache = createMeasurementCache();
  let sent: SentDocument | undefined;
  let text = '';
  let seq = 0;
  let held: VDTDocument | undefined;
  return (markdown: string) => {
    const built = buildDocument({ markdown }, config, cache);
    const whole = JSON.stringify(built);
    seq++;
    if (sent && held) {
      const before = held.pages.slice();
      const patch = structuredClone(makeRestedPatch(built, sent, textChange(text, markdown)));
      sent = { seq, pages: [...built.pages], blocks: [...built.blocks] };
      text = markdown;
      held = applyDocumentPatch(patch, held);
      return { doc: held, whole, before, pagesSent: patch.pages.filter((p) => typeof p !== 'number').length, moved: patch.moves.reduce((n, m) => n + m.pages.length, 0) };
    }
    sent = sentWhole(built, seq);
    text = markdown;
    held = structuredClone(built);
    return { doc: held, whole, before: [] as VDTDocument['pages'], pagesSent: built.pages.length, moved: 0 };
  };
}

describe('how one text differs from the one before', () => {
  it('is one change: where the texts part, and by how much', () => {
    expect(textChange('abcdef', 'abcXdef')).toEqual({ at: 3, delta: 1 });
    expect(textChange('abcXdef', 'abcdef')).toEqual({ at: 4, delta: -1 });
    expect(textChange('abc', 'abcd')).toEqual({ at: 3, delta: 1 });
    expect(textChange('aaa', 'aaaa')).toEqual({ at: 3, delta: 1 });
    expect(textChange('abc', 'xyz')).toEqual({ at: 3, delta: 0 });
    expect(textChange('abc', 'abc')).toBeUndefined();
  });
});

describe('a chapter laid out whole, sent as it differs from the one before', () => {
  const blocks = ['# A chapter', ...Array.from({ length: 80 }, (_, i) => para(i))];

  it('is the document sent whole, and the pages a letter left alone are the ones the client held', () => {
    const text = blocks.slice();
    const build = pair();
    const first = build(text.join('\n\n'));
    const pages = first.doc.pages.length;
    expect(pages).toBeGreaterThan(5);
    for (let turn = 1; turn <= 4; turn++) {
      text[20] = turn === 4 ? text[20]!.slice(0, -1) : `${text[20]}x`;
      const next = build(text.join('\n\n'));
      expect(JSON.stringify(next.doc), `key ${turn}`).toBe(next.whole);
      // The page of the letter crosses; the others are the client's own
      // objects, those after it with their places in the source moved.
      expect(next.pagesSent).toBeLessThanOrEqual(2);
      expect(next.moved).toBeGreaterThan(1);
      const kept = next.doc.pages.filter((page, i) => page === next.before[i]).length;
      expect(kept).toBe(pages - next.pagesSent);
    }
  });

  it('keeps the blocks of the list the blocks of the pages', () => {
    const text = blocks.slice();
    const build = pair();
    build(text.join('\n\n'));
    text[5] = `${text[5]}x`;
    const { doc } = build(text.join('\n\n'));
    const inPages = new Set(doc.pages.flatMap((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])]));
    expect(doc.blocks.filter((b) => b.pageIndex >= 0).every((b) => inPages.has(b))).toBe(true);
  });

  it('sends the pages an edit moved, and all of them when the chapter is another', () => {
    const text = blocks.slice();
    const build = pair();
    const first = build(text.join('\n\n'));
    const pages = first.doc.pages.length;
    // A paragraph more near the start: every page after it holds other lines.
    text.splice(3, 0, para(99), para(98));
    const longer = build(text.join('\n\n'));
    expect(JSON.stringify(longer.doc)).toBe(longer.whole);
    expect(longer.pagesSent).toBeGreaterThan(pages - 2);
    // The same text again: nothing crosses but the document's own members.
    const again = build(text.join('\n\n'));
    expect(JSON.stringify(again.doc)).toBe(again.whole);
    expect(again.pagesSent).toBe(0);
    expect(again.moved).toBe(0);
    // Fewer pages.
    const short = build(blocks.slice(0, 8).join('\n\n'));
    expect(JSON.stringify(short.doc)).toBe(short.whole);
  });

  it('is right when two paragraphs changed between two documents', () => {
    const text = blocks.slice();
    const build = pair();
    build(text.join('\n\n'));
    text[4] = `${text[4]}x`;
    text[60] = `y${text[60]}`;
    const next = build(text.join('\n\n'));
    expect(JSON.stringify(next.doc)).toBe(next.whole);
  });
});
