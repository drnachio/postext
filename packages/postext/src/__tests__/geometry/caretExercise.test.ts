// #1812: an exercise sets its statement, its options, its pairs and its
// bank in paragraphs of its own making. Every character of them a person
// wrote has a caret place of its own, at that character.
// #1811: so has every letter of a chip.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { bandTitleBlocks, caretAt, caretRect, moveCaret, rangeRects } from '../../geometry/index.js';
import { lineSource } from '../../paint/displayList/source.js';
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

const build = (markdown: string, editing: boolean, extra: Partial<PostextConfig> = {}): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, { ...config, ...extra }, createMeasurementCache());

/** The offsets of the Markdown whose character a line of the page prints,
 *  read from the lines themselves (the blocks' maps and the chips'). */
function printed(doc: VDTDocument, markdown: string): number[] {
  const seen = new Set<number>();
  for (const block of doc.blocks) {
    if (block.hidden || !block.sourceMap) continue;
    for (const line of block.lines) {
      const { text, map } = lineSource(block, line);
      for (let k = 0; k < text.length; k++) {
        const at = map[k]!;
        if (at >= 0 && /[\p{L}\p{N}]/u.test(text[k]!) && markdown[at] === text[k] && map[k - 1] !== at && map[k + 1] !== at) seen.add(at);
      }
    }
  }
  // What a design draws of the document: the two columns of pairs to join.
  for (let pageIndex = 0; pageIndex < doc.pages.length; pageIndex++) {
    for (const drawn of bandTitleBlocks(doc, pageIndex)) {
      const text = drawn.sourceText ?? '';
      const map = drawn.sourceMap ?? [];
      for (let k = drawn.sourcePrefixLen ?? 0; k < text.length; k++) if (/[\p{L}\p{N}]/u.test(text[k]!) && markdown[map[k]!] === text[k]) seen.add(map[k]!);
    }
  }
  return [...seen].sort((a, b) => a - b);
}

const key = (c: ReturnType<typeof caretRect>): string => (c ? `${c.pageIndex}:${c.from.x.toFixed(2)},${c.from.y.toFixed(2)},${c.to.y.toFixed(2)}` : 'none');

const KINDS: Record<string, string> = {
  choice: ':::exercise\nWhich city is the capital?\n\n- [ ] Madrid of Spain\n- [x] Lisbon of Portugal\n- [ ] Rome of Italy\n:::\n',
  truefalse: ':::exercise{type=truefalse}\nTrue or false?\n\n- [x] The Sun is a star.\n- [ ] The Moon is a planet.\n:::\n',
  gaps: ':::exercise{bank}\nComplete the sentences.\n\n1. The roots take in [[water]].\n2. The leaves make [[food]].\n\n::bank[stone | wind]\n:::\n',
  match: ':::exercise\nJoin each animal with its home.\n\n- Bee -> Hive\n- Bird -> Nest\n- Spider -> Web\n:::\n',
  order: ':::exercise{type=order}\nPut the steps in order.\n\n1. Plant the seed\n2. Water the soil\n3. Watch it grow\n:::\n',
  scramble: ':::exercise{type=scramble}\nOrder the words.\n\n- She / goes / home\n- They / read / books\n:::\n',
  sort: ':::exercise{type=sort}\nSort the animals.\n\n- Mammals: dog, whale\n- Birds: eagle, penguin\n:::\n',
  mark: ':::exercise{type=mark}\nCircle the verbs.\n\nThe girl [[waters]] the plants.\n:::\n',
  open: ':::exercise{type=open lines=2}\nWhy do plants need light?\n:::\n',
  wordsearch: ':::exercise{type=wordsearch}\nFind the words.\n\n- SUN\n- MOON\n- STAR\n:::\n',
  crossword: ':::exercise{type=crossword}\nSolve the crossword.\n\n- SUN: Our star\n- MOON: It orbits the Earth\n- NEST: A home for birds\n:::\n',
  arithmetic: ':::exercise{type=arithmetic}\nWork these out.\n\n- 345 + 278\n- 864 ÷ 4\n:::\n',
};

