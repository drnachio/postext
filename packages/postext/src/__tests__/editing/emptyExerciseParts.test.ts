// #1863: in the editing layout an empty part of an exercise has a place on
// the page and a caret of its own, as an empty paragraph has in running text
// (#1788): a paragraph of the statement written as three blank lines, an
// option with no text, an item with no text among the pairs to join (and a
// pair with an empty side), and an empty word of a word bank. Each caret
// stands on a later line or chip than the caret at the end of the part
// before it; a click there answers its offset; print is as before; and the
// key that writes the part, a letter typed in it and the keys that take
// them out again are laid out ahead as the build lays them out.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import { caretAt, caretRect, moveCaret } from '../../geometry/index.js';
import { CHIP_PLACEHOLDER, PLACE_CHIP_STYLE } from '../../parse/inlineFormatting.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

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
const horizontal: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
  // The pairs in two columns of text, not drawn (`match.look: 'letters'`).
  exerciseStyles: [{ id: 'rows', name: 'Rows', match: { look: 'letters' } }],
} as PostextConfig;
const vertical: PostextConfig = { ...horizontal, layout: { writingMode: 'vertical-rl', layoutType: 'single' } };

/**
 * An exercise written without the empty part (`base`), and the key that
 * writes it: `text` typed at the end of `after`. `place`: where the empty
 * part's words are typed, in the text after the key, counted from where
 * the key was typed. `before`: the end of the part before it, found by
 * `beforeWord` in the text (the left side of the pair before, for a pair).
 * `next`: a caret at `before` moves to the place with `next`.
 */
interface Case {
  base: string;
  after: string;
  text: string;
  place: number;
  beforeWord: string;
  next?: true;
}

const CASES: Record<string, Case> = {
  // Enter at the end of the statement: three blank lines, an empty
  // paragraph on the middle one.
  statement: { base: ':::exercise{level=1}\nWhich of these?\n\n- [ ] One\n- [x] Two\n:::\n', after: 'these?', text: '\n\n', place: 2, beforeWord: 'these?', next: true },
  option: { base: ':::exercise{level=1}\nWhich of these?\n\n- [ ] One\n- [x] Two\n:::\n', after: 'One', text: '\n- [ ] ', place: 7, beforeWord: 'One', next: true },
  truefalse: { base: ':::exercise{type=truefalse}\nTrue or false?\n\n- [x] The Sun is a star.\n- [ ] The Moon is a planet.\n:::\n', after: 'a star.', text: '\n- [ ] ', place: 7, beforeWord: 'a star.', next: true },
  order: { base: ':::exercise{type=order}\nPut them in order.\n\n1. Plant the seed\n2. Water the soil\n:::\n', after: 'the seed', text: '\n2. ', place: 4, beforeWord: 'the seed', next: true },
  // An item with no text among the pairs: drawn, and in rows of text.
  pair: { base: ':::exercise{level=1}\nJoin them.\n\n- PDF -> The printer\n- EPUB -> The reader\n:::\n', after: 'The printer', text: '\n- ', place: 3, beforeWord: 'PDF' },
  pairInRows: { base: ':::exercise{level=1 style=rows}\nJoin them.\n\n- PDF -> The printer\n- EPUB -> The reader\n:::\n', after: 'The printer', text: '\n- ', place: 3, beforeWord: 'PDF' },
  // Both sides empty: the caret of the left one.
  pairBothEmpty: { base: ':::exercise{level=1}\nJoin them.\n\n- PDF -> The printer\n- EPUB -> The reader\n:::\n', after: 'The printer', text: '\n- ->', place: 3, beforeWord: 'PDF' },
  pairBothEmptyInRows: { base: ':::exercise{level=1 style=rows}\nJoin them.\n\n- PDF -> The printer\n- EPUB -> The reader\n:::\n', after: 'The printer', text: '\n- ->', place: 3, beforeWord: 'PDF' },
  // The right side empty: its caret past the arrow, beyond the left side.
  pairRightEmpty: { base: ':::exercise{level=1 shuffle=false}\nJoin them.\n\n- PDF -> The printer\n- EPUB -> The reader\n:::\n', after: 'The printer', text: '\n- TXT ->', place: 9, beforeWord: 'TXT' },
  pairRightEmptyInRows: { base: ':::exercise{level=1 style=rows shuffle=false}\nJoin them.\n\n- PDF -> The printer\n- EPUB -> The reader\n:::\n', after: 'The printer', text: '\n- TXT ->', place: 9, beforeWord: 'TXT' },
  // A word of the bank with nothing written: between two words, and last.
  bank: { base: ':::exercise{level=1 bank}\nComplete it.\n\n1. The roots take in [[water]].\n\n::bank[margin | column]\n:::\n', after: 'margin', text: ' | ', place: 3, beforeWord: 'margin', next: true },
  bankLast: { base: ':::exercise{level=1 bank}\nComplete it.\n\n1. The roots take in [[water]].\n\n::bank[margin | column]\n:::\n', after: 'column', text: ' | ', place: 3, beforeWord: 'column', next: true },
};

