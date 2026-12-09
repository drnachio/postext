// #1877: in the editing layout, what a person types while making a new pair
// of a matching list has a row of its own, and a forced break in a pair has
// its line. The right column is shuffled, so the right side of the pair
// before an item can stand on any row: an item with no arrow yet (empty, or
// text only: Enter after a pair, Enter in a pair) is no pair of the
// shuffle. It is set on a row of its own after every row, its words its
// left side, and the column keeps its order while it is written. A forced
// break in the right side of a pair set in a row of text (the letters look)
// opens its line in the right column. Print is as before.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import { caretRect } from '../../geometry/index.js';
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
  // The pairs drawn with dots to join, or in two columns of text
  // (`match.look: 'letters'`).
  exerciseStyles: [{ id: 'drawn', name: 'Drawn', match: { look: 'dots' } }, { id: 'rows', name: 'Rows', match: { look: 'letters' } }],
} as PostextConfig;
const vertical: PostextConfig = { ...horizontal, layout: { writingMode: 'vertical-rl', layoutType: 'single' } };
const MODES = { horizontal, vertical } as const;
type Mode = keyof typeof MODES;

const PAIRS = ['- PDF/X -> The printer', '- EPUB -> An e-reader', '- SCORM -> A learning platform'];
/** The guide's matching exercise, shuffled; `rows`: in rows of text. */
const exercise = (rows: boolean, pairs: string[] = PAIRS): string =>
  `:::exercise{level=2 style=${rows ? 'rows' : 'drawn'}}\nMatch each output with what it is for. Each one has a single match.\n\n${pairs.join('\n')}\n:::\n`;

const buildWith = (markdown: string, config: PostextConfig, editing = true): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

type Caret = { pageIndex: number; from: { x: number; y: number } };
/** Across the lines (down a horizontal page, leftward on a vertical one)
 *  and along them. */
const across = (c: Caret, mode: Mode): number => (mode === 'horizontal' ? c.from.y : -c.from.x);
const along = (c: Caret, mode: Mode): number => (mode === 'horizontal' ? c.from.x : c.from.y);
/** Whether `c` stands on a later line than `b`. */
const below = (b: Caret, c: Caret, mode: Mode): boolean => c.pageIndex > b.pageIndex || (c.pageIndex === b.pageIndex && across(c, mode) - across(b, mode) > 0.5);

/** The offsets of the start and end of every side of every pair of
 *  `markdown` that has an arrow, but the item at `skip`. */
function sideOffsets(markdown: string, skip = -1): number[] {
  const out: number[] = [];
  let at = 0;
  for (const line of markdown.split('\n')) {
    const arrow = line.indexOf(' -> ');
    if (line.startsWith('- ') && arrow > 0 && at !== skip) out.push(at + 2, at + arrow, at + arrow + 4, at + line.length);
    at += line.length + 1;
  }
  return out;
}

/** A key typed in the guide's exercise: `text` at the end of `after`.
 *  `caret`: where the caret stands after it, counted from the key. */
interface Key {
  after: string;
  text: string;
  caret: number;
}
const KEYS: Record<string, Key> = {
  // Enter at the end of a pair: an empty item.
  enterAfter: { after: 'The printer', text: '\n- ', caret: 3 },
  // Enter in a pair's right side: its second half, with no arrow yet.
  enterIn: { after: 'An', text: '\n- ', caret: 3 },
  // A new item's first words, no arrow yet.
  words: { after: 'The printer', text: '\n- TXT', caret: 6 },
};
const typed = (base: string, k: Key): { markdown: string; at: number; caret: number } => {
  const at = base.indexOf(k.after) + k.after.length;
  return { markdown: base.slice(0, at) + k.text + base.slice(at), at, caret: at + k.caret };
};

