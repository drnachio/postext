import { describe, expect, it } from 'vitest';
import { blockAt, caretAt, rangeRects } from '../../geometry/rangeGeometry.js';
import type { PostextConfig, Resource } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, SETTINGS, build, expectCaretsInOrder, stopAt } from './kit.js';

// #1788: with the editing option, every space typed, an empty paragraph,
// the end of the text and the line after a forced break have a place on
// the page, and the geometry answers for them.

installSizedStub();

/** What a block is written as round its text: nothing for a paragraph, a
 *  marker before a list item, a heading or a quotation. */
interface Wrap {
  name: string;
  open: string;
}
const PARAGRAPH: Wrap = { name: 'a paragraph', open: '' };

function cases(config: PostextConfig, long: string, a: string, b: string, sign: 1 | -1, wrap: Wrap, text = long) {
  const open = wrap.open;

  it('a space at the end has a stop of its own, past the line', () => {
    const markdown = `${open}${text} \n\n${b}`;
    const doc = build(markdown, config);
    const space = open.length + text.length;
    const before = stopAt(doc, space);
    const after = stopAt(doc, space + 1);
    expect(after.line).toBe(before.line);
    expect((after.at - before.at) * sign).toBeGreaterThan(1);
    // The point after it reads back as its offset, the space is a piece of
    // a range, and the block holds it.
    expect(caretAt(doc, after.caret.pageIndex, after.x, after.y)?.offset).toBe(space + 1);
    const [piece, ...rest] = rangeRects(doc, { start: space, end: space + 1 });
    expect(rest).toEqual([]);
    expect(Math.max(piece!.rect.width, piece!.rect.height)).toBeGreaterThan(1);
    expect(blockAt(doc, before.caret.pageIndex, before.x, before.y)?.end).toBe(space + 1);
    expectCaretsInOrder(doc, 0, markdown.length, sign);
    // The lines are the ones of the text without it: their words, their
    // places and their widths.
    const plain = build(`${open}${text}\n\n${b}`, config);
    const set = (d: typeof doc) => d.blocks[0]!.lines.map((l) => [l.text.trimEnd(), l.bbox, l.segments?.map((s) => [s.kind, s.text, s.width])]);
    expect(set(doc)).toEqual(set(plain));
  });

  it('two spaces in a row are two stops, each with its room', () => {
    const at = text.indexOf(' ');
    const markdown = `${open}${text.slice(0, at)} ${text.slice(at)}`;
    const doc = build(markdown, config);
    const first = open.length + at;
    const stops = [stopAt(doc, first), stopAt(doc, first + 1), stopAt(doc, first + 2)];
    expect(new Set(stops.map((s) => s.line)).size).toBe(1);
    const one = (stops[1]!.at - stops[0]!.at) * sign;
    const two = (stops[2]!.at - stops[1]!.at) * sign;
    expect(one).toBeGreaterThan(1);
    expect(two).toBeCloseTo(one, 6);
    // Without the option the two are one space.
    const off = build(markdown, config, false);
    expect(off.blocks[0]!.lines[0]!.text).not.toContain('  ');
    expect(doc.blocks[0]!.lines[0]!.text).toContain('  ');
    expectCaretsInOrder(doc, 0, markdown.length, sign);
  });

  it('the text may end in a space', () => {
    const markdown = `${open}${a} `;
    const doc = build(markdown, config);
    const end = stopAt(doc, markdown.length);
    const before = stopAt(doc, markdown.length - 1);
    expect(end.line).toBe(before.line);
    expect((end.at - before.at) * sign).toBeGreaterThan(1);
    expectCaretsInOrder(doc, 0, markdown.length, sign);
  });
}

