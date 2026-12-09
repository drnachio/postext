import { describe, expect, it } from 'vitest';
import type { VDTDocument } from '../../vdt.js';
import { buildDocument } from '../../pipeline/index.js';
import { caretRect, rangeRects } from '../../geometry/rangeGeometry.js';
import { moveCaret } from '../../geometry/caretMove.js';
import { installSizedStub } from '../vertical/stub.js';

// #1889: in the editing layout, the spaces typed at the end of a title
// set from an attribute (a part opener's, a box's) are the title's: each
// has a caret after it on the title's line, further along, and a rect, as
// at the end of a heading (#1856, #1858). The print layout prints the same.

installSizedStub();

const PART = (title: string) => `:::part{number="II" title="${title}"}\n:::\n\nAfter it.\n`;
const BOX = (title: string) => `Before it.\n\n:::callout{type="note" title="${title}"}\nThe outer box.\n:::\n`;
const HEADING = (title: string) => `# ${title}\n\nText.\n`;

const build = (markdown: string, editing: boolean): VDTDocument => buildDocument({ markdown, ...(editing ? { editing: true } : {}) });

/** The caret after `offset`'s character, as a host draws it at the end of
 *  what was typed. */
const after = (doc: VDTDocument, offset: number) => {
  const caret = caretRect(doc, offset, { affinity: 'upstream' });
  expect(caret, `caret at ${offset}`).not.toBeNull();
  return caret!;
};

const KINDS: Array<[string, (title: string) => string]> = [['a part opener', PART], ['a box', BOX], ['a heading', HEADING]];

describe.each(KINDS)('the spaces at the end of the title of %s', (_, make) => {
  it('a space typed after the last letter has a caret further along the line, and a rect', () => {
    const markdown = make('The craft ');
    const doc = build(markdown, true);
    const end = markdown.indexOf('The craft ') + 'The craft'.length;
    const letters = after(doc, end);
    const space = after(doc, end + 1);
    expect(space.blockId).toBe(letters.blockId);
    expect(space.from.y).toBeCloseTo(letters.from.y, 3);
    expect(space.from.x).toBeGreaterThan(letters.from.x + 1);
    const rects = rangeRects(doc, { start: end, end: end + 1 });
    expect(rects).toHaveLength(1);
    expect(rects[0]!.rect.x).toBeCloseTo(letters.from.x, 3);
    expect(rects[0]!.rect.x + rects[0]!.rect.width).toBeCloseTo(space.from.x, 3);
  });

  it('two spaces: a caret after each, one space apart', () => {
    const markdown = make('The craft  ');
    const doc = build(markdown, true);
    const end = markdown.indexOf('The craft  ') + 'The craft'.length;
    const [a, b, c] = [after(doc, end), after(doc, end + 1), after(doc, end + 2)];
    expect(b.from.x - a.from.x).toBeGreaterThan(1);
    expect(c.from.x - b.from.x).toBeCloseTo(b.from.x - a.from.x, 3);
    expect(c.blockId).toBe(a.blockId);
  });

  it('the arrows stop after the space and go on past it', () => {
    const markdown = make('The craft ');
    const doc = build(markdown, true);
    const end = markdown.indexOf('The craft ') + 'The craft'.length;
    expect(moveCaret(doc, markdown, { offset: end, affinity: 'upstream' }, 'next').offset).toBe(end + 1);
    expect(moveCaret(doc, markdown, { offset: end + 1, affinity: 'upstream' }, 'previous').offset).toBe(end);
    expect(moveCaret(doc, markdown, { offset: end + 1, affinity: 'upstream' }, 'next').offset).toBeGreaterThan(end + 1);
  });

  it('the print layout sets the title as it did', () => {
    const typed = build(make('The craft '), false);
    const bare = build(make('The craft'), false);
    const painted = (doc: VDTDocument) => JSON.stringify(doc.pages.map((p) => [p.openerBand?.blocks.map((b) => b.kind === 'text' ? [b.lines.map((l) => [l.text, l.width]), b.bbox] : b.kind), p.columns.map((c) => c.blocks.length)]));
    expect(painted(typed)).toBe(painted(bare));
  });
});

describe('a title set from an attribute, at the end of its measure', () => {
  const long = Array.from({ length: 14 }, () => 'craft').join(' ');

  it.each([['a part opener', PART], ['a box', BOX]] as const)('the space after the last letter of %s stands on the last line', (_, make) => {
    const markdown = make(`${long} `);
    const doc = build(markdown, true);
    const end = markdown.indexOf(long) + long.length;
    const letters = after(doc, end);
    const space = after(doc, end + 1);
    expect(space.from.y).toBeCloseTo(letters.from.y, 3);
    expect(space.from.x).toBeGreaterThan(letters.from.x + 1);
  });
});

describe('a part title whose value opens with a space', () => {
  it('each letter keeps its own place', () => {
    const markdown = PART(' The craft');
    const doc = build(markdown, true);
    const start = markdown.indexOf('The craft');
    const xs = Array.from({ length: 'The craft'.length + 1 }, (_, i) => after(doc, start + i).from.x);
    for (let i = 1; i < xs.length; i++) expect(xs[i]!).toBeGreaterThan(xs[i - 1]! + 1);
    const bare = build(PART('The craft'), true);
    const bareStart = PART('The craft').indexOf('The craft');
    expect(after(doc, start + 3).from.x).toBeCloseTo(after(bare, bareStart + 3).from.x, 3);
  });
});