describe.each(Object.keys(MODES) as Mode[])('a new item of a matching list in a %s book (#1877)', (mode) => {
  const config = MODES[mode];

  describe.each([['drawn', false], ['in rows', true]] as const)('%s', (_look, rows) => {
    const base = exercise(rows);

    describe.each(Object.entries(KEYS))('%s', (_name, key) => {
      const { markdown, at, caret } = typed(base, key);
      const doc = buildWith(markdown, config);

      it('has its caret on a row of its own, after every side of the pairs', () => {
        const c = caretRect(doc, caret);
        expect(c).not.toBeNull();
        // The item's own line start: the line the key opened.
        const line = markdown.lastIndexOf('\n', caret - 1) + 1;
        for (const o of sideOffsets(markdown, line)) {
          const side = caretRect(doc, o);
          expect(side, `offset ${o}`).not.toBeNull();
          expect(below(side!, c!, mode), `${o} ${JSON.stringify(markdown.slice(o - 4, o + 4))}: ${JSON.stringify(side)} → ${JSON.stringify(c)}`).toBe(true);
        }
        // And after the caret where the key was typed.
        expect(below(caretRect(doc, at)!, c!, mode)).toBe(true);
      });

      it('leaves the right column in the order it had', () => {
        // The rank of each right side's row, down the column.
        const ranks = (d: VDTDocument, md: string): number[] => {
          const rowsAt = ['-> The printer', '-> An', '-> A learning platform'].map((r) => across(caretRect(d, md.indexOf(r) + 3)!, mode));
          return rowsAt.map((x) => rowsAt.filter((y) => y < x - 0.5).length);
        };
        expect(ranks(doc, markdown)).toEqual(ranks(buildWith(base, config), base));
      });

      it('is laid out ahead as the build lays it out', () => {
        const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
        let text = base;
        let shown = buildWith(text, config);
        ahead.edit(shown, text, { start: at, end: at, text: '' });
        for (const k of [{ start: at, end: at, text: key.text }, { start: caret, end: caret, text: 'x' }, { start: caret, end: caret + 1, text: '' }, { start: at, end: at + key.text.length, text: '' }]) {
          const result = ahead.edit(shown, text, k);
          expect(result.refused, JSON.stringify(k)).toBeUndefined();
          text = result.markdown!;
          shown = result.document!;
          const built = buildWith(text, config);
          expect(JSON.stringify(shown.pages), JSON.stringify(k)).toBe(JSON.stringify(built.pages));
          expect(caretRect(shown, k.start + k.text.length), JSON.stringify(k)).toEqual(caretRect(built, k.start + k.text.length));
        }
        expect(text).toBe(base);
      });
    });

    it('is printed as before: an empty item has no place and no row', () => {
      const empty = buildWith(typed(base, KEYS.enterAfter!).markdown, config, false);
      const printed = JSON.stringify(empty.pages);
      expect(printed).not.toContain(PLACE_CHIP_STYLE);
      expect(printed).not.toContain('"sourceOffsets":[]');
      const plain = (d: VDTDocument) => d.blocks.flatMap((b) => b.lines.map((l) => l.text));
      expect(plain(empty)).toEqual(plain(buildWith(base, config, false)));
    });
  });

  describe.each([['drawn', false], ['in rows', true]] as const)('a forced break in a pair %s', (_look, rows) => {
    const base = exercise(rows);
    const cases = {
      // In the right side, and in the left side.
      right: { after: 'An', text: '\\\\ ' },
      left: { after: 'EP', text: '\\\\ ' },
    };

    describe.each(Object.entries(cases))('in its %s side', (side, k) => {
      const at = base.indexOf(k.after) + k.after.length;
      const markdown = base.slice(0, at) + k.text + base.slice(at);
      const doc = buildWith(markdown, config);
      const after = at + k.text.length;

      it('opens a line: the caret after it stands on a later line, the next letter further along', () => {
        const before = caretRect(doc, at)!;
        const opened = caretRect(doc, after)!;
        const next = caretRect(doc, after + 1)!;
        expect(below(before, opened, mode), `${JSON.stringify(before)} → ${JSON.stringify(opened)}`).toBe(true);
        expect(across(next, mode)).toBeCloseTo(across(opened, mode), 6);
        expect(along(next, mode)).toBeGreaterThan(along(opened, mode));
      });

      // A vertical row of text sets its tab as a space: no column.
      if (side === 'right' && (mode === 'horizontal' || !rows)) {
        it('opens it in the right column, past the end of the left side', () => {
          const leftEnd = caretRect(doc, markdown.indexOf('EPUB') + 4)!;
          expect(along(caretRect(doc, after)!, mode)).toBeGreaterThan(along(leftEnd, mode));
        });
      }

      it('is laid out ahead as the build lays it out', () => {
        const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
        let text = base;
        let shown = buildWith(text, config);
        ahead.edit(shown, text, { start: at, end: at, text: '' });
        for (const key of [{ start: at, end: at, text: k.text }, { start: at, end: at + k.text.length, text: '' }]) {
          const result = ahead.edit(shown, text, key);
          expect(result.refused, JSON.stringify(key)).toBeUndefined();
          text = result.markdown!;
          shown = result.document!;
          const built = buildWith(text, config);
          expect(JSON.stringify(shown.pages), JSON.stringify(key)).toBe(JSON.stringify(built.pages));
          expect(caretRect(shown, key.start + key.text.length), JSON.stringify(key)).toEqual(caretRect(built, key.start + key.text.length));
        }
      });
    });
  });
});