/** The text after the key that writes the empty part, and where the key
 *  was typed. */
const written = (c: Case): { markdown: string; at: number } => {
  const at = c.base.indexOf(c.after) + c.after.length;
  return { markdown: c.base.slice(0, at) + c.text + c.base.slice(at), at };
};
const placeOf = (c: Case): number => written(c).at + c.place;
const beforeOf = (c: Case): number => {
  const { markdown } = written(c);
  return markdown.indexOf(c.beforeWord) + c.beforeWord.length;
};

const MODES = { horizontal, vertical } as const;

const buildWith = (markdown: string, config: PostextConfig, editing = true): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

/** Whether caret `c` stands on a later line than `b`, or later on the same
 *  line (a later chip): down the page across the lines and to the right
 *  along them, or on a vertical page to the left across the lines and down
 *  along them. */
function later(b: { from: { x: number; y: number } }, c: { from: { x: number; y: number } }, mode: 'horizontal' | 'vertical'): boolean {
  const [across, along] = mode === 'horizontal' ? [c.from.y - b.from.y, c.from.x - b.from.x] : [b.from.x - c.from.x, c.from.y - b.from.y];
  return across > 0.5 || (Math.abs(across) <= 0.5 && along > 0.5);
}

describe.each(Object.keys(MODES) as (keyof typeof MODES)[])('an empty part of an exercise in a %s book (#1863)', (mode) => {
  const config = MODES[mode];

  describe.each(Object.entries(CASES))('%s', (_name, c) => {
    const { markdown } = written(c);
    const PLACE = placeOf(c);
    const doc = buildWith(markdown, config);

    it('has a caret of its own, later than the end of the part before it', () => {
      const caret = caretRect(doc, PLACE);
      const before = caretRect(doc, beforeOf(c));
      expect(caret).not.toBeNull();
      expect(before).not.toBeNull();
      expect(later(before!, caret!, mode), `${JSON.stringify(before)} → ${JSON.stringify(caret)}`).toBe(true);
    });

    it('answers a click on it with its offset', () => {
      const caret = caretRect(doc, PLACE)!;
      const hit = caretAt(doc, caret.pageIndex, (caret.from.x + caret.to.x) / 2, (caret.from.y + caret.to.y) / 2);
      expect(hit?.offset).toBe(PLACE);
    });

    it('is reached by the caret from the part before it', () => {
      if (!c.next) return;
      expect(moveCaret(doc, markdown, { offset: beforeOf(c), affinity: 'upstream' }, 'next').offset).toBe(PLACE);
    });

    it('takes the first letter typed there, on its line, its caret one letter on', () => {
      const typed = buildWith(markdown.slice(0, PLACE) + 'x' + markdown.slice(PLACE), config);
      const empty = caretRect(doc, PLACE)!;
      const start = caretRect(typed, PLACE)!;
      const end = caretRect(typed, PLACE + 1)!;
      // Where the line stands across the page: the letter is set on the
      // empty part's line (a chip grows round it, a text set flush with
      // its end moves back by it).
      const across = (k: { from: { x: number; y: number } }) => (mode === 'horizontal' ? k.from.y : k.from.x);
      expect(start.pageIndex).toBe(empty.pageIndex);
      expect(across(start)).toBeCloseTo(across(empty), 6);
      expect(later(start, end, mode)).toBe(true);
    });

    it('is printed as without the option: no place, no empty chip', () => {
      const printed = JSON.stringify(buildWith(markdown, config, false).pages);
      expect(printed).not.toContain(PLACE_CHIP_STYLE);
      expect(printed).not.toContain('"sourceOffsets":[]');
    });

    it('is laid out ahead, key after key, as the build lays it out', () => {
      const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
      let text = c.base;
      let shown = buildWith(text, config);
      const at = written(c).at;
      ahead.edit(shown, text, { start: at, end: at, text: '' });
      // The key that writes the part, a letter in it, Backspace, and the
      // keys that take the part out.
      const keys = [
        { start: at, end: at, text: c.text },
        { start: PLACE, end: PLACE, text: 'x' },
        { start: PLACE, end: PLACE + 1, text: '' },
        { start: at, end: at + c.text.length, text: '' },
      ];
      for (const key of keys) {
        const result = ahead.edit(shown, text, key);
        expect(result.refused, JSON.stringify(key)).toBeUndefined();
        text = result.markdown!;
        shown = result.document!;
        const built = buildWith(text, config);
        expect(JSON.stringify(shown.pages), JSON.stringify(key)).toBe(JSON.stringify(built.pages));
        expect(caretRect(shown, key.start + key.text.length), JSON.stringify(key)).toEqual(caretRect(built, key.start + key.text.length));
      }
      expect(text).toBe(c.base);
    });
  });
});