for (const setting of SETTINGS) {
  describe(`the editing layout on a ${setting.name} page`, () => {
    const { config, long, a, b, sign } = setting;
    cases(config, long, a, b, sign, PARAGRAPH);

    it('an empty paragraph is a block with one line', () => {
      const markdown = `${long}\n\n\n\n${b}`;
      const doc = build(markdown, config);
      const empty = long.length + 2;
      const block = doc.blocks.find((bl) => bl.sourceStart === empty && bl.sourceEnd === empty);
      expect(block?.lines.length).toBe(1);
      expect(block!.lines[0]!.text).toBe('');
      expect(block!.bbox.height).toBeGreaterThan(1);
      const at = stopAt(doc, empty);
      expect(at.caret.blockId).toBe(block!.id);
      expect(at.line).not.toBe(stopAt(doc, long.length).line);
      expect(at.line).not.toBe(stopAt(doc, empty + 2).line);
      expect(caretAt(doc, at.caret.pageIndex, at.x, at.y)).toMatchObject({ offset: empty, blockId: block!.id });
      expect(blockAt(doc, at.caret.pageIndex, at.x, at.y)).toMatchObject({ start: empty, end: empty, blockId: block!.id });
      // A range over it shows it; the range of the line feed after it too.
      expect(rangeRects(doc, { start: 0, end: markdown.length }).some((r) => r.blockId === block!.id)).toBe(true);
      expect(rangeRects(doc, { start: empty, end: empty + 1 }).map((r) => r.blockId)).toEqual([block!.id]);
      expect(rangeRects(doc, { start: empty - 1, end: empty })).toEqual([]);
      // The text around it is set as without it; off, there is no such block.
      const off = build(markdown, config, false);
      expect(off.blocks.length).toBe(doc.blocks.length - 1);
      expect(doc.blocks[0]!.lines).toEqual(off.blocks[0]!.lines);
      expectCaretsInOrder(doc, 0, markdown.length, sign);
    });

    it('the text may end in an empty paragraph', () => {
      const markdown = `${a}\n\n`;
      const doc = build(markdown, config);
      expect(doc.blocks.length).toBe(2);
      const end = stopAt(doc, markdown.length);
      expect(end.caret.blockId).toBe(doc.blocks[1]!.id);
      expect(end.line).not.toBe(stopAt(doc, a.length).line);
      expect(caretAt(doc, end.caret.pageIndex, end.x, end.y)?.offset).toBe(markdown.length);
      // A text of nothing is one empty paragraph.
      const nothing = build('', config);
      expect(nothing.blocks.length).toBe(1);
      expect(stopAt(nothing, 0).caret.blockId).toBe(nothing.blocks[0]!.id);
    });

    it('a forced break leaves a line after it, at the end of a paragraph too', () => {
      const markdown = `${a}  \\\n${b}\\\n\n${long}`;
      const doc = build(markdown, config);
      const first = doc.blocks[0]!;
      expect(first.lines.map((l) => l.text)).toEqual([a, b, '']);
      // The spaces before the first break hang past its line.
      const spaces = [stopAt(doc, a.length), stopAt(doc, a.length + 1), stopAt(doc, a.length + 2)];
      expect(new Set(spaces.map((s) => s.line)).size).toBe(1);
      expect((spaces[2]!.at - spaces[1]!.at) * sign).toBeCloseTo((spaces[1]!.at - spaces[0]!.at) * sign, 6);
      expect((spaces[1]!.at - spaces[0]!.at) * sign).toBeGreaterThan(1);
      // The line after the last break is the block's, where its source ends.
      const after = a.length + 4 + b.length + 2;
      expect(first.sourceEnd).toBe(after);
      const last = stopAt(doc, after);
      expect(last.caret.blockId).toBe(first.id);
      expect(last.line).not.toBe(stopAt(doc, after - 2).line);
      expect(caretAt(doc, last.caret.pageIndex, last.x, last.y)?.offset).toBe(after);
      expect(rangeRects(doc, { start: after, end: after + 2 }).some((r) => r.blockId === first.id)).toBe(true);
      // The lines before it are the ones of the paragraph without the
      // spaces and the last break.
      const plain = build(`${a}\\\n${b}\n\n${long}`, config);
      expect(first.lines.slice(0, 2).map((l) => [l.text, l.bbox])).toEqual(plain.blocks[0]!.lines.map((l) => [l.text, l.bbox]));
      expectCaretsInOrder(doc, 0, markdown.length, sign);
    });

    it('a break that opens a paragraph, or meets another, leaves an empty line', () => {
      const markdown = `${a}\\\n\\\n${b}`;
      const doc = build(markdown, config);
      expect(doc.blocks[0]!.lines.map((l) => l.text)).toEqual([a, '', b]);
      const middle = stopAt(doc, a.length + 2);
      expect(middle.line).not.toBe(stopAt(doc, a.length).line);
      expect(middle.line).not.toBe(stopAt(doc, a.length + 4).line);
      expectCaretsInOrder(doc, 0, markdown.length, sign);
    });
  });
}

describe('the editing layout in a list item', () => {
  const { config, long, a, b, sign } = JUSTIFIED;
  cases(config, long, a, b, sign, { name: 'a list item', open: '- ' });

  it('an item may be empty, and end in a forced break', () => {
    const markdown = `- ${a}\n- \n- ${b}\\\n\n${long}`;
    const doc = build(markdown, config);
    const items = doc.blocks.filter((bl) => bl.type === 'listItem');
    expect(items.map((bl) => bl.lines.map((l) => l.text))).toEqual([[a], [''], [b, '']]);
    const empty = `- ${a}\n- `.length;
    const at = stopAt(doc, empty);
    expect(at.caret.blockId).toBe(items[1]!.id);
    expect(caretAt(doc, at.caret.pageIndex, at.x, at.y)).toMatchObject({ offset: empty, blockId: items[1]!.id });
    expect(blockAt(doc, at.caret.pageIndex, at.x, at.y)).toMatchObject({ end: empty, blockId: items[1]!.id });
    expectCaretsInOrder(doc, 0, markdown.length, sign);
  });
});

describe('the editing layout in a heading', () => {
  const { config, a, b, sign } = JUSTIFIED;
  cases(config, 'The apiary at dawn', a, b, sign, { name: 'a heading', open: '## ' }, 'The apiary at dawn');
});

