import { describe, expect, it } from 'vitest';
import type { PostextConfig } from '../../types.js';
import type { VDTDesignTextBlock, VDTDocument } from '../../vdt.js';
import { moveCaret, type CaretMove } from '../../geometry/caretMove.js';
import { caretAt, caretRect } from '../../geometry/rangeGeometry.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, build } from './kit.js';

// #1888: the title a box prints from its fence (`title="…"`) is text of
// the source, as a part opener's title is. Each of its letters has a
// caret, and the arrows walk into it from the text before the box, through
// it, into the box's first paragraph and back, in reading order.

installSizedStub();

const MARKDOWN = 'Before it.\n\n:::callout{type="note" title="Two boxes"}\nThe outer box.\n:::\n';
const TITLE = MARKDOWN.indexOf('Two boxes');
const TITLE_END = TITLE + 'Two boxes'.length;
const BODY = MARKDOWN.indexOf('The outer');
const BODY_END = BODY + 'The outer box.'.length;
const BEFORE_END = 'Before it.'.length;

const styled = (style: Record<string, unknown>): PostextConfig => ({
  ...JUSTIFIED.config,
  calloutStyles: [{ id: 'note', name: 'Note', ...style }],
} as PostextConfig);

const ICON = styled({ icon: { kind: 'glyph', glyph: '!', position: 'leading' } });
const CORNER = styled({ icon: { kind: 'glyph', glyph: '!', position: 'corner', cornerSide: 'outer' } });
const MARKER = styled({ marker: { kind: 'glyph', glyph: '☞', size: { value: 2, unit: 'em' }, gap: { value: 1, unit: 'em' } } });
const CAPITALS = styled({ titleStyle: { textTransform: 'uppercase' } });

/** The kinds of design block the box draws besides its title. */
const drawn = (doc: VDTDocument): string[] => doc.blocks.find((b) => b.type === 'callout')?.designOverlay?.blocks.map((b) => b.kind) ?? [];

const SETTINGS: Array<[string, PostextConfig]> = [
  ['the default box', JUSTIFIED.config],
  ['a box with an icon', ICON],
  ['a box with a corner icon', CORNER],
  ['a box with a marker', MARKER],
  ['a title set in capitals', CAPITALS],
];

const at = (doc: VDTDocument, offset: number, move: CaretMove, markdown = MARKDOWN) => moveCaret(doc, markdown, { offset }, move).offset;

/** The title the box draws, as its overlay holds it. */
function titleOf(doc: VDTDocument): VDTDesignTextBlock {
  const box = doc.blocks.find((b) => b.type === 'callout');
  const title = box?.designOverlay?.blocks.find((b): b is VDTDesignTextBlock => b.kind === 'text' && b.attr === 'title');
  expect(title, 'the box prints its title').toBeDefined();
  return title!;
}

/** Press `move` from `from` until the caret stops, the offsets it took. */
function walk(doc: VDTDocument, from: number, move: CaretMove): number[] {
  const out: number[] = [];
  let offset = from;
  for (let i = 0; i < 200; i++) {
    const next = at(doc, offset, move);
    if (next === offset) break;
    out.push(next);
    offset = next;
  }
  return out;
}

