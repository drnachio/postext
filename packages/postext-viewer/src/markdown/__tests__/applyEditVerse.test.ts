import { describe, expect, it } from 'vitest';
import { buildDocument, caretAt, caretRect, createMeasurementCache, parseMarkdown, type PostextConfig } from 'postext';
import { edit, mark, type } from './kit.js';

// #1872: keys in a poem set line by line, written as the editing layout
// reads them (#1868): an empty line of verse is a backslash alone on its
// line, and a blank line parts two stanzas.

/** The stanzas of a text as their lines, an empty line as `·`. */
function stanzas(text: string): string[] {
  const markdown = text.replace(/[|‹›]/g, '');
  return parseMarkdown(markdown, { editing: true }).map((b) => (b.verse?.stanza ? b.text.split('\n').map((l) => l || '·').join(' / ') : `p: ${b.text}`));
}

type Row = [name: string, before: string, input: string, after: string | null, reads?: string[]];

function check(rows: Row[]) {
  it.each(rows)('%s', (_name, before, input, after, reads) => {
    const out = edit(before, input);
    expect(out).toBe(after);
    if (out && reads) expect(stanzas(out)).toEqual(reads);
  });
}

describe('Enter in a poem', () => {
  check([
    ['at the end of a line: a line feed and a backslash', ':::verse\nOne|\nTwo\n:::', 'insertParagraph', ':::verse\nOne\n|\\\nTwo\n:::', ['One / · / Two']],
    ['at the end of a line that ends in a backslash: a line feed', ':::verse\nOne|\\\nTwo\n:::', 'insertParagraph', ':::verse\nOne\n|\\\nTwo\n:::', ['One / · / Two']],
    ['at the start of a line: a backslash and a line feed', ':::verse\nOne\n|Two\n:::', 'insertParagraph', ':::verse\nOne\n\\\n|Two\n:::', ['One / · / Two']],
    ['on an empty line: another empty line before it', ':::verse\nOne\n|\\\nTwo\n:::', 'insertParagraph', ':::verse\nOne\n\\\n|\\\nTwo\n:::', ['One / · / · / Two']],
    ['inside a line: a line feed, and the space after the caret goes', ':::verse\nOne| two\n:::', 'insertParagraph', ':::verse\nOne\n|two\n:::', ['One / two']],
    ['at the start of an indented line, which keeps its indent', ':::verse\nOne\n  |Two\n:::', 'insertParagraph', ':::verse\nOne\n\\\n  |Two\n:::', ['One / · / Two']],
    ['at the start of a stepped line, which stays stepped', ':::verse\nOne\n+ |Two\n:::', 'insertParagraph', ':::verse\nOne\n\\\n+ |Two\n:::', ['One / · / Two']],
    ['before a plus sign and a space, which stay text', ':::verse\na| + b\n:::', 'insertParagraph', ':::verse\na\n|\\+ b\n:::', ['a / + b']],
    ['at the end of the poem', ':::verse\nOne|\n:::\n\nAfter', 'insertParagraph', ':::verse\nOne\n|\\\n:::\n\nAfter', ['One / ·', 'p: After']],
    ['on the empty last line of a stanza: it opens the next stanza', ':::verse\nOne\nTwo\n|\\\n\nThree\n:::', 'insertParagraph', ':::verse\nOne\nTwo\n\n|\\\n\nThree\n:::', ['One / Two', '·', 'Three']],
    ['on an empty line alone in a stanza before others: one more line', ':::verse\nOne\n\n|\\\n\nThree\n:::', 'insertParagraph', ':::verse\nOne\n\n\\\n|\\\n\nThree\n:::', ['One', '· / ·', 'Three']],
    ['on the empty line alone in the last stanza: the poem is left', ':::verse\nOne\n\n|\\\n:::\n\nAfter', 'insertParagraph', ':::verse\nOne\n:::\n\n|\n\nAfter', ['One', 'p: ', 'p: After']],
    ['on the empty line of a poem of one: an empty paragraph in its place', 'Before\n\n:::verse\n|\\\n:::\n\nAfter', 'insertParagraph', 'Before\n\n|\n\nAfter', ['p: Before', 'p: ', 'p: After']],
    ['Shift + Enter on the empty last line: only a line', ':::verse\nOne\n|\\\n:::', 'insertLineBreak', ':::verse\nOne\n\\\n|\\\n:::', ['One / · / ·']],
    ['Shift + Enter at the end of a line', ':::verse\nOne|\nTwo\n:::', 'insertLineBreak', ':::verse\nOne\n|\\\nTwo\n:::', ['One / · / Two']],
  ]);

  it('Enter, Enter, Enter: a line, a stanza, out of the poem', () => {
    let now = ':::verse\nOne|\n:::\n\nAfter';
    const seen: string[][] = [];
    for (let k = 0; k < 3; k++) {
      now = edit(now, 'insertParagraph')!;
      seen.push(stanzas(now));
    }
    expect(seen).toEqual([['One / ·', 'p: After'], ['One', '·', 'p: After'], ['One', 'p: ', 'p: After']]);
    expect(type(now, 'x')).toBe(':::verse\nOne\n:::\n\nx|\n\nAfter');
  });

  it('text typed on an empty line is that line\'s', () => {
    const out = type(':::verse\nOne|\nTwo\n:::', '\nmid\n');
    expect(out).toBe(':::verse\nOne\nmid\n|\\\nTwo\n:::');
    expect(stanzas(out)).toEqual(['One / mid / · / Two']);
  });

  it('lines pasted into a poem are lines of it', () => {
    const out = edit(':::verse\nOne|\n:::', 'insertFromPaste', 'a\nb\nc\nd');
    expect(stanzas(out!)).toEqual(['Onea / b / c / d']);
  });
});

