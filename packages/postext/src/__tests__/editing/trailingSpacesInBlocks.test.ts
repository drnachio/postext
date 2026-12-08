// #1860: in the editing layout a space typed at the end of a footnote, a
// line of verse, an exercise's statement or option, a pair to match or a
// word bank has its place, as at the end of a paragraph (#1788): each
// letter keeps its caret, and the caret after each space stands one space
// further on. The verse and the bank kept no such space; the notes and the
// exercises kept it and laid it out without one.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { parseMarkdown } from '../../parse/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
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
const config: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};

const buildWith = (markdown: string, editing = true, cfg: PostextConfig = config): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, cfg, createMeasurementCache());

/** A block of each kind, written with `spaces` typed after `word`, its
 *  last word. `atEnd`: the spaces hang where the block's line ends, not
 *  after the word (a bank, whose words are set in an order of their own). */
interface Kind {
  written: (spaces: number) => string;
  word: string;
  atEnd?: true;
  config?: PostextConfig;
}
const s = (n: number) => ' '.repeat(n);
const KINDS: Record<string, Kind> = {
  footnote: { written: (n) => `Text[^a] here.\n\n[^a]: A short note${s(n)}\n\nAfter.\n`, word: 'note' },
  verse: { written: (n) => `:::verse\nOne line of it${s(n)}\nAnd two\n:::\n`, word: 'of it' },
  statement: { written: (n) => `:::exercise\nWhich one is it?${s(n)}\n\n- [ ] Madrid\n- [x] Lisbon\n:::\n`, word: 'it?' },
  option: { written: (n) => `:::exercise\nWhich one is it?\n\n- [ ] Madrid of Spain${s(n)}\n- [x] Lisbon\n:::\n`, word: 'of Spain' },
  truefalse: { written: (n) => `:::exercise{type=truefalse}\nTrue or false?\n\n- [x] The Sun is a star.${s(n)}\n- [ ] The Moon is a planet.\n:::\n`, word: 'a star.' },
  order: { written: (n) => `:::exercise{type=order}\nPut them in order.\n\n1. Plant the seed${s(n)}\n2. Water the soil\n:::\n`, word: 'the seed' },
  pair: { written: (n) => `:::exercise\nJoin each with its home.\n\n- Bee -> Hive of wax${s(n)}\n- Bird -> Nest\n:::\n`, word: 'of wax' },
  // The pairs in two columns of text, not drawn (`match.look: 'letters'`).
  pairInRows: {
    written: (n) => `:::exercise{style=rows}\nJoin each with its home.\n\n- Bee -> Hive of wax${s(n)}\n- Bird -> Nest\n:::\n`, word: 'of wax',
    config: { ...config, exerciseStyles: [{ id: 'rows', name: 'Rows', match: { look: 'letters' } }] } as PostextConfig,
  },
  bank: { written: (n) => `:::exercise{bank}\nComplete it.\n\n1. The roots take in [[water]].\n\n::bank[stone | wind${s(n)}]\n:::\n`, word: 'wind', atEnd: true },
};

/** Where `word` ends in `kind.written(spaces)`: the offset the spaces are
 *  typed at. */
const endOf = (kind: Kind, spaces = 0): number => {
  const text = kind.written(spaces);
  return text.indexOf(kind.word) + kind.word.length;
};