describe('the editing layout in a quotation', () => {
  const { config, long, a, b, sign } = JUSTIFIED;
  cases(config, long, a, b, sign, { name: 'a quotation', open: '> ' });

  it('a quotation may be empty, and end in a forced break', () => {
    const markdown = `>\n\n> ${a}\\\n\n${long}`;
    const doc = build(markdown, config);
    const quotes = doc.blocks.filter((bl) => bl.type === 'blockquote');
    expect(quotes.map((bl) => bl.lines.map((l) => l.text))).toEqual([[''], [a, '']]);
    expect(stopAt(doc, 1).caret.blockId).toBe(quotes[0]!.id);
    expectCaretsInOrder(doc, 0, markdown.length, sign);
  });
});

describe('the editing layout and a table cell', () => {
  // A cell's text is its resource's, not the chapter's Markdown: the
  // option leaves it as it is set without it.
  const table: Resource = {
    id: 't', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0, placement: { position: 'here' },
    caption: 'Two  spaces ',
    table: { model: { headerRowCount: 0, rows: [[{ content: 'One  two ' }, { content: '' }]] } },
  } as never;
  const markdown = 'Before the table.\n\n::resource{id="t"}\n\nAfter the table.';

  it('lays the table out as without the option', () => {
    const on = build(markdown, JUSTIFIED.config, true, [table]);
    const off = build(markdown, JUSTIFIED.config, false, [table]);
    expect(on.editing).toBe(true);
    expect(off.editing).toBeUndefined();
    expect(JSON.stringify({ ...on, editing: undefined })).toBe(JSON.stringify(off));
    expectCaretsInOrder(on, 0, markdown.length, 1);
  });
});

describe('the editing layout and a title printed in a band', () => {
  // A heading set through its design is painted by the band, not by its
  // own lines. In a text of that heading alone, the band's title is the
  // only text a caret can go to.
  const designed: PostextConfig = {
    ...JUSTIFIED.config,
    headings: {
      balancing: { enabled: false },
      levels: [{
        level: 1,
        advancedDesign: {
          enabled: true,
          slot: {
            elements: [{
              kind: 'text', id: 't', content: '{titleText}', fontSize: { value: 16, unit: 'pt' },
              placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: 'fill' } },
            }],
          },
        },
      }],
    },
  } as PostextConfig;
  const markdown = '# Contents {toc="false"}\n\n::resource{id="none"}\n';

  it('every offset has a caret, the ones off the title at its nearer end', () => {
    const doc = build(markdown, designed);
    expectCaretsInOrder(doc, 0, markdown.length, 1);
    expect(stopAt(doc, 0).at).toBe(stopAt(doc, 2).at);
    expect(stopAt(doc, markdown.length).at).toBe(stopAt(doc, '# Contents'.length).at);
    expect(stopAt(doc, 3).at).toBeGreaterThan(stopAt(doc, 2).at);
  });
});

describe('spaces typed at the end of a paragraph', () => {
  // The plain measurer and the formatted one do not break every paragraph
  // alike (a dash between two words, ragged text). A paragraph that only
  // ends in spaces is set without them by the measurer it would have
  // without them: its lines stay where they were.
  const ragged = { ...JUSTIFIED.config, bodyText: { ...JUSTIFIED.config.bodyText, textAlign: 'left' } } as PostextConfig;
  const DASHES = 'These sudden changes are not to be wished for —they are no model of a well-kept transition—, and yet they showed how far the air of a town can mend when its traffic is cut and the way people move about it changes.';
  // A line's text as its measurer leaves it (the plain one keeps the
  // space a ragged line ends in): the same measurer set both.
  const lines = (doc: ReturnType<typeof build>) => doc.blocks.flatMap((b) => b.lines.map((l) => [l.text, l.bbox.x, l.bbox.y, l.bbox.width, l.baseline]));

  for (const [name, config, text] of [
    ...SETTINGS.map((s) => [s.name, s.config, s.long] as [string, PostextConfig, string]),
    ['ragged', ragged, DASHES] as [string, PostextConfig, string],
    ['justified, with dashes', JUSTIFIED.config, DASHES] as [string, PostextConfig, string],
  ]) {
    it(`leave its lines as they were (${name})`, () => {
      // On pages of several widths, so that every word of the text ends
      // a line on one of them.
      for (let width = 220; width <= 340; width += 8) {
        const sized = { ...config, page: { ...config.page, width: { value: width, unit: 'pt' } } } as PostextConfig;
        const without = build(text, sized, false);
        for (const spaces of [' ', '   ']) {
          const typed = build(`${text}${spaces}\n\nNext.`, sized);
          const first = typed.blocks.filter((b) => b.sourceStart === 0);
          expect(lines({ ...typed, blocks: first }), `${width} pt`).toEqual(lines(without));
          const last = first[first.length - 1]!.lines.at(-1)!;
          expect(last.hangingSpaces?.count).toBe(spaces.length);
          expectCaretsInOrder(typed, 0, text.length + spaces.length, SETTINGS.find((s) => s.name === name)?.sign ?? 1);
        }
      }
    });
  }
});
