import { describe, expect, it } from 'vitest';
import type { PostextConfig } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, VERTICAL, build } from './kit.js';

// #1835: the whole-book check (`check-editing.ts --spaces`) counted a line
// of a listing of the guide as moved by a space typed after a paragraph.
// The space was its own: it typed one at the end of every line that opens
// with a letter and stands before a blank line, and the second line of
// this listing is such a line. A listing keeps every character as written,
// so that line is a space wider, with the option and without it. A space
// typed after the paragraphs beside the listing moves nothing.

installSizedStub();

/** The paragraph, the listing and the paragraph after it, as the guide
 *  writes them, with what is typed after each paragraph and at the end of
 *  the listing's second line. */
const text = (afterParagraph = '', inListing = ''): string => [
  `A longer piece of code is a listing, written between fences of three backticks.${afterParagraph}`,
  '',
  '```js {title="chapter.js" lineNumbers highlight="4"}',
  'import { buildDocument } from \'postext\';',
  `import { renderToPdf } from 'postext-pdf';${inListing}`,
  '',
  'const doc = buildDocument(markdown, config);',
  'const pdf = await renderToPdf(doc, { fontProvider });',
  '```',
  '',
  `A line wider than its column turns over under a small mark.${afterParagraph}`,
].join('\n');

/** The line of {@link seen} that ends the listing's second line. */
const END_OF_SECOND = /^ [^|]*pdf';\|/;

const r2 = (n: number) => Math.round(n * 100) / 100;

/** What a reader sees of `doc`, as the whole-book check reads it: every
 *  block's place, every line's text (but for the spaces after it) and
 *  place. */
function seen(doc: VDTDocument): string[] {
  const out: string[] = [];
  for (const b of doc.blocks) {
    out.push(`${b.id} ${b.type} ${b.pageIndex}/${b.columnIndex} ${r2(b.bbox.x)},${r2(b.bbox.y)},${r2(b.bbox.width)},${r2(b.bbox.height)}`);
    for (const l of b.lines) out.push(` ${l.text.trimEnd()}|${r2(l.bbox.x)},${r2(l.bbox.y)},${r2(l.bbox.width)}|${r2(l.baseline)}|${l.hyphenated ? 1 : 0}`);
  }
  return out;
}

const SETTINGS: [string, PostextConfig][] = [
  ['horizontal', JUSTIFIED.config],
  ['Chinese, vertical', VERTICAL.config],
  ['Japanese, vertical', { ...VERTICAL.config, locale: 'ja' } as PostextConfig],
];

describe('a space typed beside a code listing', () => {
  for (const [name, config] of SETTINGS) {
    it(`${name}: after the paragraphs before and after the listing it moves nothing`, () => {
      const plain = seen(build(text(), config));
      expect(plain.some((line) => END_OF_SECOND.test(line))).toBe(true);
      expect(seen(build(text(' '), config))).toEqual(plain);
    });

    for (const editing of [true, false]) {
      it(`${name}, ${editing ? 'with the option' : 'in print'}: at the end of a line of the listing it is a character of the listing`, () => {
        const plain = seen(build(text(), config, editing));
        const typed = seen(build(text('', ' '), config, editing));
        expect(typed).toHaveLength(plain.length);
        const moved = plain.flatMap((line, i) => (line === typed[i] ? [] : [i]));
        // One line: the one that ends the listing's second, where the
        // space was typed (on these narrow pages the line turns over).
        expect(moved).toHaveLength(1);
        expect(plain[moved[0]!]).toMatch(END_OF_SECOND);
        const [before, after] = [plain[moved[0]!]!, typed[moved[0]!]!].map((line) => line.split('|'));
        expect(after![0]).toBe(before![0]);
        const width = (place: string) => Number(place.split(',')[2]);
        // A space of the listing's face wider, at the same place.
        expect(width(after![1]!)).toBeGreaterThan(width(before![1]!) + 1);
        expect(after![1]!.split(',').slice(0, 2)).toEqual(before![1]!.split(',').slice(0, 2));
      });
    }
  }
});
