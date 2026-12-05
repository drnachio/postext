// #1788: the guide's first chapter in the editing layout. A text that
// keeps nothing is the document it is without the option; and with it,
// every offset of the chapter's body has a caret, and the carets of
// offsets in order never go back on their line.

import { beforeAll, describe, expect, it } from 'vitest';
import { buildDocument, caretRect, createMeasurementCache, initMathEngine, type Resource, type VDTDocument } from 'postext';
import { DEFAULT_MARKDOWN_EN } from './index.js';
import { sampleChapterTexts } from '../book/chapterOps.js';
import { createPostextGuideConfig } from '../context/guideConfig.js';
import { buildDefaultResources } from '../defaultResources/index.js';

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

/** The first chapter of running text: past the cover and the contents. */
const chapters = sampleChapterTexts(DEFAULT_MARKDOWN_EN);
const first = chapters.findIndex((c) => c.split(/\s+/).length > 600);
const markdown = chapters[first]!;
const config = createPostextGuideConfig('en');

/** `text` without what the option keeps: spaces in a row or at a line's
 *  end, blank lines in a row or at its ends. */
const cleaned = (text: string): string => text.split('\n').map((l) => l.replace(/[ \t]+$/, '').replace(/(\S) {2,}/g, '$1 ')).join('\n').replace(/\n{3,}/g, '\n\n').trim();

describe('the guide\'s first chapter in the editing layout', () => {
  let resources: Resource[] = [];
  const build = (text: string, editing: boolean): VDTDocument =>
    buildDocument({ markdown: text, resources, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());
  beforeAll(async () => {
    await initMathEngine();
    resources = await buildDefaultResources('en');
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
