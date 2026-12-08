// #1867: under the editing layout a forced break has its line in a title an
// opener band paints and in the text an exercise sets (a statement, an
// option, the sides of a pair a box draws): the caret before the break
// stands at the end of the line it ends, the caret after it at the start
// of the line it opens. Print sets them as it did.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretRect } from '../../geometry/index.js';
import { caretPieces } from '../../geometry/caretText.js';
import type { DesignElement, PostextConfig, VDTDocument } from '../../index.js';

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
const mm = (value: number) => ({ value, unit: 'mm' as const });

const title: DesignElement = {
  kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(20), lineHeight: 1.2,
  placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(30) }, size: { width: pt(250), height: 'auto' } },
};
const opener: PostextConfig = {
  page: { dpi: 72, width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  bodyText: { textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  layout: { layoutType: 'single' },
  headings: { balancing: { enabled: false }, levels: [{
    level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' },
    advancedDesign: { enabled: true, slot: { elements: [title] } },
  }] },
};
const plain: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};

const build = (markdown: string, config: PostextConfig, editing = true): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

interface Spot { page: number; x: number; top: number; bottom: number }
function spot(doc: VDTDocument, offset: number): Spot {
  const c = caretRect(doc, offset);
  expect(c, `a caret at ${offset}`).not.toBeNull();
  return { page: c!.pageIndex, x: c!.from.x, top: Math.min(c!.from.y, c!.to.y), bottom: Math.max(c!.from.y, c!.to.y) };
}
const sameRow = (a: Spot, b: Spot): boolean => a.page === b.page && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 0;

/** `markdown` with `text` typed after `after`'s first match: the text, the
 *  offset of the break and of the character before it. */
function typed(markdown: string, after: string, text: string): { markdown: string; at: number } {
  const at = markdown.indexOf(after) + after.length;
  expect(at).toBeGreaterThanOrEqual(after.length);
  return { markdown: markdown.slice(0, at) + text + markdown.slice(at), at };
}

/** The caret before the break on the row of the character before it, the
 *  caret after it on a row below, at its start: the character after the
 *  break, when there is one, to its right on that row. */
function expectRowOpened(doc: VDTDocument, at: number, length: number, next = false): void {
  const prior = spot(doc, at - 1);
  const ending = spot(doc, at);
  expect(sameRow(prior, ending), 'the caret before the break ends its row').toBe(true);
  const opened = spot(doc, at + length);
  expect(opened.page).toBe(ending.page);
  expect(opened.top, 'the caret after the break is on a row below').toBeGreaterThan(ending.bottom - 1);
  if (next) {
    const further = spot(doc, at + length + 1);
    expect(sameRow(opened, further)).toBe(true);
    expect(further.x).toBeGreaterThan(opened.x);
  }
}

describe('a forced break in a title an opener band paints (#1867)', () => {
  const markdown = '# Setting the line\n\nBody text.\n';

  it('at its end opens an empty row, the caret after it there', () => {
    const t = typed(markdown, 'the line', '\\\\ ');
    const doc = build(t.markdown, opener);
    expectRowOpened(doc, t.at, 3);
    // The caret after the break stays on the title's page.
    expect(spot(doc, t.at + 3).page).toBe(spot(doc, 2).page);
  });

  it('in its middle starts a row', () => {
    const t = typed(markdown, '# Setting ', '\\\\ ');
    expectRowOpened(build(t.markdown, opener), t.at, 3, true);
  });

  it('with attributes after the title', () => {
    const t = typed('# Setting the line {lead="A lead"}\n\nBody text.\n', 'the line', '\\\\ ');
    expectRowOpened(build(t.markdown, opener), t.at, 3);
  });
});

const CHOICE = ':::exercise\nWhich of these does the configuration decide?\n\n- [ ] The words of a heading\n- [x] The colour of the band\n:::\n\nAfter.\n';
const MATCH = ':::exercise\nJoin each output with what it is for.\n\n- PDF/X -> The printer\n- EPUB -> An e-reader\n- SCORM -> A learning platform\n:::\n\nAfter.\n';

describe('a forced break in the text of an exercise (#1867)', () => {
  it('at the end of its statement opens an empty line', () => {
    const t = typed(CHOICE, 'decide?', '\\\n');
    expectRowOpened(build(t.markdown, plain), t.at, 2);
  });

  it('at the end of an option opens an empty line', () => {
    const t = typed(CHOICE, 'of a heading', '\\\\ ');
    const doc = build(t.markdown, plain);
    expectRowOpened(doc, t.at, 3);
    // The next option keeps its own line, below the empty one.
    expect(spot(doc, CHOICE.indexOf('The colour') + 3).top).toBeGreaterThan(spot(doc, t.at + 3).bottom - 1);
  });

  it('in the middle of an option starts a line', () => {
    const t = typed(CHOICE, 'The words ', '\\\\ ');
    expectRowOpened(build(t.markdown, plain), t.at, 3, true);
  });

  it('at the end of a pair the box draws opens an empty row', () => {
    for (const after of ['The printer', 'A learning platform']) {
      const t = typed(MATCH, after, '\\\\ ');
      expectRowOpened(build(t.markdown, plain), t.at, 3);
    }
  });

  it('in the middle of a pair the box draws starts a row, the space before it taken', () => {
    const t = typed(MATCH, 'A learning ', '\\\\ ');
    expectRowOpened(build(t.markdown, plain), t.at, 3, true);
  });

  it('at the end of a true or false statement opens a line, its marks there', () => {
    const tf = ':::exercise{type=truefalse}\nMark each.\n\n- [x] Bees make honey from flowers.\n- [ ] A lemon tree grows in a day.\n:::\n\nAfter.\n';
    for (const after of ['from flowers.', 'in a day.']) {
      const t = typed(tf, after, '\\\\ ');
      expectRowOpened(build(t.markdown, plain), t.at, 3);
    }
  });

  it('at the end of an option set in a row opens a line, the options after it there', () => {
    const cols = ':::exercise{columns=3}\nChoose.\n\n1. A plant needs:\n   - [ ] stones\n   - [x] water\n   - [ ] sand\n:::\n\nAfter.\n';
    const t = typed(cols, 'stones', '\\\\ ');
    const doc = build(t.markdown, plain);
    expectRowOpened(doc, t.at, 3);
    expect(sameRow(spot(doc, t.at + 3), spot(doc, t.markdown.indexOf('water') + 1))).toBe(true);
  });

  it('in print, the box draws the pair as it did', () => {
    const t = typed(MATCH, 'A learning ', '\\\\ ');
    const before = spot(build(t.markdown, plain, false), MATCH.indexOf('A learning'));
    const after = spot(build(t.markdown, plain, false), t.at + 3);
    expect(sameRow(before, after)).toBe(true);
  });
});

describe('a forced break whose line goes to the next page (#1867)', () => {
  const loose: PostextConfig = { ...plain, bodyText: { ...plain.bodyText, avoidWidows: false, avoidOrphans: false } };
  it('keeps the caret before it on its page and puts the one after it on the opened line', () => {
    // Paragraphs or list items until the last one closes a page: the
    // line its break opens starts the next page, a piece of its own.
    for (const [sep, brk] of [['\n\n', '\\\n'], ['\n- ', '\\\\ ']] as const) {
    let checked = false;
    for (let n = 10; n < 80 && !checked; n++) {
      const lines = Array.from({ length: n }, (_, k) => `Line ${k + 1}.`);
      const markdown = `${sep === '\n- ' ? '- ' : ''}${lines.join(sep)}\n`;
      const t = typed(markdown, `Line ${n}.`, brk);
      const doc = build(t.markdown, loose);
      if (!doc.blocks.some((b) => b.id.includes('-cont-'))) continue;
      checked = true;
      // The piece is no paragraph an exercise composed (whose range is
      // its anchor, as this one's is the opened line's place).
      for (const piece of doc.blocks.filter((b) => b.id.includes('-cont-'))) expect(caretPieces(doc, piece)).toBeUndefined();
      const prior = spot(doc, t.at - 1);
      const ending = spot(doc, t.at);
      expect(sameRow(prior, ending), 'the caret before the break ends its row').toBe(true);
      const opened = spot(doc, t.at + brk.length);
      expect(opened.page).toBe(ending.page + 1);
    }
    expect(checked, 'a break whose line starts a page').toBe(true);
    }
  });
});
