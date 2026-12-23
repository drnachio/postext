// #1810: a heading set in a design is a band of several texts. The number
// and the label the design writes take the heading's source range, and
// only the title mirrors its characters. The caret of an offset of the
// title stands in the title, at that character.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { bandTitleBlocks, caretAt, caretLineRange, caretRect, moveCaret, rangeRects } from '../../geometry/index.js';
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

// The number first, as a design that sets it large at the band's side
// writes it: the block a caret must not be drawn on comes before the title.
const NUMBER: DesignElement = {
  kind: 'text', id: 'number', content: '{chapterNumber}', fontSize: pt(60), lineHeight: 1,
  placement: { anchor: { to: 'container', edge: 'top-right' }, size: { width: pt(60), height: 'auto' } },
};
const LABEL: DesignElement = {
  kind: 'text', id: 'label', content: 'CHAPTER {chapterNumber}', fontSize: pt(8), lineHeight: 1.2,
  placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: pt(200), height: 'auto' } },
};
const TITLE: DesignElement = {
  kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(20), lineHeight: 1.2,
  placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(30) }, size: { width: pt(250), height: 'auto' } },
};

const config = (elements: DesignElement[]): PostextConfig => ({
  page: { dpi: 72, width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  layout: { layoutType: 'single' },
  headings: { balancing: { enabled: false }, levels: [{
    level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' },
    advancedDesign: { enabled: true, slot: { elements } },
  }] },
});

const MARKDOWN = 'Before the chapter.\n\n# Setting the line\n\nBody text of the chapter.\n';
const HASH = MARKDOWN.indexOf('#');
const START = MARKDOWN.indexOf('Setting');
const END = START + 'Setting the line'.length;

const build = (elements: DesignElement[], editing: boolean): VDTDocument =>
  buildDocument({ markdown: MARKDOWN, ...(editing ? { editing: true } : {}) }, config(elements), createMeasurementCache());

function titleBlock(doc: VDTDocument): { pageIndex: number; title: VDTDesignTextBlock } {
  for (let pageIndex = 0; pageIndex < doc.pages.length; pageIndex++) {
    const title = bandTitleBlocks(doc, pageIndex).find((b) => b.sourceMap !== undefined);
    if (title) return { pageIndex, title };
  }
  throw new Error('no title in a band');
}

const inside = (p: { x: number; y: number }, block: VDTDesignTextBlock): boolean =>
  p.x >= block.bbox.x - 0.01 && p.x <= block.bbox.x + block.bbox.width + 0.01
  && p.y >= block.bbox.y - 2 && p.y <= block.bbox.y + block.bbox.height + 2;

describe.each([
  ['the number, the label and the title', [NUMBER, LABEL, TITLE]],
  ['the title first', [TITLE, LABEL, NUMBER]],
  ['the title alone', [TITLE]],
])('the caret of a title set in a heading design (#1810): %s', (_name, elements) => {
  describe.each([['print', false], ['the editing layout', true]])('in %s', (_layout, editing) => {
    const doc = build(elements, editing);
    const { pageIndex, title } = titleBlock(doc);

    it('the design writes its number and its label over the heading range', () => {
      const band = bandTitleBlocks(doc, pageIndex);
      expect(band.filter((b) => b.sourceMap === undefined).length).toBe(elements.length - 1);
      expect(title.sourceStart).toBe(START);
      expect(title.sourceEnd).toBe(END);
    });

    it('every offset of the title has its own place in the title, in order along the line', () => {
      for (const options of [undefined, { affinity: 'downstream' as const }, { affinity: 'upstream' as const }]) {
        let last = -Infinity;
        for (let offset = START; offset <= END; offset++) {
          const caret = caretRect(doc, offset, options)!;
          const at = `offset ${offset}, ${options?.affinity ?? 'no affinity'}`;
          expect(caret, at).not.toBeNull();
          expect(caret.pageIndex, at).toBe(pageIndex);
          expect(inside(caret.from, title) && inside(caret.to, title), `${at}: ${JSON.stringify(caret)} in ${JSON.stringify(title.bbox)}`).toBe(true);
          // As tall as the title's line, not as the number.
          expect(Math.abs(caret.to.y - caret.from.y), at).toBeLessThan(30);
          expect(caret.from.x, at).toBeGreaterThan(last + 0.01);
          last = caret.from.x;
        }
      }
    });

    it('the marker before the title takes the caret to the title start', () => {
      const first = caretRect(doc, START)!;
      for (let offset = HASH; offset < START; offset++) {
        const caret = caretRect(doc, offset)!;
        expect(caret.from, `offset ${offset}`).toEqual(first.from);
        expect(caret.to, `offset ${offset}`).toEqual(first.to);
      }
    });

    it('Right and Left walk the title a character at a time, in and out of it', () => {
      const before = MARKDOWN.indexOf('.') + 1;
      const body = MARKDOWN.indexOf('Body');
      let at = moveCaret(doc, MARKDOWN, { offset: before }, 'right');
      expect(at.offset).toBe(START);
      for (let offset = START + 1; offset <= END; offset++) {
        at = moveCaret(doc, MARKDOWN, at, 'right');
        expect(at.offset, `right to ${offset}`).toBe(offset);
      }
      at = moveCaret(doc, MARKDOWN, at, 'right');
      expect(at.offset).toBe(body);
      at = moveCaret(doc, MARKDOWN, at, 'left');
      expect(at.offset).toBe(END);
      for (let offset = END - 1; offset >= START; offset--) {
        at = moveCaret(doc, MARKDOWN, at, 'left');
        expect(at.offset, `left to ${offset}`).toBe(offset);
      }
      expect(moveCaret(doc, MARKDOWN, at, 'left').offset).toBe(before);
    });

    it('Home, End, a word and a line at a time move in the title', () => {
      const the = MARKDOWN.indexOf('the line');
      expect(moveCaret(doc, MARKDOWN, { offset: the }, 'lineStart').offset).toBe(START);
      expect(moveCaret(doc, MARKDOWN, { offset: the }, 'lineEnd').offset).toBe(END);
      expect(moveCaret(doc, MARKDOWN, { offset: START }, 'nextWord').offset).toBe(START + 'Setting'.length);
      expect(moveCaret(doc, MARKDOWN, { offset: END }, 'previousWord').offset).toBe(MARKDOWN.indexOf('line', START));
      const body = MARKDOWN.indexOf('Body');
      const down = moveCaret(doc, MARKDOWN, { offset: the }, 'down');
      expect(down.offset).toBeGreaterThanOrEqual(body);
      const up = moveCaret(doc, MARKDOWN, { offset: body + 3 }, 'up');
      expect(up.offset).toBeGreaterThanOrEqual(START);
      expect(up.offset).toBeLessThanOrEqual(END);
      expect(caretLineRange(doc, { offset: the }, { markdown: MARKDOWN })).toEqual({ start: START, end: END, text: 'Setting the line' });
    });

    it('a selection of the title is painted on the title alone', () => {
      const rects = rangeRects(doc, { start: START, end: END });
      expect(rects.length).toBe(1);
      for (const corner of rects[0]!.quad) expect(inside(corner, title), JSON.stringify(rects[0]!.quad)).toBe(true);
    });

    it('a click on the caret of an offset answers that offset', () => {
      for (let offset = START; offset <= END; offset++) {
        const caret = caretRect(doc, offset)!;
        const hit = caretAt(doc, pageIndex, caret.from.x, (caret.from.y + caret.to.y) / 2);
        expect(hit?.offset, `offset ${offset}`).toBe(offset);
      }
    });
  });
});

describe("the caret of a part's title set in a design (#1810)", () => {
  const PART_NUMBER: DesignElement = {
    kind: 'text', id: 'part-number', content: 'Part {partNumber}', fontSize: pt(40), lineHeight: 1,
    placement: { anchor: { to: 'page', edge: 'top-right' }, size: { width: pt(200), height: 'auto' } },
  };
  const PART_TITLE: DesignElement = {
    kind: 'text', id: 'part-title', content: '{titleText}', fontSize: pt(20), lineHeight: 1.2,
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: pt(20), y: pt(120) }, size: { width: pt(300), height: 'auto' } },
  };
  const markdown = 'Before the part.\n\n:::part{number="II" title="Foundations of type"}\n:::\n\n# One\n\nBody text of the chapter.\n';
  const start = markdown.indexOf('Foundations');
  const end = start + 'Foundations of type'.length;
  const doc = buildDocument({ markdown, editing: true }, {
    page: { dpi: 72, width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
    layout: { layoutType: 'single' },
    headings: { balancing: { enabled: false }, levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }] },
    parts: { breakBefore: { parity: 'any' }, design: { elements: [PART_NUMBER, PART_TITLE] } },
  }, createMeasurementCache());
  const { pageIndex, title } = titleBlock(doc);

  it('the title mirrors the attribute that holds it', () => {
    expect(doc.pages[pageIndex]!.partInfo).toBeDefined();
    expect(title.sourceStart).toBe(start);
    expect(title.sourceEnd).toBe(end);
  });

  it('every offset of the title has its own place in the title, and a click comes back to it', () => {
    let last = -Infinity;
    for (let offset = start; offset <= end; offset++) {
      const caret = caretRect(doc, offset)!;
      expect(inside(caret.from, title) && inside(caret.to, title), `offset ${offset}`).toBe(true);
      expect(caret.from.x, `offset ${offset}`).toBeGreaterThan(last + 0.01);
      last = caret.from.x;
      expect(caretRect(doc, offset, { affinity: 'downstream' }), `offset ${offset}`).toEqual(caret);
      expect(caretRect(doc, offset, { affinity: 'upstream' }), `offset ${offset}`).toEqual(caret);
      expect(caretAt(doc, pageIndex, caret.from.x, (caret.from.y + caret.to.y) / 2)?.offset, `offset ${offset}`).toBe(offset);
    }
  });

  it('the arrows walk it, between the text before the part and the chapter after it', () => {
    const before = markdown.indexOf('.') + 1;
    let at = moveCaret(doc, markdown, { offset: before }, 'right');
    expect(at.offset).toBe(start);
    for (let offset = start + 1; offset <= end; offset++) {
      at = moveCaret(doc, markdown, at, 'right');
      expect(at.offset, `right to ${offset}`).toBe(offset);
    }
    expect(moveCaret(doc, markdown, at, 'right').offset).toBe(markdown.indexOf('One'));
    expect(moveCaret(doc, markdown, { offset: start + 4 }, 'lineStart').offset).toBe(start);
    expect(moveCaret(doc, markdown, { offset: start + 4 }, 'lineEnd').offset).toBe(end);
  });
});

