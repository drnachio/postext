import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';

// #1824: a paragraph column balancing set a line longer to level its
// column (`looseParagraph`) is laid out ahead with the same lever. While
// the lever still gains its line, what it gives is what the build gives.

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

const SENTENCE = 'La composición tipográfica editorial exige columnas alineadas, rejilla base estable y márgenes consistentes en cada página del documento. ';
const paragraph = (sentences: number): string => SENTENCE.repeat(sentences).trim();
const config = { headings: { balancing: { stretchAfterLists: false } } } as PostextConfig;
const MARKDOWN = Array.from({ length: 30 }, (_, i) => paragraph(i % 5 === 0 ? 7 : 2)).join('\n\n');

for (const editing of [false, true]) {
  describe(`a letter typed in a paragraph set a line longer to level its column${editing ? ' (editing layout)' : ''}`, () => {
    const build = (markdown: string): VDTDocument => buildDocument({ markdown, editing }, config, createMeasurementCache());
    const loose = (doc: VDTDocument) => doc.blocks.filter((b) => b.balancing?.levers.includes('looseParagraph'));

    it('gives the document the build gives, key after key', () => {
      let markdown = MARKDOWN;
      let doc = build(markdown);
      const [block] = loose(doc);
      expect(block?.balancing?.extraLines).toBe(1);
      const ahead = createLayoutAhead({ content: { editing }, config });
      let at = block!.sourceStart! + 9;
      for (const text of ['i', ' ', 'a', 'b']) {
        const result = ahead.edit(doc, markdown, { start: at, end: at, text });
        expect(result.refused, `key ${JSON.stringify(text)}`).toBeUndefined();
        markdown = result.markdown!;
        at += text.length;
        const built = build(markdown);
        expect(loose(built).map((b) => b.contentIndex)).toEqual([block!.contentIndex]);
        expect(JSON.stringify(result.document!.pages), `key ${JSON.stringify(text)}`).toBe(JSON.stringify(built.pages));
        expect(JSON.stringify(result.document!.blocks), `key ${JSON.stringify(text)}`).toBe(JSON.stringify(built.blocks));
        // The next key is laid out from what this one gave.
        doc = result.document!;
      }
    });

    it('waits for the build on the key that lets another paragraph of that column take the line', () => {
      let markdown = MARKDOWN;
      let doc = build(markdown);
      const [block] = loose(doc);
      const column = doc.pages[block!.pageIndex]!.columns[block!.columnIndex]!;
      // A paragraph that stands whole in the column before the one with
      // the lever: the build offers it the line first, and it cannot take
      // it until its last line is long enough.
      const other = column.blocks.find((b, i) => i > 0 && i < column.blocks.indexOf(block!) && b.type === 'paragraph' && !b.balancing);
      expect(other).toBeDefined();
      const ahead = createLayoutAhead({ content: { editing }, config, budget: 0 });
      let at = other!.sourceStart! + 9;
      let laidOut = 0;
      let moved = false;
      for (let key = 0; key < 60 && !moved; key++) {
        const result = ahead.edit(doc, markdown, { start: at, end: at, text: 'i' });
        markdown = `${markdown.slice(0, at)}i${markdown.slice(at)}`;
        at++;
        const built = build(markdown);
        moved = loose(built)[0]?.contentIndex === other!.contentIndex;
        if (moved) expect(result.refused, `key ${key}`).toBe('lever');
        else {
          // The line stays where it was: laid out ahead, as the build has it.
          expect(result.refused, `key ${key}`).toBeUndefined();
          expect(JSON.stringify(result.document!.pages), `key ${key}`).toBe(JSON.stringify(built.pages));
          laidOut++;
        }
        doc = built;
      }
      expect(moved).toBe(true);
      expect(laidOut).toBeGreaterThan(0);
    });

    it('waits for the build when the paragraph no longer has the lines the lever gave it', () => {
      const doc = build(MARKDOWN);
      const [block] = loose(doc);
      const ahead = createLayoutAhead({ content: { editing }, config, budget: 0 });
      const at = block!.sourceStart!;
      // A sentence taken out: the paragraph is lines shorter, lever or not.
      const result = ahead.edit(doc, MARKDOWN, { start: at, end: at + SENTENCE.length, text: '' });
      expect(result.document).toBeNull();
      expect(['lever', 'lines']).toContain(result.refused);
    });
  });
}

