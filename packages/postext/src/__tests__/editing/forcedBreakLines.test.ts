import { describe, expect, it } from 'vitest';
import type { VDTDocument } from '../../vdt.js';
import type { Resource } from '../../types.js';
import { withoutSpacesBeforeBreaks } from '../../pipeline/blocks/editingLines.js';
import { parseMarkdown } from '../../parse/index.js';
import { installSizedStub } from '../vertical/stub.js';
import { SETTINGS, build, stopAt, type Setting, type Stop } from './kit.js';

// #1867: under the editing layout a forced break has its line wherever a
// host writes one (`\` and a line feed in a paragraph, `\\` and a space in a
// heading), and the carets on both sides of it have places of their own:
// the one before it at the end of the line it ends, the one after it at
// the start of the line it opens.
// - A paragraph with a reference or a note call before a final break: the
//   placeholder of the empty line was placed by walking the spans with the
//   offsets of the block's text, and a span set whole holds other
//   characters, so it landed inside a word and the empty line was lost.
// - A heading set in the text: a break inside it is a line of its own, and
//   one at its end opens an empty line. Print keeps a space there.
// - Spaces typed before a break in the middle of a paragraph hang: the
//   line is not broken at them, which left an empty line before the break.

installSizedStub();

const figure: Resource = {
  id: 'f1', typeId: 'figure', kind: 'bitmap', caption: 'A figure.', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'f1.png', format: 'png', width: 400, height: 100 },
} as Resource;

/** Whether `later` stands on a line after `earlier`'s in the reading. */
function afterInReading(setting: Setting, earlier: Stop, later: Stop): boolean {
  if (later.caret.pageIndex !== earlier.caret.pageIndex) return later.caret.pageIndex > earlier.caret.pageIndex;
  return setting.name === 'vertical' ? later.x < earlier.x - 1 : later.y > earlier.y + 1;
}

/**
 * The break typed at `at`, `length` characters long, in `doc`: the caret
 * before it on the line of the character before it (`before`), the caret
 * after it on a later line, at its start when `next` (the character after
 * the break) is given.
 */
function expectLineOpened(doc: VDTDocument, setting: Setting, before: number, at: number, length: number, next?: number): void {
  const prior = stopAt(doc, before);
  const ending = stopAt(doc, at);
  expect(ending.line, 'the caret before the break ends its line').toBe(prior.line);
  const opened = stopAt(doc, at + length);
  expect(opened.line, 'the caret after the break is on another line').not.toBe(ending.line);
  expect(afterInReading(setting, ending, opened), 'the line the break opens comes after').toBe(true);
  if (next !== undefined) {
    const further = stopAt(doc, next + 1);
    expect(further.line).toBe(opened.line);
    expect((further.at - opened.at) * setting.sign).toBeGreaterThan(0);
  }
}

const lineTexts = (doc: VDTDocument, id: string): string[] => doc.blocks.filter((b) => b.id === id || b.id.startsWith(`${id}-cont`)).flatMap((b) => b.lines.map((l) => l.text));

describe('a forced break in the editing layout has its line (#1867)', () => {
  for (const setting of SETTINGS) {
    const { config } = setting;

    it(`${setting.name}: a paragraph with a reference before a final break`, () => {
      const head = `${setting.a} :ref{id="f1"} ${setting.long}`;
      const markdown = `${head}\\\n\n::resource{id="f1"}\n\n${setting.b}`;
      const doc = build(markdown, config, true, [figure]);
      expectLineOpened(doc, setting, head.length - 1, head.length, 2);
      // The empty line closes the paragraph and no word took the
      // placeholder: the lines hold the words they hold without the break.
      const lines = lineTexts(doc, 'block-0');
      expect(lines[lines.length - 1]).toBe('');
      const plain = lineTexts(build(`${head}\n\n::resource{id="f1"}\n\n${setting.b}`, config, true, [figure]), 'block-0');
      expect(lines.slice(0, -1).join('').replace(/\s/g, '')).toBe(plain.join('').replace(/\s/g, ''));
    });

    it(`${setting.name}: a paragraph with a note call before a final break`, () => {
      const head = `${setting.long}[^n]`;
      const markdown = `${head}\\\n\n${setting.b}\n\n[^n]: ${setting.a}`;
      const doc = build(markdown, config);
      const ending = stopAt(doc, head.length);
      const opened = stopAt(doc, head.length + 2);
      expect(opened.line).not.toBe(ending.line);
      expect(afterInReading(setting, ending, opened)).toBe(true);
      expect(stopAt(doc, head.length - 6).caret.pageIndex).toBe(ending.caret.pageIndex);
    });

    it(`${setting.name}: a break in the middle of a heading set in the text is a line of its own`, () => {
      const markdown = `## ${setting.a} \\\\ ${setting.b}\n\n${setting.long}`;
      const at = 3 + setting.a.length + 1;
      const doc = build(markdown, config);
      expect(doc.blocks[0]!.lines.map((l) => l.text.trim())).toEqual([setting.a, setting.b]);
      expectLineOpened(doc, setting, at - 2, at, 3, at + 3);
      // Print keeps a space there.
      expect(build(markdown, config, false).blocks[0]!.lines).toHaveLength(1);
    });

    it(`${setting.name}: a break at the end of a heading opens an empty line`, () => {
      const markdown = `## ${setting.a}\\\\ \n\n${setting.long}`;
      const at = 3 + setting.a.length;
      const doc = build(markdown, config);
      expect(doc.blocks[0]!.lines.map((l) => l.text)).toEqual([setting.a, '']);
      expectLineOpened(doc, setting, at - 1, at, 3);
    });

    it(`${setting.name}: spaces typed before a break in the middle hang after its line`, () => {
      // More spaces than a line holds: the line is never broken at them.
      const markdown = `${setting.a}${' '.repeat(120)}\\\n${setting.b}`;
      const at = setting.a.length + 120;
      const doc = build(markdown, config);
      expect(doc.blocks[0]!.lines.map((l) => l.text.trim())).toEqual([setting.a, setting.b]);
      expect(doc.blocks[0]!.lines[0]!.hangingSpaces?.count).toBe(120);
      expectLineOpened(doc, setting, setting.a.length - 1, at, 2, at + 2);
    });
  }
});

