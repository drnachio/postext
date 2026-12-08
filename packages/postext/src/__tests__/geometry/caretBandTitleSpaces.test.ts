// #1858: in the editing layout the spaces typed at a heading's end are the
// title's (#1856). A title set in an opener band is read back from the
// heading's lines, which leave them out: the band's text and its map kept
// their lengths apart and the map was dropped, so that every caret of the
// title stood where a share of the band's width put it. The band's title
// now keeps the spaces, which hang after its last line as they do in the
// flow: each letter keeps its caret, and a caret after each space stands a
// step to the right of the one before.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import { bandTitleBlocks, caretAt, caretRect, moveCaret, rangeRects } from '../../geometry/index.js';
import type { DesignElement, PostextConfig, VDTDocument } from '../../index.js';
import type { VDTDesignTextBlock } from '../../vdt.js';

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

const title = (content: string): DesignElement => ({
  kind: 'text', id: 'title', content, fontSize: pt(20), lineHeight: 1.2,
  placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(30) }, size: { width: pt(250), height: 'auto' } },
});
const LEAD: DesignElement = {
  kind: 'text', id: 'lead', content: '{attr.lead}', fontSize: pt(10), lineHeight: 1.2,
  placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(80) }, size: { width: pt(250), height: 'auto' } },
};

const config = (content = '{titleText}'): PostextConfig => ({
  page: { dpi: 72, width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  layout: { layoutType: 'single' },
  headings: { balancing: { enabled: false }, levels: [{
    level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' },
    advancedDesign: { enabled: true, slot: { elements: [title(content), LEAD] } },
  }] },
});

const TITLE = 'Setting the line';
const START = 2;
const END = START + TITLE.length;
const written = (spaces: number, attrs = true): string => `# ${TITLE}${' '.repeat(spaces)}${attrs ? ' {lead="A lead"}' : ''}\n\nBody text.\n`;
const build = (markdown: string, editing = true, content?: string): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config(content), createMeasurementCache());
const bandTitle = (doc: VDTDocument): VDTDesignTextBlock => bandTitleBlocks(doc, 0).find((b) => b.elementId === 'title')!;

describe.each([
  ['with attributes', true],
  ['without attributes', false],
])('a title in an opener band that ends with typed spaces (#1858), %s', (_name, attrs) => {
  // Without attributes the spaces are the title's from the first (#1805);
  // with them, the one before the block is its separator (#1856), which
  // `written` writes.
  const typedAt = (spaces: number) => written(spaces, attrs);
  const plain = build(written(0, attrs));

  it.each([1, 2, 3])('keeps its map with %i typed spaces', (spaces) => {
    const band = bandTitle(build(typedAt(spaces)));
    expect(band.lines.map((l) => l.text)).toEqual([TITLE]);
    expect(band.sourceText).toBe(TITLE + ' '.repeat(spaces));
    expect(band.sourceMap).toEqual(Array.from({ length: TITLE.length + spaces }, (_, i) => START + i));
  });

  it.each([1, 2, 3])('keeps the caret of each letter, and a caret a step right after each of %i spaces', (spaces) => {
    const doc = build(typedAt(spaces));
    for (let offset = START; offset <= END; offset++) expect(caretRect(doc, offset), `offset ${offset}`).toEqual(caretRect(plain, offset));
    const end = caretRect(doc, END)!;
    let before = end;
    for (let k = 1; k <= spaces; k++) {
      const caret = caretRect(doc, END + k)!;
      expect(caret.blockId, `space ${k}`).toBe('band0');
      expect(caret.from.y, `space ${k}`).toBeCloseTo(end.from.y, 6);
      expect(caret.to.y, `space ${k}`).toBeCloseTo(end.to.y, 6);
      expect(caret.from.x - before.from.x, `space ${k}`).toBeCloseTo(7, 6);
      expect(caret, `space ${k} with affinity`).toEqual(caretRect(doc, END + k, { affinity: 'downstream' }));
      // A click there comes back to it.
      expect(caretAt(doc, 0, caret.from.x, (caret.from.y + caret.to.y) / 2)?.offset, `space ${k}`).toBe(END + k);
      before = caret;
    }
  });

  it('walks the spaces a key at a time, and selects them after the letters', () => {
    const spaces = 2;
    const markdown = typedAt(spaces);
    const doc = build(markdown);
    let at = { offset: END - 1 };
    for (let offset = END; offset <= END + spaces; offset++) {
      at = moveCaret(doc, markdown, at, 'right');
      expect(at.offset, `right to ${offset}`).toBe(offset);
    }
    expect(moveCaret(doc, markdown, at, 'right').offset).toBe(markdown.indexOf('Body'));
    expect(moveCaret(doc, markdown, { offset: START + 3 }, 'lineEnd').offset).toBe(END + spaces);
    const [piece, ...more] = rangeRects(doc, { start: END, end: END + spaces });
    expect(more).toEqual([]);
    expect(piece!.blockId).toBe('band0');
    expect(piece!.quad[0].x).toBeCloseTo(caretRect(doc, END)!.from.x, 6);
    expect(piece!.quad[1].x).toBeCloseTo(caretRect(doc, END + spaces)!.from.x, 6);
  });

  it('sets the band as in print without the option', () => {
    const doc = build(typedAt(2), false);
    const band = bandTitle(doc);
    expect(band.sourceText).toBe(TITLE);
    expect(band.sourceMap).toHaveLength(TITLE.length);
    expect(band.lines).toEqual(bandTitle(build(written(0, attrs), false)).lines);
  });
});

