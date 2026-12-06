import { describe, expect, it } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import type { ContentBlock } from '../../parse/index.js';
import { caretAt, caretRect, rangeRects } from '../../geometry/rangeGeometry.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, RIGHT_TO_LEFT, build, stopAt } from './kit.js';

// #1795: a backslash before the block marker a line of text begins with
// sets the marker as text. The backslash has no place of its own: the
// marker keeps its offset in the source.

installSizedStub();

const brief = (blocks: ContentBlock[]) => blocks.map((b) => [b.type, b.text]);
const only = (markdown: string, editing = false): ContentBlock => {
  const blocks = parseMarkdown(markdown, editing ? { editing: true } : undefined);
  expect(blocks, markdown).toHaveLength(1);
  return blocks[0]!;
};

describe('the markers a paragraph can begin with', () => {
  const rows: Array<[string, string, number[]]> = [
    ['\\* star', '* star', [1, 2, 3, 4, 5, 6]],
    ['\\+ plus', '+ plus', [1, 2, 3, 4, 5, 6]],
    ['\\- dash', '- dash', [1, 2, 3, 4, 5, 6]],
    ['\\# hash', '# hash', [1, 2, 3, 4, 5, 6]],
    ['\\> quote', '> quote', [1, 2, 3, 4, 5, 6, 7]],
    ['1\\. one', '1. one', [0, 2, 3, 4, 5, 6]],
    ['1\\) one', '1) one', [0, 2, 3, 4, 5, 6]],
    ['12\\. twelve', '12. twelve', [0, 1, 3, 4, 5, 6, 7, 8, 9, 10]],
    ['\u0661\\. one', '\u0661. one', [0, 2, 3, 4, 5, 6]],
    ['\u06f1\\) one', '\u06f1) one', [0, 2, 3, 4, 5, 6]],
  ];
  it.each(rows)('%s', (markdown, text, sourceMap) => {
    for (const editing of [false, true]) {
      expect(only(markdown, editing)).toMatchObject({ type: 'paragraph', text, sourceMap, sourceStart: 0, sourceEnd: markdown.length });
    }
  });

  it('reads them as the blocks they open without the backslash', () => {
    expect(brief(parseMarkdown('- dash'))).toEqual([['listItem', 'dash']]);
    expect(brief(parseMarkdown('# hash'))).toEqual([['heading', 'hash']]);
    expect(brief(parseMarkdown('> quote'))).toEqual([['blockquote', 'quote']]);
    expect(brief(parseMarkdown('1. one'))).toEqual([['listItem', 'one']]);
  });

  it('needs no space after the marker, as the inline escapes need none', () => {
    expect(only('\\-dash').text).toBe('-dash');
    expect(only('\\#hash').text).toBe('#hash');
    expect(only('1\\.5 km').text).toBe('1.5 km');
    expect(only('\\---').text).toBe('---');
  });

  it('takes the indentation of the line before the backslash', () => {
    expect(only('  \\- dash')).toMatchObject({ text: '- dash', sourceMap: [3, 4, 5, 6, 7, 8] });
  });
});

describe('the fences a line can open with', () => {
  it('sets the colons of a container or a directive as text', () => {
    expect(brief(parseMarkdown('\\:::callout\nInside\n\\:::'))).toEqual([['paragraph', ':::callout Inside :::']]);
    expect(only('\\::: note')).toMatchObject({ text: '::: note', sourceMap: [1, 2, 3, 4, 5, 6, 7, 8] });
    expect(only('\\::::page{template="a"}').text).toBe('::::page{template="a"}');
    expect(only('\\:::pagebreak').text).toBe(':::pagebreak');
    expect(only('\\::resource{id="fig"}').text).toBe('::resource{id="fig"}');
  });

  it('opens no inline directive with those colons', () => {
    const block = only('\\::ref{id="fig"} and more');
    expect(block.text).toBe('::ref{id="fig"} and more');
    expect(block.spans.some((s) => s.ref)).toBe(false);
  });

  it('sets a code fence as text, as the inline escapes already did', () => {
    expect(only('\\```js').text).toBe('```js');
    expect(only('\\~~~').text).toBe('~~~');
  });

  it('prints the backslash before a single colon and before a pipe, which open nothing', () => {
    expect(only('\\: x').text).toBe('\\: x');
    expect(only('\\| a | b |').text).toBe('\\| a | b |');
    expect(only('| a | b |').text).toBe('| a | b |');
  });
});

