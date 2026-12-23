// #1837: a soft hyphen or a zero-width space an author writes inside a
// word is a character of the source its line does not print. The two
// walkers that give a painted character its place in the source (the
// display list's `lineSource`, the source map's `glyphAt` behind
// `sourceAt`) count it as the caret geometry does: every character
// painted after it maps to its own source character, not to the one
// before.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { pageDisplayList } from '../../paint/displayList/index.js';
import { rangeRects } from '../../geometry/index.js';
import { sourceAt } from '../../composed/sourceMap.js';
import { flowToPage } from '../../vdt.js';
import type { DisplayItem, DisplayLine, PostextConfig, VDTDocument, VDTLine } from '../../index.js';

const SHY = '\u00ad';
const ZWSP = '\u200b';
/** Every character 7 px wide; the two no line prints have no width. */
const advance = (text: string): number => [...text].reduce((w, c) => w + (c === SHY || c === ZWSP ? 0 : 7), 0);
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: advance(s) }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (measure: number): PostextConfig => ({
  headings: { balancing: { enabled: false } },
  page: { width: pt(measure + 40), height: mm(210), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) }, dpi: 72 },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false }, textAlign: 'left', firstLineIndent: pt(0) },
});

/** The word of every case: `mo`, the character no line prints, `lwim`. */
const LETTERS = 'molwim';
const CUT = 2;
const CASES: Record<string, { markdown: (unprinted: string) => string; measure: number; divided?: true }> = {
  'a word set whole on its line': { markdown: (c) => `Set mo${c}lwim. here\n`, measure: 300 },
  'a word divided there': { markdown: (c) => `Set xx mo${c}lwim. here\n`, measure: 75, divided: true },
};

/** The lines of text the display list of page 1 paints. */
function displayLines(doc: VDTDocument): DisplayLine[] {
  const out: DisplayLine[] = [];
  const walk = (items: readonly DisplayItem[]): void => {
    for (const item of items) if (item.kind === 'text') out.push(...item.lines);
  };
  walk(pageDisplayList(doc, 0).items);
  return out;
}

/** The line of `doc` that paints `text`, and where the text starts on it. */
function painted(doc: VDTDocument, text: string): { line: VDTLine; x: number } {
  for (const block of doc.blocks) {
    for (const line of block.lines) {
      let x = line.bbox.x;
      for (const seg of line.segments ?? []) {
        if (seg.kind === 'text' && seg.text.startsWith(text)) return { line, x };
        x += seg.width;
      }
    }
  }
  throw new Error(`no line paints ${text}`);
}

// Several on a line: two in a word, one in a run of bold, one after a
// space, one after a note's call, one between two calls (no segment's).
// Every letter is written once, so a letter names its source offset.
const several = (c: string): string =>
  `ab${c}cd e${c}f${c}g **hi${c}j** k[^1]${c}lm[^2]${c}[^3]no ${c}pq\n\n[^1]: r\n\n[^2]: s\n\n[^3]: t\n`;