describe('the parts an exercise reads in the editing layout (#1863)', () => {
  it('reads an item with no text among the pairs as an empty pair, on a row after every row', () => {
    const { markdown } = written(CASES.pairInRows!);
    const doc = buildWith(markdown, horizontal);
    const rows = doc.blocks.filter((b) => b.paragraphStyleId?.endsWith('-pairs'));
    // The empty left side: its place (a chip with no box), on a row of
    // its own after every row (#1877), with no blank before the arrow.
    const chip = CHIP_PLACEHOLDER;
    expect(rows.map((b) => b.lines.map((l) => l.text.split('\t')[0])).flat()).toEqual([`1. PDF ${chip}`, `2. EPUB ${chip}`, `3. ${chip}`]);
    expect(doc.blocks.some((b) => b.type === 'listItem')).toBe(false);
    // In print, as ever: the item with no text is left out.
    const print = buildWith(markdown, horizontal, false).blocks.filter((b) => b.paragraphStyleId?.endsWith('-pairs'));
    expect(print.map((b) => b.lines.map((l) => l.text.split('\t')[0])).flat()).toEqual([`1. PDF ${chip}`, `2. EPUB ${chip}`]);
  });

  it('sets an empty word of the bank as an empty chip after the word written before it', () => {
    const chips = (doc: VDTDocument) => doc.blocks.flatMap((b) => b.lines.flatMap((l) => (l.segments ?? []).filter((g) => g.kind === 'chip' && g.chip?.styleId.endsWith('-word')).map((g) => g.chip!.runs.map((r) => r.text).join(''))));
    const shuffled = chips(buildWith(CASES.bank!.base, horizontal));
    const after = (word: string) => [...shuffled.slice(0, shuffled.indexOf(word) + 1), '', ...shuffled.slice(shuffled.indexOf(word) + 1)];
    expect(chips(buildWith(written(CASES.bank!).markdown, horizontal))).toEqual(after('margin'));
    expect(chips(buildWith(written(CASES.bankLast!).markdown, horizontal))).toEqual(after('column'));
    // First written: first in the bank.
    expect(chips(buildWith(CASES.bank!.base.replace('[margin', '[ | margin'), horizontal))).toEqual(['', ...shuffled]);
  });

  it('keeps a paragraph of the statement that holds nothing as a line of the statement', () => {
    const { markdown } = written(CASES.statement!);
    const doc = buildWith(markdown, horizontal);
    const empty = doc.blocks.find((b) => b.sourceStart === placeOf(CASES.statement!) && b.sourceEnd === b.sourceStart)!;
    expect(empty.lines.map((l) => l.text)).toEqual(['']);
    const statement = doc.blocks.find((b) => b.lines.some((l) => l.text.includes('Which of these?')))!;
    expect(empty.paragraphStyleId).toBe(statement.paragraphStyleId);
  });
});