describe('the caret in the text of an exercise (#1812)', () => {
  for (const [kind, body] of Object.entries(KINDS)) {
    for (const editing of [false, true]) {
      const markdown = `Before the exercise.\n\n${body}\nAfter the exercise.\n`;
      const name = `${kind}${editing ? ', editing' : ''}`;
      it(`${name}: every letter the page prints has the caret before it and after it at two places`, () => {
        const doc = build(markdown, editing);
        const offsets = printed(doc, markdown);
        expect(offsets.length).toBeGreaterThan(20);
        const shared = offsets.filter((o) => key(caretRect(doc, o)) === key(caretRect(doc, o + 1)));
        expect(shared.map((o) => `${o} ${JSON.stringify(markdown.slice(o - 8, o))}|${JSON.stringify(markdown.slice(o, o + 8))}`)).toEqual([]);
      });
      it(`${name}: a click on the caret of a letter answers that letter`, () => {
        const doc = build(markdown, editing);
        const astray: string[] = [];
        for (const o of printed(doc, markdown)) {
          const c = caretRect(doc, o, { affinity: 'downstream' })!;
          const hit = caretAt(doc, c.pageIndex, c.from.x + 0.25, (c.from.y + c.to.y) / 2);
          const back = hit ? caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined) : null;
          if (key(back) !== key(c)) astray.push(`${o}→${hit?.offset} ${JSON.stringify(markdown.slice(o - 6, o))}|${JSON.stringify(markdown.slice(o, o + 6))}`);
        }
        expect(astray).toEqual([]);
      });
    }
  }
});

const wrap = (body: string): string => `Before the exercise.\n\n${body}\nAfter the exercise.\n`;
const sided = (doc: VDTDocument, at: { offset: number; affinity?: 'upstream' | 'downstream' }) => caretRect(doc, at.offset, { affinity: at.affinity ?? 'downstream' })!;

