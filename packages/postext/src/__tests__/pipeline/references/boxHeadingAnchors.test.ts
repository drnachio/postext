import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/build.js';
import { createMeasurementCache } from '../../../measure/index.js';
import { renderToHtml } from '../../../html-backend/html-backend.js';
import { pageHeadingBlocks } from '../../../vdt.js';
import type { PageTemplate, PostextConfig, VDTDocument } from '../../../index.js';

// #2277: a heading set in a composed page's frame or in a box keeps its
// attributes and its style stamps, as in the running text: its `{#id}` is
// an anchor, and the page's headings list it in reading order.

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

const mm = (value: number) => ({ value, unit: 'mm' as const });
const SHEET: PageTemplate = { id: 'sheet', frames: [{ name: 'story', flow: true }, { name: 'side', width: mm(40) }] };
const CONFIG = {
  page: { width: mm(170), height: mm(240), dpi: 150, margins: { top: mm(20), bottom: mm(20), left: mm(18), right: mm(18) } },
  calloutStyles: [{ id: 'note' }],
  headingStyles: [{ id: 'plate', runningChapter: false, toc: false }],
  pageTemplates: [SHEET],
} as unknown as PostextConfig;

const build = (markdown: string): VDTDocument => buildDocument({ markdown }, CONFIG, createMeasurementCache());
const titles = (doc: VDTDocument, page = 0) => pageHeadingBlocks(doc.pages[page]!).map((b) => b.lines.map((l) => l.text).join(' '));

describe('headings in frames and boxes (#2277)', () => {
  it('a {#id} heading in a composed frame is an anchor, in the HTML too', () => {
    const doc = build('::::page{template="sheet"}\n\n# Chapter One {#one}\n\nBody text.\n\n::::');
    expect(doc.pages[0]!.columns.flatMap((c) => c.blocks)).toEqual([]);
    expect(doc.anchors?.map((a) => [a.id, a.kind, a.pageIndex])).toEqual([['one', 'heading', 0]]);
    expect(renderToHtml(doc)).toMatch(/id="[^"]*one"/);
  });

  it('a {#id} heading in a box in the running text and in a floated box is an anchor', () => {
    const doc = build('# Start\n\nText.\n\n:::callout{type="note" placement="top"}\n## Floated {#fl}\n\nIn the box.\n:::\n\nMore text.\n\n:::callout{type="note"}\n## In flow {#inf}\n\nIn the box.\n:::\n\nAfter.');
    expect(doc.anchors?.map((a) => a.id).sort()).toEqual(['fl', 'inf']);
  });

  it('a heading in a box carries its style stamps', () => {
    const doc = build('::::page{template="sheet"}\n\n# Plate {style="plate"}\n\nBody text.\n\n::::');
    const [plate] = pageHeadingBlocks(doc.pages[0]!);
    expect(plate?.headingStyleId).toBe('plate');
    expect(plate?.notRunningChapter).toBe(true);
  });

  it('lists the headings of the frames and of a floated box in source order, hidden ones included', () => {
    const composed = build('::::page{template="sheet"}\n\n# Chapter One\n\n:::frame{slot="side"}\n## Aside\n\nSide.\n:::\n\nBody text.\n\n# Hidden {hidden=true}\n\nMore.\n\n::::');
    expect(titles(composed)).toEqual(['Chapter One', 'Hidden', 'Aside']);
    const floated = build('# Start\n\nText.\n\n:::callout{type="note" placement="top"}\n## Floated\n\nIn the box.\n:::\n\nMore text.\n\n## Later\n\nEnd.');
    expect(titles(floated)).toEqual(['Start', 'Floated', 'Later']);
  });
});