// #1846: with a whole build allowed (`budget`), the keys above that wait for
// the build are laid out by a build of the whole chapter on this thread,
// as the build gives them.

/** Room enough for any whole build of these chapters. */
const ROOMY = 1e6;

for (const editing of [false, true]) {
  describe(`a letter under a column-balancing lever${editing ? ' (editing layout)' : ''}`, () => {
    const buildLevered = (markdown: string): VDTDocument => buildDocument({ markdown, editing }, config, createMeasurementCache());
    const loose = (doc: VDTDocument) => doc.blocks.filter((b) => b.balancing?.levers.includes('looseParagraph'));

    it('is laid out by the whole build on the key that moves the lever, as the build gives it', () => {
      let markdown = MARKDOWN;
      let doc = buildLevered(markdown);
      const [block] = loose(doc);
      const column = doc.pages[block!.pageIndex]!.columns[block!.columnIndex]!;
      // A paragraph the build offers the line first: it takes it once its
      // last line is long enough, and the lever moves to it.
      const other = column.blocks.find((b, i) => i > 0 && i < column.blocks.indexOf(block!) && b.type === 'paragraph' && !b.balancing);
      expect(other).toBeDefined();
      const ahead = createLayoutAhead({ content: { editing }, config: config, budget: ROOMY });
      ahead.edit(doc, markdown, { start: other!.sourceStart!, end: other!.sourceStart!, text: '' });
      let at = other!.sourceStart! + 9;
      let moved = false;
      let whole = 0;
      for (let key = 0; key < 60 && !moved; key++) {
        const result = ahead.edit(doc, markdown, { start: at, end: at, text: 'i' });
        markdown = `${markdown.slice(0, at)}i${markdown.slice(at)}`;
        at++;
        const built = buildLevered(markdown);
        moved = loose(built)[0]?.contentIndex === other!.contentIndex;
        expect(result.refused, `key ${key}`).toBeUndefined();
        expect(JSON.stringify(result.document!.pages), `key ${key}`).toBe(JSON.stringify(built.pages));
        expect(JSON.stringify(result.document!.blocks), `key ${key}`).toBe(JSON.stringify(built.blocks));
        if (result.whole) whole++;
        doc = result.document!;
      }
      expect(moved).toBe(true);
      expect(whole).toBeGreaterThan(0);
    });

    it('is laid out by the whole build when the levered paragraph loses the line it gained', () => {
      const doc = buildLevered(MARKDOWN);
      const [block] = loose(doc);
      const ahead = createLayoutAhead({ content: { editing }, config: config, budget: ROOMY });
      const at = block!.sourceStart!;
      ahead.edit(doc, MARKDOWN, { start: at, end: at, text: '' });
      const result = ahead.edit(doc, MARKDOWN, { start: at, end: at + SENTENCE.length, text: '' });
      expect(result.whole).toBe(true);
      const built = buildLevered(MARKDOWN.slice(0, at) + MARKDOWN.slice(at + SENTENCE.length));
      expect(JSON.stringify(result.document!.pages)).toBe(JSON.stringify(built.pages));
    });
  });
}