describe('typed spaces at the end of a title the design prints with more text (#1858)', () => {
  it('hang after a title printed last', () => {
    const doc = build(written(2), true, 'Ch. {titleText}');
    const band = bandTitle(doc);
    expect(band.sourceText).toBe(`Ch. ${TITLE}  `);
    expect(band.sourcePrefixLen).toBe(4);
    const end = caretRect(doc, END)!;
    expect(caretRect(doc, END + 2)!.from.x - end.from.x).toBeCloseTo(14, 6);
  });

  it('give way to what the design prints after the title', () => {
    const doc = build(written(2), true, '{titleText}.');
    const band = bandTitle(doc);
    expect(band.sourceText).toBe(`${TITLE}.`);
    expect(band.sourceMap).toEqual([...Array.from({ length: TITLE.length }, (_, i) => START + i), END + 2]);
    // Each letter keeps its caret; the spaces stand where the title ends.
    const plain = build(written(0), true, '{titleText}.');
    for (let offset = START; offset <= END; offset++) expect(caretRect(doc, offset), `offset ${offset}`).toEqual(caretRect(plain, offset));
    expect(caretRect(doc, END + 2)).toEqual(caretRect(doc, END));
  });
});

describe('a space typed at the end of a title in an opener band, laid out ahead (#1858)', () => {
  it('is laid out as the build lays it out, and its caret stands after it, key after key', () => {
    let markdown = written(0);
    let doc = build(markdown);
    const ahead = createLayoutAhead({ content: { editing: true }, config: config(), budget: 1e6 });
    ahead.edit(doc, markdown, { start: END, end: END, text: '' });
    let at = END;
    let before = caretRect(doc, at)!;
    for (const key of [' ', ' ', 'B', 'e', 'e', 's']) {
      const result = ahead.edit(doc, markdown, { start: at, end: at, text: key });
      expect(result.refused, `key ${JSON.stringify(key)}`).toBeUndefined();
      markdown = result.markdown!;
      doc = result.document!;
      at++;
      const built = build(markdown);
      expect(JSON.stringify(doc.pages), `key ${JSON.stringify(key)}`).toBe(JSON.stringify(built.pages));
      const caret = caretRect(doc, at)!;
      expect(caret).toEqual(caretRect(built, at));
      expect(caret.blockId).toBe('band0');
      expect(caret.from.y).toBeCloseTo(before.from.y, 6);
      // The design centres the title: the key moves the line, and its
      // caret stands after the caret before it.
      expect(caret.from.x - caretRect(doc, at - 1)!.from.x, `key ${JSON.stringify(key)}`).toBeCloseTo(7, 6);
      before = caret;
    }
    expect(markdown).toBe(`# ${TITLE}  Bees {lead="A lead"}\n\nBody text.\n`);
  });
});