describe.each(SETTINGS)('the caret walks a box title (%s)', (_, config) => {
  const doc = build(MARKDOWN, config);

  it('draws the icon or the marker it asks for', () => {
    if (config === ICON || config === CORNER || config === MARKER) expect(drawn(doc).filter((k) => k === 'text').length).toBeGreaterThan(1);
  });

  it('maps the title to the value of its attribute', () => {
    const title = titleOf(doc);
    expect(title.sourceStart).toBe(TITLE);
    expect(title.sourceEnd).toBe(TITLE_END);
    expect(title.sourceMap).toEqual(Array.from({ length: TITLE_END - TITLE }, (_, i) => TITLE + i));
  });

  it('answers the table of the issue', () => {
    expect(at(doc, TITLE_END, 'right')).toBe(BODY);
    expect(at(doc, TITLE_END, 'next')).toBe(BODY);
    expect(at(doc, BODY, 'left')).toBe(TITLE_END);
    expect(at(doc, BODY, 'previous')).toBe(TITLE_END);
  });

  it('walks from the text before the box into the title and back', () => {
    expect(at(doc, BEFORE_END, 'right')).toBe(TITLE);
    expect(at(doc, TITLE, 'left')).toBe(BEFORE_END);
  });

  it('stops at every letter of the title, forwards and backwards', () => {
    const title = Array.from({ length: TITLE_END - TITLE + 1 }, (_, i) => TITLE + i);
    const body = Array.from({ length: BODY_END - BODY + 1 }, (_, i) => BODY + i);
    const before = Array.from({ length: BEFORE_END + 1 }, (_, i) => i);
    expect(walk(doc, 0, 'next')).toEqual([...before.slice(1), ...title, ...body]);
    expect(walk(doc, BODY_END, 'previous')).toEqual([...before, ...title, ...body.slice(0, -1)].reverse());
  });

  it('draws each caret of the title on its line, above the box text', () => {
    const title = titleOf(doc);
    const body = caretRect(doc, BODY)!;
    let x = -Infinity;
    for (let offset = TITLE; offset <= TITLE_END; offset++) {
      const caret = caretRect(doc, offset);
      expect(caret, `caret at ${offset}`).not.toBeNull();
      expect(caret!.from.y).toBeLessThan(body.from.y);
      expect(caret!.from.x).toBeGreaterThanOrEqual(x - 1e-6);
      expect(caret!.from.x).toBeGreaterThanOrEqual(title.bbox.x - 1e-6);
      expect(caret!.from.x).toBeLessThanOrEqual(title.bbox.x + title.bbox.width + 1e-6);
      x = caret!.from.x;
    }
  });

  it('answers a press on the title with an offset of it', () => {
    const title = titleOf(doc);
    const line = title.lines[0]!;
    const hit = caretAt(doc, doc.blocks.find((b) => b.type === 'callout')!.pageIndex, title.bbox.x + line.xOffset + line.width / 2, line.baselineY - 2);
    expect(hit?.offset).toBeGreaterThan(TITLE);
    expect(hit?.offset).toBeLessThan(TITLE_END);
  });

  it('goes up and down between the title and the box first line', () => {
    const up = at(doc, BODY + 2, 'up');
    expect(up).toBeGreaterThanOrEqual(TITLE);
    expect(up).toBeLessThanOrEqual(TITLE_END);
    const down = at(doc, TITLE + 2, 'down');
    expect(down).toBeGreaterThanOrEqual(BODY);
    expect(down).toBeLessThanOrEqual(BODY_END);
    expect(at(doc, TITLE + 2, 'up')).toBeLessThanOrEqual(BEFORE_END);
  });

  it('moves a word at a time through the title', () => {
    expect(at(doc, BODY, 'previousWord')).toBe(MARKDOWN.indexOf('boxes'));
    expect(at(doc, TITLE_END, 'nextWord')).toBe(BODY + 'The'.length);
    expect(at(doc, BEFORE_END, 'nextWord')).toBe(TITLE + 'Two'.length);
    expect(at(doc, TITLE, 'previousWord')).toBe(MARKDOWN.indexOf('it.'));
  });
});

describe('a box title the fence does not write', () => {
  it('a style\'s own title is no text of the source: the walk goes on into the box', () => {
    const markdown = 'Before it.\n\n:::callout{type="note"}\nThe outer box.\n:::\n';
    const doc = build(markdown, styled({ title: 'Mind' }));
    const body = markdown.indexOf('The outer');
    expect(at(doc, BEFORE_END, 'right', markdown)).toBe(body);
    expect(at(doc, body, 'left', markdown)).toBe(BEFORE_END);
  });

  it('the title a split box repeats is furniture: no caret on the next page', () => {
    const long = Array.from({ length: 60 }, () => 'The keeper walked the hives at dawn and read the frames.').join(' ');
    const markdown = `:::callout{type="note" title="Two boxes"}\n${long}\n:::\n`;
    const doc = build(markdown, styled({ repeatTitle: true }));
    const titles = doc.blocks.filter((b) => b.type === 'callout').flatMap((b) => b.designOverlay?.blocks ?? [])
      .filter((b): b is VDTDesignTextBlock => b.kind === 'text' && b.lines.some((l) => l.text.startsWith('Two boxes')));
    expect(titles.length).toBeGreaterThan(1);
    expect(titles.filter((t) => t.sourceStart !== undefined)).toHaveLength(1);
    const start = markdown.indexOf('Two boxes');
    const first = doc.blocks.find((b) => b.type === 'callout')!;
    expect(caretRect(doc, start)?.pageIndex).toBe(first.pageIndex);
    expect(at(doc, start, 'left', markdown)).toBe(start);
  });
});