describe('declines', () => {
  const doc = buildDocument({ markdown: MARKDOWN }, config, createMeasurementCache());
  const [block] = doc.blocks.filter((b) => Boolean(b.balancing?.extraLines));
  // A paragraph the document shows a lever's tracking on, with no line
  // gained: nothing laid out alone gives it.
  const tracked: VDTDocument = {
    ...doc,
    blocks: doc.blocks.map((b) => (b === block ? { ...b, balancing: { ...b.balancing!, extraLines: 0, tracking: 0.01 } } : b)),
  };
  tracked.pages = doc.pages.map((page) => ({ ...page, columns: page.columns.map((c) => ({ ...c, blocks: c.blocks.map((b) => tracked.blocks[doc.blocks.indexOf(b)] ?? b) })) }));
  const at = block!.sourceStart! + 9;
  const letter = { start: at, end: at, text: 'x' };

  it('says budget for a letter the document shows its paragraph cannot take, when no whole build is known to fit', () => {
    expect(createLayoutAhead({ config, budget: ROOMY }).declines(tracked, MARKDOWN, letter)).toBe('budget');
    expect(createLayoutAhead({ config, budget: ROOMY }).edit(tracked, MARKDOWN, letter).refused).toBe('budget');
    // No whole build: the paragraph's own reason.
    expect(createLayoutAhead({ config, budget: 0 }).declines(tracked, MARKDOWN, letter)).toBe('lever');
  });

  it('declines nothing such a letter once a whole build is known to fit, and lays it out whole', () => {
    const ahead = createLayoutAhead({ config, budget: ROOMY });
    // Readied beside the document the build gives: a build here paints as
    // it does, so whole builds are made.
    ahead.edit(doc, MARKDOWN, { start: at, end: at, text: '' });
    expect(ahead.declines(tracked, MARKDOWN, letter)).toBeUndefined();
    const result = ahead.edit(tracked, MARKDOWN, letter);
    expect(result.whole).toBe(true);
    expect(JSON.stringify(result.document!.pages)).toBe(JSON.stringify(buildDocument({ markdown: `${MARKDOWN.slice(0, at)}x${MARKDOWN.slice(at)}` }, config, createMeasurementCache()).pages));
  });

  it('declines nothing a letter that may keep its lines, and a letter in a heading only until a whole build is timed (#1856)', () => {
    const ahead = createLayoutAhead({ config, budget: ROOMY });
    const plain = doc.blocks.find((b) => b.type === 'paragraph' && !b.balancing)!;
    expect(ahead.declines(doc, MARKDOWN, { start: plain.sourceStart! + 9, end: plain.sourceStart! + 9, text: 'x' })).toBeUndefined();
    const titled = `# Hives\n\n${MARKDOWN}`;
    const titledDoc = buildDocument({ markdown: titled }, config, createMeasurementCache());
    const fresh = createLayoutAhead({ config, budget: ROOMY });
    expect(fresh.declines(titledDoc, titled, { start: 3, end: 3, text: 'x' })).toBe('budget');
    fresh.edit(titledDoc, titled, { start: 3, end: 3, text: '' });
    expect(fresh.declines(titledDoc, titled, { start: 3, end: 3, text: 'x' })).toBeUndefined();
    expect(createLayoutAhead({ config, budget: 0 }).declines(titledDoc, titled, { start: 3, end: 3, text: 'x' })).toBe('paragraph');
  });
});

describe('a whole build on a thread that lays the text out otherwise than the worker', () => {
  it('is not made while a build here does not paint as the document shown, and is again once one does', () => {
    const doc = buildDocument({ markdown: MARKDOWN }, config, createMeasurementCache());
    const plain = doc.blocks.find((b) => b.type === 'paragraph' && !b.balancing && b.lines.length > 2)!;
    const at = plain.sourceStart! + 9;
    const sentence = { start: at, end: at, text: SENTENCE };
    // The document shown as another thread laid it out: a line a little
    // wider than this thread measures it.
    const other: VDTDocument = structuredClone(doc);
    const page = other.pages[other.pages.length - 1]!;
    page.columns[page.columns.length - 1]!.blocks.at(-1)!.lines[0]!.bbox.width += 2.5;
    expect(page.index).not.toBe(plain.pageIndex);
    const ahead = createLayoutAhead({ config, budget: ROOMY });
    ahead.edit(other, MARKDOWN, { start: at, end: at, text: '' });
    expect(ahead.edit(other, MARKDOWN, sentence).refused).toBe('budget');
    // Readied again, two seconds on, beside a document this thread gives.
    const realNow = performance.now.bind(performance);
    performance.now = () => realNow() + 5000;
    try {
      ahead.edit(doc, MARKDOWN, { start: at, end: at, text: '' });
    } finally {
      performance.now = realNow;
    }
    const result = ahead.edit(doc, MARKDOWN, sentence);
    expect(result.whole).toBe(true);
    expect(JSON.stringify(result.document!.pages)).toBe(JSON.stringify(buildDocument({ markdown: `${MARKDOWN.slice(0, at)}${SENTENCE}${MARKDOWN.slice(at)}` }, config, createMeasurementCache()).pages));
  });
});