// A forced break at a side's edge, next to the arrow or at the item's
// start, opens its line too: before a side's words (an empty line, then
// the words), or after them (the words, then an empty line), each with its
// caret, as in a paragraph. The separator and the trimming of a side leave
// the break with its side.
describe.each(Object.keys(MODES) as Mode[])('a forced break at the edge of a pair\'s side in a %s book (#1877)', (mode) => {
  const config = MODES[mode];
  /** The item as written, with `\\ ` at the edge. */
  const EDGES: Record<string, string> = {
    rightStart: '- EPUB -> \\\\ An e-reader',
    leftEnd: '- EPUB\\\\  -> An e-reader',
    leftEndSpaced: '- EPUB \\\\ -> An e-reader',
    leftStart: '- \\\\ EPUB -> An e-reader',
  };

  describe.each([['drawn', false], ['in rows', true]] as const)('%s', (_look, rows) => {
    const base = exercise(rows);

    describe.each(Object.entries(EDGES))('%s', (_name, item) => {
      const markdown = base.replace('- EPUB -> An e-reader', item);
      const at = markdown.indexOf('\\\\');
      const after = at + 3;
      const doc = buildWith(markdown, config);
      const opts = { affinity: 'downstream' as const };

      it('opens a line: the caret after the break stands on a later line than the caret before it', () => {
        const before = caretRect(doc, at, opts);
        const opened = caretRect(doc, after, opts);
        expect(before).not.toBeNull();
        expect(opened).not.toBeNull();
        expect(below(before!, opened!, mode), `${JSON.stringify(before)} → ${JSON.stringify(opened)}`).toBe(true);
      });

      if (_name === 'rightStart' || _name === 'leftStart') {
        it('sets the side\'s words on the line it opens, the caret before the break on the line before', () => {
          // The first letter after the break, and the one after it.
          const word = markdown.slice(after).search(/\S/) + after;
          const first = caretRect(doc, word, opts)!;
          const next = caretRect(doc, word + 1, opts)!;
          expect(across(first, mode)).toBeCloseTo(across(next, mode), 6);
          expect(below(caretRect(doc, at, opts)!, first, mode)).toBe(true);
        });
      } else {
        it('keeps the side\'s last letter on the line the break ends', () => {
          const last = caretRect(doc, markdown.indexOf('EPUB') + 3, opts)!;
          expect(across(caretRect(doc, at, opts)!, mode)).toBeCloseTo(across(last, mode), 6);
        });
      }

      it('is laid out ahead as the build lays it out', () => {
        const plain = base;
        const start = plain.indexOf('- EPUB -> An e-reader');
        const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
        let text = plain;
        let shown = buildWith(text, config);
        ahead.edit(shown, text, { start, end: start, text: '' });
        // The keys that write the item as it is here, and back.
        const key = { start, end: start + '- EPUB -> An e-reader'.length, text: item };
        for (const k of [key, { start, end: start + item.length, text: '- EPUB -> An e-reader' }]) {
          const result = ahead.edit(shown, text, k);
          expect(result.refused, JSON.stringify(k)).toBeUndefined();
          text = result.markdown!;
          shown = result.document!;
          const built = buildWith(text, config);
          expect(JSON.stringify(shown.pages), JSON.stringify(k)).toBe(JSON.stringify(built.pages));
        }
        expect(text).toBe(plain);
      });

      it('is printed as before: the break opens no line', () => {
        const lines = (d: VDTDocument) => d.blocks.flatMap((b) => b.lines).length;
        expect(lines(buildWith(markdown, config, false))).toBe(lines(buildWith(base, config, false)));
      });
    });
  });
});

describe('the rows of a matching list in the editing layout (#1877)', () => {
  const rowsOf = (doc: VDTDocument): string[] => doc.blocks.filter((b) => b.paragraphStyleId?.endsWith('-pairs')).flatMap((b) => b.lines.map((l) => l.text));

  it('sets an item with no arrow on a row of its own after every row, numbered after the pairs', () => {
    const base = exercise(true);
    const before = rowsOf(buildWith(base, horizontal));
    const after = rowsOf(buildWith(typed(base, KEYS.words!).markdown, horizontal));
    expect(after.slice(0, before.length)).toEqual(before);
    expect(after.slice(before.length)).toEqual(['4. TXT']);
  });

  it('sets the line a break in a right side opens at the right column tab', () => {
    const base = exercise(true);
    const at = base.indexOf('An') + 2;
    const rows = rowsOf(buildWith(base.slice(0, at) + '\\\\ ' + base.slice(at), horizontal));
    // The pair's row, then the line its break opens, at the tab.
    const k = rows.findIndex((r) => r.startsWith('1. PDF/X'));
    expect(rows.slice(k, k + 2).map((r) => r.replace('\u2028', ''))).toEqual([`1. PDF/X ${CHIP_PLACEHOLDER}\ta) An`, '\t e-reader']);
  });

  it('prints a break in a pair as before, with no tab after it', () => {
    const base = exercise(true);
    const at = base.indexOf('An') + 2;
    const rows = rowsOf(buildWith(base.slice(0, at) + '\\\\ ' + base.slice(at), horizontal, false));
    expect(rows.every((r) => r.split('\t').length <= 2)).toBe(true);
  });
});