for (const [unprinted, named] of [[SHY, 'a soft hyphen'], [ZWSP, 'a zero-width space']] as const) {
  for (const measure of [600, 120, 60, 45]) {
    describe(`several of ${named} in a paragraph ${measure} px wide (#1837)`, () => {
      const markdown = several(unprinted);
      const doc = buildDocument({ markdown }, config(measure), createMeasurementCache());
      const letter = /[a-z]/;

      it('the display list maps every painted letter to the place it is written at', () => {
        const seen = new Set<string>();
        for (const line of displayLines(doc)) {
          for (let k = 0; k < line.text.length; k++) {
            const ch = line.text[k]!;
            if (!letter.test(ch)) continue;
            expect(line.map[k], `${ch} of ${JSON.stringify(line.text)}`).toBe(markdown.indexOf(ch));
            seen.add(ch);
          }
        }
        expect([...seen].sort().join('')).toBe('abcdefghijklmnopqrst');
      });

      it('the source map answers every painted letter under a point on it', () => {
        const page = doc.pages[0]!;
        let asked = 0;
        for (const block of doc.blocks) {
          for (const line of block.lines) {
            let x = line.bbox.x;
            for (const seg of line.segments ?? []) {
              if (seg.kind === 'text' && seg.footnoteId === undefined) {
                [...seg.text].forEach((ch, j) => {
                  if (!letter.test(ch)) return;
                  const p = flowToPage(page, x + advance(seg.text.slice(0, j)) + 3.5, line.bbox.y + line.bbox.height / 2);
                  const at = markdown.indexOf(ch);
                  expect(sourceAt(doc, 0, p.x, p.y)[0]!.source, `${ch} of ${JSON.stringify(line.text)}`).toMatchObject({ start: at, end: at + 1 });
                  asked++;
                });
              }
              x += seg.width;
            }
          }
        }
        expect(asked).toBe(20);
      });
    });
  }

  for (const [name, c] of Object.entries(CASES)) {
    for (const editing of [false, true]) {
      describe(`the source of the characters painted after ${named}: ${name}${editing ? ', editing' : ''} (#1837)`, () => {
        const markdown = c.markdown(unprinted);
        const first = markdown.indexOf('mo');
        /** The source offset of letter `j` of the word. */
        const written = (j: number): number => first + j + (j >= CUT ? 1 : 0);
        const doc = buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config(c.measure), createMeasurementCache());
        const head = painted(doc, 'mo');
        const tail = c.divided ? painted(doc, 'lwim') : head;

        it('the line is set as the case asks, and does not print the character', () => {
          expect(tail.line === head.line).toBe(!c.divided);
          for (const block of doc.blocks) for (const line of block.lines) expect(line.text.includes(unprinted)).toBe(false);
          expect(markdown[written(CUT) - 1]).toBe(unprinted);
        });

        it('the display list maps each painted character to its own source character', () => {
          const lines = displayLines(doc);
          let letters = 0;
          for (const line of lines) {
            expect(line.map).toHaveLength(line.text.length);
            for (let k = 0; k < line.text.length; k++) {
              const at = line.map[k]!;
              if (at < 0) continue;
              // The hyphen a line adds where it divides the word at a soft
              // hyphen may stand for the soft hyphen; nothing else differs.
              const source = markdown[at] === SHY ? '-' : markdown[at];
              expect(source, `${JSON.stringify(line.text)}: character ${k} is mapped to ${at}`).toBe(line.text[k]);
            }
            // The letters of the word, each at its own offset.
            const start = line.text.indexOf(c.divided ? (line.text.includes('lwim') ? 'lwim' : 'mo') : 'molwim');
            if (start < 0) continue;
            const from = line.text.startsWith('lwim', start) ? CUT : 0;
            const to = line.text.startsWith('molwim', start) ? LETTERS.length : from === CUT ? LETTERS.length : CUT;
            for (let j = from; j < to; j++) {
              expect(line.map[start + j - from], `letter ${LETTERS[j]} of ${JSON.stringify(line.text)}`).toBe(written(j));
              letters++;
            }
            // And the full stop after the word, where the word ends.
            if (to === LETTERS.length) expect(line.map[start + to - from]).toBe(written(LETTERS.length));
          }
          expect(letters).toBe(LETTERS.length);
        });

        // (Divided, the word breaks elsewhere without the character.)
        if (!c.divided) it('the same text without the character is mapped one place earlier after the cut', () => {
          const bare = markdown.replace(unprinted, '');
          const plain = buildDocument({ markdown: bare, ...(editing ? { editing: true } : {}) }, config(c.measure), createMeasurementCache());
          const lines = displayLines(doc);
          displayLines(plain).forEach((line, i) => {
            expect(line.text).toBe(lines[i]!.text);
            for (let k = 0; k < line.text.length; k++) {
              const at = line.map[k]!;
              if (at >= 0) expect(bare[at]).toBe(line.text[k]);
              const with1 = lines[i]!.map[k]!;
              expect(at).toBe(with1 < 0 ? -1 : with1 - (with1 >= written(CUT) ? 1 : 0));
            }
          });
        });

        it('the source map answers the character under a point on each letter', () => {
          const page = doc.pages[0]!;
          for (let j = 0; j < LETTERS.length; j++) {
            const on = c.divided && j >= CUT ? { line: tail.line, x: tail.x + advance(LETTERS.slice(CUT, j)) } : { line: head.line, x: head.x + advance(LETTERS.slice(0, j)) };
            const p = flowToPage(page, on.x + 3.5, on.line.bbox.y + on.line.bbox.height / 2);
            const glyph = sourceAt(doc, 0, p.x, p.y)[0]!;
            expect(glyph.level).toBe('text');
            expect(glyph.source, `letter ${LETTERS[j]}`).toMatchObject({ kind: 'markdown', start: written(j), end: written(j) + 1 });
          }
          // The full stop after the word.
          const after = flowToPage(page, tail.x + advance(c.divided ? LETTERS.slice(CUT) : LETTERS) + 3.5, tail.line.bbox.y + tail.line.bbox.height / 2);
          expect(sourceAt(doc, 0, after.x, after.y)[0]!.source).toMatchObject({ start: written(LETTERS.length), end: written(LETTERS.length) + 1 });
        });
      });
    }
  }
}