describe('Backspace and Delete in a poem', () => {
  check([
    ['Backspace after an empty line takes it with its line feed', ':::verse\nOne\n\\\n|Two\n:::', 'deleteContentBackward', ':::verse\nOne\n|Two\n:::', ['One / Two']],
    ['Backspace on an empty line takes it', ':::verse\nOne\n|\\\nTwo\n:::', 'deleteContentBackward', ':::verse\nOne|\nTwo\n:::', ['One / Two']],
    ['Backspace after a line ending in a backslash joins the lines', ':::verse\nOne\\\n|Two\n:::', 'deleteContentBackward', ':::verse\nOne|Two\n:::', ['OneTwo']],
    ['Backspace at the start of an indented line joins it, indent and all', ':::verse\nOne\n  |Two\n:::', 'deleteContentBackward', ':::verse\nOne|Two\n:::', ['OneTwo']],
    ['Backspace at a stanza\'s start joins it to the stanza before', ':::verse\nOne\n\n|Two\n:::', 'deleteContentBackward', ':::verse\nOne\n|Two\n:::', ['One / Two']],
    ['Backspace undoes the stanza a second Enter opened', ':::verse\nOne\n\n|\\\n:::', 'deleteContentBackward', ':::verse\nOne\n|\\\n:::', ['One / ·']],
    ['Backspace at the start of a poem does nothing', 'Before\n\n:::verse\n|One\n:::', 'deleteContentBackward', null],
    ['Backspace after a poem does not go into it', ':::verse\nOne\n:::\n\n|After', 'deleteContentBackward', null],
    ['Backspace on an empty paragraph after a poem takes it', ':::verse\nOne\n:::\n\n|\n\nAfter', 'deleteContentBackward', ':::verse\nOne|\n:::\n\nAfter', ['One', 'p: After']],
    ['Delete before an empty line takes it', ':::verse\nOne|\n\\\nTwo\n:::', 'deleteContentForward', ':::verse\nOne|\nTwo\n:::', ['One / Two']],
    ['Delete at a stanza\'s end joins the next stanza', ':::verse\nOne|\n\nTwo\n:::', 'deleteContentForward', ':::verse\nOne|\nTwo\n:::', ['One / Two']],
    ['Delete before a poem does not go into it', 'Before|\n\n:::verse\nOne\n:::', 'deleteContentForward', null],
    ['Delete at a poem\'s end does not leave it', ':::verse\nOne|\n:::\n\nAfter', 'deleteContentForward', null],
  ]);

  it('Backspace takes back what Enter wrote', () => {
    for (const before of [':::verse\nOne|\nTwo\n:::', ':::verse\nOne\n|Two\n:::', ':::verse\nOne\n|\\\nTwo\n:::', ':::verse\nOne\nTwo\n|\\\n\nThree\n:::']) {
      const entered = edit(before, 'insertParagraph')!;
      const back = edit(entered, 'deleteContentBackward')!;
      expect(back.replaceAll('|', ''), before).toBe(before.replaceAll('|', ''));
    }
  });
});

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
const page = { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } };
const HORIZONTAL: PostextConfig = { page, layout: { layoutType: 'single' }, bodyText: { hyphenation: { enabled: false } } };
const VERTICAL: PostextConfig = { page, locale: 'ja', layout: { layoutType: 'single', writingMode: 'vertical-rl' }, bodyText: { hyphenation: { enabled: false } } };

describe.each([
  ['horizontal', HORIZONTAL, false],
  ['vertical', VERTICAL, true],
] as const)('the caret after each key, %s', (_name, config, vertical) => {
  const keys: [input: string, typed?: string][] = [['insertParagraph'], ['insertText', 'x'], ['insertParagraph'], ['insertParagraph'], ['insertText', 'y'], ['deleteContentBackward'], ['deleteContentBackward'], ['deleteContentBackward']];

  it('stands where the text after the key puts it, a line on from the line before after Enter', () => {
    let now = 'Before.\n\n:::verse\nOne line|\nTwo lines\n:::\n\nAfter.';
    for (const [input, typed] of keys) {
      const before = mark(now);
      const next = edit(now, input, typed);
      expect(next, `${input} in ${now}`).not.toBeNull();
      now = next!;
      const { markdown, start: focus } = mark(now);
      const doc = buildDocument({ markdown, editing: true }, config, createMeasurementCache());
      const caret = caretRect(doc, focus)!;
      expect(caret, now).not.toBeNull();
      // The caret is where a click on it puts it.
      const hit = caretAt(doc, caret.pageIndex, (caret.from.x + caret.to.x) / 2, (caret.from.y + caret.to.y) / 2);
      expect(hit?.offset, now).toBe(focus);
      if (input === 'insertParagraph') {
        // Enter: the caret goes a line on (down, or to the left in
        // vertical writing) from where it was.
        const old = caretRect(buildDocument({ markdown: before.markdown, editing: true }, config, createMeasurementCache()), before.start)!;
        if (vertical) expect(caret.from.x, now).toBeLessThan(old.from.x);
        else expect(caret.from.y, now).toBeGreaterThan(old.from.y);
      }
    }
    expect(now).toBe('Before.\n\n:::verse\nOne line\nx|\nTwo lines\n:::\n\nAfter.');
  });
});