describe('the caret of a title a heading draws in its own design, inside the column (#1810)', () => {
  const markdown = 'Before the section.\n\n## Setting the line\n\nBody text of the section.\n';
  const start = markdown.indexOf('Setting');
  const end = start + 'Setting the line'.length;
  const doc = buildDocument({ markdown, editing: true }, {
    page: { dpi: 72, width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
    layout: { layoutType: 'single' },
    headings: { balancing: { enabled: false }, levels: [{ level: 2, advancedDesign: { enabled: true, slot: { elements: [NUMBER, LABEL, TITLE] } } }] },
  }, createMeasurementCache());
  const { pageIndex, title } = titleBlock(doc);
  const owner = doc.blocks.find((b) => b.designOverlay)!;
  // The overlay's texts stand in the heading's own box.
  const onTitle = (p: { x: number; y: number }): boolean => inside(p, title) || inside({ x: p.x - owner.bbox.x, y: p.y - owner.bbox.y }, title);

  it('the heading draws its title in an overlay', () => {
    expect(owner.type).toBe('heading');
    expect(title.sourceStart).toBe(start);
    expect(title.sourceEnd).toBe(end);
  });

  it('every offset of the title has its own place in the title, and a click comes back to it', () => {
    let last = -Infinity;
    for (let offset = markdown.indexOf('##'); offset <= end; offset++) {
      const caret = caretRect(doc, offset)!;
      expect(caret.blockId, `offset ${offset}`).toBe(owner.id);
      expect(onTitle(caret.from) && onTitle(caret.to), `offset ${offset}: ${JSON.stringify(caret)} in ${JSON.stringify(title.bbox)} of ${JSON.stringify(owner.bbox)}`).toBe(true);
      expect(Math.abs(caret.to.y - caret.from.y), `offset ${offset}`).toBeLessThan(30);
      if (offset <= start) continue;
      expect(caret.from.x, `offset ${offset}`).toBeGreaterThan(last + 0.01);
      last = caret.from.x;
      expect(caretRect(doc, offset, { affinity: 'upstream' }), `offset ${offset}`).toEqual(caret);
      expect(caretAt(doc, pageIndex, caret.from.x, (caret.from.y + caret.to.y) / 2)?.offset, `offset ${offset}`).toBe(offset);
    }
  });

  it('the arrows walk it', () => {
    let at = moveCaret(doc, markdown, { offset: markdown.indexOf('.') + 1 }, 'right');
    expect(at.offset).toBe(start);
    for (let offset = start + 1; offset <= end; offset++) {
      at = moveCaret(doc, markdown, at, 'right');
      expect(at.offset, `right to ${offset}`).toBe(offset);
    }
    expect(moveCaret(doc, markdown, at, 'right').offset).toBe(markdown.indexOf('Body'));
    expect(moveCaret(doc, markdown, { offset: markdown.indexOf('Body') + 2 }, 'up').offset).toBeLessThanOrEqual(end);
  });
});

it('keeps the spaces between words when adjacent breaks precede a title wrap (#2623)', () => {
  const title = 'Autumn rain' + '\\\\'.repeat(2) + 'and the chart of the hidden harbour';
  const markdown = '# ' + title + ' {#sea}\n\nLog book.';
  const cfg = config([{ ...TITLE, overflow: 'wrap' }]);
  const doc = buildDocument({ markdown }, {
    ...cfg, page: { ...cfg.page, width: pt(208) },
  }, createMeasurementCache());
  const owner = doc.blocks.find(b => b.type === 'heading')!;
  expect(owner.lines.length).toBeGreaterThan(1);
  expect(owner.sourceEnd).toBe(markdown.indexOf(' {'));
  const painted = titleBlock(doc).title;
  expect(painted.lines.map(l => l.text).join(' ')).toBe('Autumn rain and the chart of the hidden harbour');
  const end = markdown.indexOf(' {');
  expect(painted.sourceEnd).toBe(end);
  const last = rangeRects(doc, { start: end - 1, end });
  expect(last).toHaveLength(1);
  expect(last[0]!.rect.width).toBeCloseTo(7);
});