describe('the printed source of adjacent title breaks (#2623)', () => {
  const br = '\\\\';
  for (const gap of [br.repeat(2), br + '  ' + br + br]) {
    for (const width of [400, 93, 53]) {
      it('keeps the letters beyond ' + JSON.stringify(gap) + ' at width ' + width, () => {
        const title = 'Abc' + gap + 'def ghi' + gap + 'jkl mno';
        const markdown = '# ' + title + ' {#sea}\r\n\r\nPort.';
        const doc = buildDocument({ markdown }, config(width), createMeasurementCache());
        const heading = doc.blocks.find(b => b.type === 'heading')!;
        const end = markdown.indexOf(' {');
        expect(heading.sourceEnd).toBe(end);
        expect(heading.lines.at(-1)!.sourceEnd).toBe(end);
        const painted = displayLines(doc);
        for (const ch of 'Abcdefghijklmno') {
          const line = painted.find(l => l.text.includes(ch))!;
          expect(line.map[line.text.indexOf(ch)], ch).toBe(markdown.indexOf(ch));
        }
        const offset = markdown.indexOf('mno') + 1;
        const rects = rangeRects(doc, { start: offset, end: offset + 1 });
        expect(rects).toHaveLength(1);
        const rect = rects[0]!.rect;
        const hit = sourceAt(doc, 0, rect.x + rect.width / 2, rect.y + rect.height / 2);
        expect(hit[0]?.source).toMatchObject({ start: offset, end: offset + 1 });
      });
    }
  }

  for (const editing of [false, true]) {
    it('keeps a final supplementary character with editing ' + String(editing), () => {
      const markdown = '# A' + br.repeat(3) + 'B🌊 {#sea}';
      const doc = buildDocument({ markdown, editing }, config(400), createMeasurementCache());
      const b = doc.blocks.find(b => b.type === 'heading')!;
      expect(b.sourceEnd).toBe(markdown.indexOf(' {'));
      expect(b.lines.at(-1)!.sourceEnd).toBe(b.sourceEnd);
      expect(b.lines.at(-1)!.text).toContain('B🌊');
    });
  }

  it('keeps both spaces when inline emphasis paints both', () => {
    const markdown = '# *Sea*' + br.repeat(2) + 'of August';
    const doc = buildDocument({ markdown }, config(400), createMeasurementCache());
    const b = doc.blocks.find(b => b.type === 'heading')!;
    expect(b.lines[0]!.text).toBe('Sea  of August');
    expect(b.lines[0]!.unprinted ?? []).toEqual([]);
    expect(b.sourceEnd).toBe(markdown.length);
  });
});