describe('every line of a paragraph', () => {
  it('reads the escape on a line joined to the one before', () => {
    expect(only('text\n\\- dash')).toMatchObject({ text: 'text - dash', sourceMap: [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11] });
    expect(only('text\n\\# hash').text).toBe('text # hash');
    expect(brief(parseMarkdown('text\n- dash'))).toEqual([['paragraph', 'text'], ['listItem', 'dash']]);
  });

  it('reads it on the line after a forced break', () => {
    const block = only('One\\\n\\- two');
    expect(block.text.replace(/[^\w -]/g, '|')).toBe('One|- two');
    expect(block.sourceMap).toEqual([0, 1, 2, 3, 6, 7, 8, 9, 10]);
  });

  it('reads it in a box and in a footnote', () => {
    expect(brief(parseMarkdown(':::callout\n\\- in a box\n:::')).filter(([type]) => type === 'paragraph')).toEqual([['paragraph', '- in a box']]);
    expect(only('[^n]: \\- a note')).toMatchObject({ text: '- a note', footnoteDef: 'n' });
  });

  it('leaves a backslash inside a formula or inline code that began on a line before', () => {
    const maths = only('a $x\n\\> y$ b');
    expect(maths.spans.find((s) => s.math)?.math?.tex).toBe('x \\> y');
    expect(only('a `x\n\\- y` b').text).toBe('a x \\- y b');
    // A dollar sign that opens nothing is not a formula.
    expect(only('costs $5\n\\- more').text).toBe('costs $5 - more');
  });
});

describe('what is not an escape', () => {
  it('prints a backslash that is not at the start of a line', () => {
    expect(only('a \\- b').text).toBe('a \\- b');
    expect(only('a \\# b 1\\. c').text).toBe('a \\# b 1\\. c');
    expect(only('\\- \\- two').text).toBe('- \\- two');
  });

  it('prints a backslash before a character that opens no block', () => {
    expect(only('\\= x').text).toBe('\\= x');
    expect(only('\\! x').text).toBe('\\! x');
    expect(only('a\\. one').text).toBe('a\\. one');
  });

  it('prints the backslashes before the one that escapes', () => {
    expect(only('\\\\- dash')).toMatchObject({ text: '\\- dash', sourceMap: [0, 2, 3, 4, 5, 6, 7] });
    expect(only('1\\\\. one').text).toBe('1\\. one');
    expect(only('\\\\* star').text).toBe('\\* star');
  });
});

describe('list items, quotations and headings', () => {
  it('reads the escape where the text of a list item begins', () => {
    expect(only('- \\- dash')).toMatchObject({ type: 'listItem', text: '- dash', sourceMap: [3, 4, 5, 6, 7, 8] });
    expect(only('1. 1\\. one')).toMatchObject({ type: 'listItem', text: '1. one', sourceMap: [3, 5, 6, 7, 8, 9] });
    expect(only('- [ ] \\# task')).toMatchObject({ type: 'listItem', text: '# task', listKind: 'task' });
  });

  it('reads it on every line of a quotation, and maps a quoted > past the marker of its line', () => {
    expect(only('> \\> one\n> \\> two')).toMatchObject({ type: 'blockquote', text: '> one > two', sourceMap: [3, 4, 5, 6, 7, 8, 12, 13, 14, 15, 16] });
    expect(only('> \\- dash')).toMatchObject({ type: 'blockquote', text: '- dash', sourceMap: [3, 4, 5, 6, 7, 8] });
    expect(only('> > nested').sourceMap).toEqual([2, 3, 4, 5, 6, 7, 8, 9]);
    expect(only('> plain\n> text')).toMatchObject({ text: 'plain text', sourceMap: [2, 3, 4, 5, 6, 7, 10, 11, 12, 13] });
  });

  it('reads it where a title begins, and maps a title that begins with a hash to its own hash', () => {
    expect(only('# \\# hash')).toMatchObject({ type: 'heading', text: '# hash', sourceMap: [3, 4, 5, 6, 7, 8] });
    expect(only('## 1\\. One {style="x"}')).toMatchObject({ type: 'heading', text: '1. One', level: 2, sourceMap: [3, 5, 6, 7, 8, 9] });
    expect(only('# #1 seed').sourceMap).toEqual([2, 3, 4, 5, 6, 7, 8]);
    expect(only('  ## Indented *it*')).toMatchObject({ text: 'Indented it', sourceMap: [5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 16] });
  });
});

