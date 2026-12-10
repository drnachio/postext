// #1788: the guide's first chapter in the editing layout. A text that
// keeps nothing is the document it is without the option; and with it,
// every offset of the chapter's body has a caret, and the carets of
// offsets in order never go back on their line.

import { beforeAll, describe, expect, it } from 'vitest';
import { buildDocument, caretRect, createMeasurementCache, initMathEngine, type PostextConfig, type Resource, type VDTDocument } from 'postext';
import { loadPostextGuide } from '../presets/index.js';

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

/** `text` without what the option keeps: spaces in a row or at a line's
 *  end, blank lines in a row or at its ends. */
const cleaned = (text: string): string => text.split('\n').map((l) => l.replace(/[ \t]+$/, '').replace(/(\S) {2,}/g, '$1 ')).join('\n').replace(/\n{3,}/g, '\n\n').trim();

describe('the guide\'s first chapter in the editing layout', () => {
  let first = -1;
  let markdown = '';
  let config: PostextConfig = {};
  let resources: Resource[] = [];
  const build = (text: string, editing: boolean): VDTDocument =>
    buildDocument({ markdown: text, resources, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());
  beforeAll(async () => {
    await initMathEngine();
    const guide = await loadPostextGuide('en');
    const chapters = guide.chapters.map((c) => c.markdown);
    first = chapters.findIndex((c) => c.split(/\s+/).length > 600);
    markdown = chapters[first]!;
    config = guide.config;
    resources = guide.resources;
  }, 120_000);

  it('is a chapter of running text', () => {
    expect(first).toBeGreaterThanOrEqual(0);
    expect(markdown.length).toBeGreaterThan(4000);
  });

  it('lays a text that keeps nothing out as without the option', () => {
    const text = cleaned(markdown);
    const on = build(text, true);
    expect(on.editing).toBe(true);
    expect(JSON.stringify({ ...on, editing: undefined })).toBe(JSON.stringify(build(text, false)));
  }, 120_000);

  it('answers a caret for every offset of the body, none going back on its line', () => {
    const doc = build(markdown, true);
    const none: number[] = [];
    const back: string[] = [];
    let before: { key: string; at: number } | undefined;
    for (let offset = 0; offset <= markdown.length; offset++) {
      const caret = caretRect(doc, offset);
      if (!caret) {
        none.push(offset);
        before = undefined;
        continue;
      }
      const key = `${caret.pageIndex}:${caret.blockId}:${Math.round(caret.from.y * 10)}`;
      if (before && before.key === key && caret.from.x < before.at - 1e-6) {
        back.push(`${offset} ${JSON.stringify(markdown.slice(Math.max(0, offset - 20), offset + 20))} ${before.at.toFixed(1)} → ${caret.from.x.toFixed(1)}`);
      }
      before = { key, at: caret.from.x };
    }
    expect(none).toEqual([]);
    expect(back).toEqual([]);
  }, 120_000);

  it('gives the spaces typed at the end of its paragraphs a stop each', () => {
    // A space after the chapter's last paragraph, then a second one.
    const text = `${markdown.trimEnd()}  `;
    const doc = build(text, true);
    const stops = [2, 1, 0].map((back) => caretRect(doc, text.length - back));
    expect(stops.every((c) => c !== null)).toBe(true);
    expect(stops[1]!.from.x - stops[0]!.from.x).toBeGreaterThan(1);
    expect(stops[2]!.from.x - stops[1]!.from.x).toBeCloseTo(stops[1]!.from.x - stops[0]!.from.x, 6);
    expect(stops[2]!.from.y).toBe(stops[0]!.from.y);
  }, 120_000);
});
