import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import { idAfter } from '../../pipeline/build/passRenumber.js';
import type { VDTDocument } from '../../vdt.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, build } from '../editing/kit.js';

// #1850: Enter, and the join after it, laid out ahead name the comic
// strips of the chapter as a fresh build of the text names them. A strip's
// block is named by its content block (`comic-strip-12`): the pages after
// the edit, taken from the document before, name it by the number it has
// now, as they name every other block.

installSizedStub();

const ROOMY = 1e6;

const { long, config } = JUSTIFIED;

/** A floated strip of two lettered panels, its caption naming it. */
const strip = (n: number) => `:::strip{split="* | *" aspect=2.5 placement=top caption="Strip ${n}."}\n::panel\nana: Hello ${n}!\n::panel\nbo: Bye.\n:::`;

/** The names of the floats of each page. */
const floatIds = (doc: VDTDocument): string[][] => doc.pages.map((page) => (page.floats ?? []).map((b) => b.id));

/** The names of the strips, in the order they stand. */
const stripIds = (doc: VDTDocument): string[] => floatIds(doc).flat().filter((id) => id.startsWith('comic-strip-'));

/** Enter at `at` laid out ahead, then the join that undoes it, each by a
 *  build of the whole chapter or in its column as `whole` says: the floats
 *  of each page are named as a fresh build of the text names them. */
function expectNamedAsBuilt(markdown: string, at: number, whole: { enter: boolean; join: boolean }): void {
  const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
  const doc = build(markdown, config, true);
  expect(stripIds(doc)).toHaveLength(2);
  const ahead = createLayoutAhead({ content: { editing: true }, config, budget: ROOMY });
  // Readied at the caret, as the page editor does when idle: the whole
  // builds that tell what one takes are timed there.
  ahead.edit(doc, markdown, { start: at, end: at, text: '' });
  const entered = ahead.edit(doc, markdown, { start: at, end: at, text: '\n\n' });
  expect(entered.refused).toBeUndefined();
  expect(entered.whole === true, 'Enter laid out whole').toBe(whole.enter);
  expect(entered.markdown).toBe(after);
  const fresh = build(after, config, true);
  // Both strips stand after the paragraph Enter cuts in two.
  expect(stripIds(fresh)).toEqual(stripIds(doc).map((id) => `comic-strip-${Number(id.slice('comic-strip-'.length)) + 1}`));
  expect(floatIds(entered.document!)).toEqual(floatIds(fresh));

  const joined = ahead.edit(entered.document!, after, { start: at, end: at + 2, text: '' });
  expect(joined.refused).toBeUndefined();
  expect(joined.whole === true, 'the join laid out whole').toBe(whole.join);
  expect(joined.markdown).toBe(markdown);
  expect(floatIds(joined.document!)).toEqual(floatIds(doc));
}

describe('comic strips after Enter and the join laid out ahead', () => {
  /** A first page with room left under its text, then a break: what Enter
   *  changes stays on that page, and the pages from the break on are those
   *  of the document before with the numbers of now. */
  const book = (paragraphs: number) =>
    ['One', ...Array.from({ length: paragraphs }, () => long), ':::pagebreak', long, long, strip(1), ...Array.from({ length: 12 }, () => long), strip(2), long, long, 'Two'].join('\n\n');

  it('are named as a build names them, Enter laid out in its column', () => {
    const markdown = book(3);
    expectNamedAsBuilt(markdown, markdown.indexOf(long) + 40, { enter: false, join: true });
  });

  it('are named as a build names them, Enter in a full column laid out by a whole build', () => {
    const markdown = book(6);
    const column = build(markdown, config, true).pages[0]!.columns[0]!.blocks;
    expectNamedAsBuilt(markdown, column[column.length - 1]!.sourceStart! + 40, { enter: true, join: true });
  });
});

describe('the name of a strip after an edit that makes or takes a block', () => {
  // Content blocks before 4 keep their number; 4 is the one cut in two;
  // those from 5 on are one further.
  const r = { cut: 4, tail: 5, shift: 1, idCut: 7, idTail: 8, idShift: 1 };

  it('follows its content block', () => {
    expect(idAfter('comic-strip-3', r)).toBe('comic-strip-3');
    expect(idAfter('comic-strip-9', r)).toBe('comic-strip-10');
  });

  it('is not told for a strip the edit changed', () => {
    expect(idAfter('comic-strip-4', r)).toBeUndefined();
  });

  it('leaves other names that start alike as they are', () => {
    expect(idAfter('comic-strip-9-x', r)).toBe('comic-strip-9-x');
    expect(idAfter('comic:9', r)).toBe('comic:10');
  });
});
