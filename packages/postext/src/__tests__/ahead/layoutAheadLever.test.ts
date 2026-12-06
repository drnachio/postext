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
      const ahead = createLayoutAhead({ content: { editing }, config });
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
      const ahead = createLayoutAhead({ content: { editing }, config });
      const at = block!.sourceStart!;
      // A sentence taken out: the paragraph is lines shorter, lever or not.
      const result = ahead.edit(doc, MARKDOWN, { start: at, end: at + SENTENCE.length, text: '' });
      expect(result.document).toBeNull();
      expect(['lever', 'lines']).toContain(result.refused);
    });
  });
}