describe('moving through the text of an exercise (#1812)', () => {
  for (const editing of [false, true]) {
    const mode = editing ? ', editing' : '';
    it(`Right walks a statement and an option letter by letter${mode}`, () => {
      const markdown = wrap(KINDS.choice!);
      const doc = build(markdown, editing);
      for (const words of ['Which city is the capital?', 'Lisbon of Portugal']) {
        const start = markdown.indexOf(words);
        let at = moveCaret(doc, markdown, { offset: start, affinity: 'downstream' }, 'right');
        const seen = [at.offset];
        for (let i = 2; i <= words.length; i++) seen.push((at = moveCaret(doc, markdown, at, 'right')).offset);
        expect(seen).toEqual(Array.from({ length: words.length }, (_, i) => start + i + 1));
      }
    });

    it(`Home and End keep to the words of an option, past what the layout writes before them${mode}`, () => {
      const markdown = wrap(KINDS.choice!);
      const doc = build(markdown, editing);
      const start = markdown.indexOf('Lisbon of Portugal');
      const inside = { offset: start + 9 };
      expect(moveCaret(doc, markdown, inside, 'lineStart').offset).toBe(start);
      expect(moveCaret(doc, markdown, inside, 'lineEnd').offset).toBe(start + 'Lisbon of Portugal'.length);
    });

    for (const kind of Object.keys(KINDS)) {
      it(`${kind}: Down goes down the page a line at a time, and Up comes back${mode}`, () => {
        const markdown = wrap(KINDS[kind]!);
        const doc = build(markdown, editing);
        const last = markdown.indexOf('After the exercise.');
        // The categories to sort into are columns, read one after another:
        // the head of the second stands beside the head of the first.
        const step = kind === 'sort' ? -1 : 1;
        let at: ReturnType<typeof moveCaret> = { offset: 4, affinity: 'downstream' };
        const down: number[] = [sided(doc, at).from.y];
        for (let i = 0; i < 60 && at.offset < last; i++) {
          at = moveCaret(doc, markdown, at, 'down', at.goal !== undefined ? { goal: at.goal } : undefined);
          down.push(sided(doc, at).from.y);
        }
        expect(at.offset).toBeGreaterThanOrEqual(last);
        expect(down.length).toBeGreaterThanOrEqual(3);
        for (let i = 1; i < down.length; i++) expect(down[i], `${kind} down ${JSON.stringify(down)}`).toBeGreaterThan(down[i - 1]! + step);
        const up: number[] = [down[down.length - 1]!];
        for (let i = 0; i < 60 && at.offset > 19; i++) {
          at = moveCaret(doc, markdown, at, 'up', at.goal !== undefined ? { goal: at.goal } : undefined);
          up.push(sided(doc, at).from.y);
        }
        expect(at.offset).toBeLessThanOrEqual(19);
        for (let i = 1; i < up.length; i++) expect(up[i], `${kind} up ${JSON.stringify(up)}`).toBeLessThan(up[i - 1]! - step);
      });
    }

    it(`a click after the last word of a statement or an option answers the offset past it${mode}`, () => {
      const markdown = wrap(KINDS.choice!);
      const doc = build(markdown, editing);
      for (const words of ['Which city is the capital?', 'Madrid of Spain', 'Rome of Italy']) {
        const end = markdown.indexOf(words) + words.length;
        const c = sided(doc, { offset: end, affinity: 'upstream' });
        for (const dx of [0, 0.25, 30]) expect(caretAt(doc, c.pageIndex, c.from.x + dx, (c.from.y + c.to.y) / 2)?.offset, `${words} +${dx}`).toBe(end);
      }
    });

        it(`a selection of an option's words is painted on the option${mode}`, () => {
      const markdown = wrap(KINDS.choice!);
      const doc = build(markdown, editing);
      const start = markdown.indexOf('Lisbon');
      const end = start + 'Lisbon of'.length;
      const rects = rangeRects(doc, { start, end });
      expect(rects.length).toBe(1);
      const xs = rects[0]!.quad.map((q) => q.x);
      const a = sided(doc, { offset: start });
      const b = sided(doc, { offset: end, affinity: 'upstream' });
      expect(Math.min(...xs)).toBeCloseTo(a.from.x, 1);
      expect(Math.max(...xs)).toBeCloseTo(b.from.x, 1);
      expect(b.from.x - a.from.x).toBeGreaterThan(40);
    });

    it(`the two sides of a pair to join take the caret where the box draws them${mode}`, () => {
      const markdown = wrap(KINDS.match!);
      const doc = build(markdown, editing);
      const bee = sided(doc, { offset: markdown.indexOf('Bee') });
      const hive = sided(doc, { offset: markdown.indexOf('Hive') });
      const bird = sided(doc, { offset: markdown.indexOf('Bird') });
      // The left side in the left column, a pair under the one before.
      expect(hive.from.x).toBeGreaterThan(bee.from.x + 40);
      expect(bird.from.y).toBeGreaterThan(bee.from.y + 5);
      // A click on a letter of a side answers that letter.
      const at = markdown.indexOf('Spider') + 3;
      const c = sided(doc, { offset: at });
      expect(caretAt(doc, c.pageIndex, c.from.x + 0.25, (c.from.y + c.to.y) / 2)?.offset).toBe(at);
    });

    it(`the answer key repeats the options without taking their caret${mode}`, () => {
      const markdown = wrap(KINDS.choice!);
      const plain = build(markdown, editing);
      const keyed = build(markdown, editing, { exercises: { solutions: { placement: 'after' } } } as Partial<PostextConfig>);
      expect(keyed.blocks.length).toBeGreaterThan(plain.blocks.length);
      for (const words of ['Which city', 'Madrid', 'Lisbon', 'Rome']) {
        for (let k = 0; k <= words.length; k++) {
          const o = markdown.indexOf(words) + k;
          expect(key(caretRect(keyed, o, { affinity: 'downstream' })), `${words} ${k}`).toBe(key(caretRect(plain, o, { affinity: 'downstream' })));
        }
      }
    });

    it(`a word bank's copy of an answer leaves the caret of the blank in its sentence${mode}`, () => {
      const markdown = wrap(KINDS.gaps!);
      const doc = build(markdown, editing);
      const blank = sided(doc, { offset: markdown.indexOf('[[food]]') });
      const before = sided(doc, { offset: markdown.indexOf('make') });
      expect(blank.from.y).toBeCloseTo(before.from.y, 1);
      // The words of the bank a person wrote are walked letter by letter.
      const stone = markdown.indexOf('stone');
      const xs = Array.from({ length: 6 }, (_, k) => sided(doc, { offset: stone + k }).from.x);
      for (let k = 1; k < xs.length; k++) expect(xs[k]).toBeGreaterThan(xs[k - 1]!);
    });
  }
});