describe.each(Object.entries(KINDS))('a space typed at the end of a %s (#1860)', (_name, kind) => {
  const END = endOf(kind);
  const cfg = kind.config ?? config;
  const build = (markdown: string, editing = true): VDTDocument => buildWith(markdown, editing, cfg);
  const plain = build(kind.written(0));
  const from = END - kind.word.length;

  it.each([1, 2])('keeps each letter\'s caret, and a caret a space on after each of %i spaces', (spaces) => {
    const doc = build(kind.written(spaces));
    for (let offset = from; offset <= END; offset++) expect(caretRect(doc, offset), `offset ${offset}`).toEqual(caretRect(plain, offset));
    const end = caretRect(doc, END)!;
    let before = end;
    for (let k = 1; k <= spaces; k++) {
      const caret = caretRect(doc, END + k)!;
      expect(caret.blockId, `space ${k}`).toBe(end.blockId);
      expect(caret.pageIndex, `space ${k}`).toBe(end.pageIndex);
      expect(caret.from.y, `space ${k}`).toBeCloseTo(end.from.y, 6);
      if (k > 1 || !kind.atEnd) expect(caret.from.x - before.from.x, `space ${k}`).toBeCloseTo(7, 6);
      else expect(caret.from.x, `space ${k}`).toBeGreaterThan(before.from.x);
      // A click there comes back to it.
      expect(caretAt(doc, caret.pageIndex, caret.from.x, (caret.from.y + caret.to.y) / 2)?.offset, `space ${k}`).toBe(END + k);
      before = caret;
    }
  });

  it('lays the page out as without the spaces', () => {
    // A statement's spaces stand before the tab to its marks, in its line.
    const lines = (doc: VDTDocument) => doc.blocks.map((b) => b.lines.map((l) => [l.text.replace(/ +\t/g, '\t'), l.bbox]));
    expect(lines(build(kind.written(2)))).toEqual(lines(plain));
  });

  it('sets the pairs in rows of text where the style asks it', () => {
    if (kind !== KINDS.pairInRows) return;
    expect(plain.blocks.some((b) => b.lines.some((l) => l.text.includes('Hive of wax')))).toBe(true);
  });

  it('is printed as without the option', () => {
    const lines = (doc: VDTDocument) => doc.blocks.map((b) => [b.lines.map((l) => [l.text, l.bbox]), b.designOverlay?.blocks.map((d) => d.kind === 'text' ? d.lines : d.kind)]);
    expect(lines(build(kind.written(2), false))).toEqual(lines(build(kind.written(0), false)));
  });

  it('is laid out ahead, key after key, as the build lays it out', () => {
    let markdown = kind.written(0);
    let doc = plain;
    const ahead = createLayoutAhead({ content: { editing: true }, config: cfg, budget: 1e6 });
    ahead.edit(doc, markdown, { start: END, end: END, text: '' });
    let at = END;
    for (const key of [' ', ' ', 'x']) {
      const result = ahead.edit(doc, markdown, { start: at, end: at, text: key });
      expect(result.refused, `key ${JSON.stringify(key)}`).toBeUndefined();
      markdown = result.markdown!;
      doc = result.document!;
      at++;
      const built = build(markdown);
      expect(JSON.stringify(doc.pages), `key ${JSON.stringify(key)}`).toBe(JSON.stringify(built.pages));
      expect(caretRect(doc, at), `key ${JSON.stringify(key)}`).toEqual(caretRect(built, at));
      if (key === ' ') expect(caretRect(doc, at), `key ${JSON.stringify(key)}`).not.toEqual(caretRect(doc, at - 1));
    }
  });
});

describe('the text the parser reads (#1860)', () => {
  const blocks = (markdown: string, editing = true) => parseMarkdown(markdown, editing ? { editing: true } : {});

  it('keeps a verse line\'s spaces, which are no forced break and no markup', () => {
    for (const end of [' ', '  ', '   ']) {
      const [stanza] = blocks(`:::verse\nOne line${end}\nTwo\n:::\n`);
      expect(stanza!.text).toBe(`One line${end}\nTwo`);
      expect(stanza!.verse?.stanza?.lines).toHaveLength(2);
      expect(stanza!.sourceMap.slice(8, 8 + end.length)).toEqual(Array.from({ length: end.length }, (_, k) => 17 + k));
      expect(stanza!.editing).toBe(true);
    }
    // Without the option, or without a space, as ever.
    expect(blocks(':::verse\nOne line  \nTwo\n:::\n', false)[0]!.text).toBe('One line\nTwo');
    expect(blocks(':::verse\nOne line\nTwo\n:::\n')[0]!.editing).toBeUndefined();
  });

  it('keeps the spaces typed after a bank\'s last word', () => {
    const bank = blocks(':::exercise{bank}\nC.\n\n::bank[margin | column ]\n:::\n').find((b) => b.directiveName === 'bank')!;
    expect(bank.text).toBe('margin | column ');
    expect(bank.editing).toBe(true);
    expect(blocks(':::exercise{bank}\nC.\n\n::bank[margin | column ]\n:::\n', false).find((b) => b.directiveName === 'bank')!.text).toBe('margin | column');
  });
});

describe('a word bank\'s last word (#1860)', () => {
  it('keeps its own extent: its chip holds the word alone', () => {
    const chips = (doc: VDTDocument) => doc.blocks.flatMap((b) => b.lines.flatMap((l) => (l.segments ?? []).filter((g) => g.kind === 'chip').map((g) => g.width)));
    expect(chips(buildWith(KINDS.bank!.written(2)))).toEqual(chips(buildWith(KINDS.bank!.written(0))));
  });
});

describe('a space typed at the end of a note set vertically (#1860)', () => {
  const vertical: PostextConfig = { ...config, layout: { writingMode: 'vertical-rl', layoutType: 'single' } };
  const written = (n: number) => `本文の行です[^a]。\n\n[^a]: 注の文です${s(n)}\n`;
  const END = written(0).indexOf('です\n') + 2;

  it('moves the caret down the note\'s column', () => {
    const doc = buildWith(written(2), true, vertical);
    const end = caretRect(doc, END)!;
    expect(end.blockId).toBe('fn-a');
    expect(caretRect(doc, END)).toEqual(caretRect(buildWith(written(0), true, vertical), END));
    let before = end;
    for (const k of [1, 2]) {
      const caret = caretRect(doc, END + k)!;
      expect(caret.blockId).toBe('fn-a');
      expect(caret.from.x).toBeCloseTo(end.from.x, 6);
      expect(caret.from.y).toBeGreaterThan(before.from.y);
      before = caret;
    }
  });
});