// #1876: the offset right after a reference or a note call that ends a
// block, where a host types the break, keeps its caret on the line the
// break ends, where it stands with no break.
describe('the caret after an atom that ends a block, before a forced break (#1876)', () => {
  /** Whether two carets share their line: a caret beside a superscript
   *  is shorter, and does not start where the line's do. */
  const sameRow = (a: Stop, b: Stop): boolean => {
    const span = (s: Stop) => (Math.abs(s.caret.to.y - s.caret.from.y) >= Math.abs(s.caret.to.x - s.caret.from.x)
      ? [Math.min(s.caret.from.y, s.caret.to.y), Math.max(s.caret.from.y, s.caret.to.y)]
      : [Math.min(s.caret.from.x, s.caret.to.x), Math.max(s.caret.from.x, s.caret.to.x)]) as [number, number];
    const [p, q] = [span(a), span(b)];
    return a.caret.pageIndex === b.caret.pageIndex && a.caret.blockId === b.caret.blockId && Math.min(p[1], q[1]) - Math.max(p[0], q[0]) > 0;
  };
  for (const setting of SETTINGS) {
    const { config } = setting;
    /** `head` ends in the atom that starts at `start`; `typed` is the break. */
    const expectKept = (head: string, start: number, typed: string, tail: string, resources: Resource[] = []) => {
      const at = head.length;
      const broken = build(`${head}${typed}${tail}`, config, true, resources);
      const plain = build(`${head}${tail}`, config, true, resources);
      const ending = stopAt(broken, at);
      expect(sameRow(ending, stopAt(broken, start - 1)), 'on the line of the atom').toBe(true);
      const kept = stopAt(plain, at);
      expect(Math.abs(ending.at - kept.at), 'where it stands with no break').toBeLessThan(0.5);
      if (setting.sign === 1 && setting.name !== 'vertical') expect(ending.at, 'past the atom').toBeGreaterThan(stopAt(broken, start).at);
      expect(sameRow(stopAt(broken, at + typed.length), ending), 'the break opens a line').toBe(false);
    };

    it(`${setting.name}: a note call ends a paragraph`, () => {
      expectKept(`${setting.a} ${setting.b}[^n]`, setting.a.length + 1 + setting.b.length, '\\\n', `\n\n${setting.b}\n\n[^n]: ${setting.a}`);
    });

    it(`${setting.name}: a reference ends a heading`, () => {
      const head = `## ${setting.a} :ref{id="f1"}`;
      expectKept(head, head.length - ':ref{id="f1"}'.length, '\\\\ ', `\n\n::resource{id="f1"}\n\n${setting.long}`, [figure]);
    });
  }
});

describe('the spaces before a forced break, as the measurers take a block (#1867)', () => {
  const BREAK = '\u2028';

  it('are left out of the text and of the spans, walked by their own text', () => {
    const [block] = parseMarkdown('See :ref{id="f1"} here   \\\nand more', { editing: true });
    expect(block!.text).toContain(`   ${BREAK}`);
    const out = withoutSpacesBeforeBreaks({ ...block!, spans: block!.spans.map((s) => (s.ref ? { ...s, text: 'Figure 12' } : s)) });
    expect(out.text).toBe(block!.text.replace(/ +\u2028/, BREAK));
    expect(out.sourceMap).toHaveLength(out.text.length);
    expect(out.spans.map((s) => s.text).join('')).toBe(`See Figure 12 here${BREAK}and more`);
  });

  it('across the end of a span, and leave a block without them as it is', () => {
    const [block] = parseMarkdown('*one*  \\\ntwo', { editing: true });
    expect(withoutSpacesBeforeBreaks(block!).spans.map((s) => s.text).join('')).toBe(`one${BREAK}two`);
    const [plain] = parseMarkdown('one\\\ntwo', { editing: true });
    expect(withoutSpacesBeforeBreaks(plain!)).toBe(plain);
  });
});