describe('the editing layout', () => {
  it('keeps the spaces of a line that begins with an escaped marker', () => {
    expect(only('\\- dash  ', true)).toMatchObject({ text: '- dash  ', sourceMap: [1, 2, 3, 4, 5, 6, 7, 8], editing: true });
    expect(only('- \\- x ', true)).toMatchObject({ type: 'listItem', text: '- x ', sourceMap: [3, 4, 5, 6] });
    expect(only('\\-', true)).toMatchObject({ text: '-', sourceMap: [1] });
  });
});

describe('the marker on the page', () => {
  const rows: Array<[string, number]> = [
    ['\\- dash and more', 1],
    ['\\# hash and more', 1],
    ['\\> quote and more', 1],
    ['\\::: fence and more', 1],
    ['1\\. one and more', 0],
  ];
  for (const setting of [JUSTIFIED, RIGHT_TO_LEFT]) {
    for (const editing of [false, true]) {
      it.each(rows)(`%s: caretRect and caretAt agree on its place (${setting.name}${editing ? ', editing' : ''})`, (markdown, marker) => {
        const doc = build(`${setting.a}\n\n${markdown}\n\n${setting.b}`, setting.config, editing);
        const base = setting.a.length + 2;
        const line = doc.blocks.find((b) => b.sourceStart === base)!.lines[0]!;
        expect(line.text.startsWith(markdown.replace(/\\/g, '').slice(0, 3))).toBe(true);
        const stop = stopAt(doc, base + marker);
        const hit = caretAt(doc, stop.caret.pageIndex, stop.x, stop.y);
        expect(hit?.offset).toBe(base + marker);
        // The marker is the line's first character: its caret is the
        // start of the line, and the one after it is further along (in
        // the right-to-left page these Latin words are a run set the
        // other way, whose carets the direction tests cover).
        const after = stopAt(doc, base + marker + 1);
        expect(after.line).toBe(stop.line);
        if (setting === JUSTIFIED) expect(after.at - stop.at).toBeGreaterThan(0);
        // The backslash has no place of its own.
        const slash = markdown.indexOf('\\');
        const atSlash = caretRect(doc, base + slash)!;
        const beside = caretRect(doc, base + slash + 1)!;
        expect(atSlash.from).toEqual(beside.from);
        // A selection over the marker paints it.
        expect(rangeRects(doc, { start: base + marker, end: base + marker + 1 }).length).toBeGreaterThan(0);
      });
    }
  }

  it('lays the text out as the same words typed without a marker to escape', () => {
    const escaped = build(`${JUSTIFIED.long}\n\n\\- ${JUSTIFIED.long}`, JUSTIFIED.config, false);
    const plain = build(`${JUSTIFIED.long}\n\n\u2010 ${JUSTIFIED.long}`, JUSTIFIED.config, false);
    expect(escaped.blocks.map((b) => b.lines.length)).toEqual(plain.blocks.map((b) => b.lines.length));
    expect(escaped.blocks[1]!.lines[0]!.text.startsWith('- The keeper')).toBe(true);
  });
});
