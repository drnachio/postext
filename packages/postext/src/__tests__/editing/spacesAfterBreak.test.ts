import { describe, expect, it } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import type { ContentBlock } from '../../parse/index.js';
import type { PostextConfig } from '../../types.js';
import { caretAt, rangeRects } from '../../geometry/rangeGeometry.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, SETTINGS, VERTICAL, build, expectCaretsInOrder, stopAt } from './kit.js';

// #1809: with the editing option the spaces typed where the line after a
// forced break begins are typed text, as the ones a block opens with are
// (#1805): each a character of the block with its place in the source,
// its width and its caret stop. After a backslash that ends a line they
// are the ones the next line begins with; after `\\` they are the ones
// past the first, which ends the break as it does in print. Print reads
// every one of them as part of the break, as it did.

installSizedStub();

const BREAK = '\u2028';
const typed = (markdown: string): ContentBlock[] => parseMarkdown(markdown, { editing: true });
const brief = (blocks: ContentBlock[]) => blocks.map((b) => [b.type, b.text, b.sourceMap]);

describe('the spaces after a forced break, as the editing option reads them', () => {
  it('after a backslash that ends a line they are text, each with its place', () => {
    expect(brief(typed('a\\\n b'))).toEqual([['paragraph', `a${BREAK} b`, [0, 1, 3, 4]]]);
    expect(brief(typed('a\\\n   b'))).toEqual([['paragraph', `a${BREAK}   b`, [0, 1, 3, 4, 5, 6]]]);
    expect(brief(typed('a \\\n b'))).toEqual([['paragraph', `a ${BREAK} b`, [0, 1, 2, 4, 5]]]);
    expect(brief(typed('> a\\\n>  b'))).toEqual([['blockquote', `a${BREAK} b`, [2, 3, 7, 8]]]);
    expect(brief(typed('> a\\\n>    b'))).toEqual([['blockquote', `a${BREAK}   b`, [2, 3, 7, 8, 9, 10]]]);
  });

  it('after two backslashes the first space ends the break and the others are text', () => {
    expect(brief(typed('a\\\\  b'))).toEqual([['paragraph', `a${BREAK} b`, [0, 1, 4, 5]]]);
    expect(brief(typed('- a\\\\  b'))).toEqual([['listItem', `a${BREAK} b`, [2, 3, 6, 7]]]);
    expect(brief(typed('1. a\\\\    b'))).toEqual([['listItem', `a${BREAK}   b`, [3, 4, 7, 8, 9, 10]]]);
    expect(brief(typed('# a\\\\  b'))).toEqual([['heading', `a${BREAK} b`, [2, 3, 6, 7]]]);
    expect(brief(typed('## a \\\\   b'))).toEqual([['heading', `a${BREAK}  b`, [3, 5, 8, 9, 10]]]);
    // The line feed after them ends the line: the next line's are text.
    expect(brief(typed('a\\\\  \n  b'))).toEqual([['paragraph', `a${BREAK}  b`, [0, 1, 6, 7, 8]]]);
  });

  it('a break with no space typed after it reads as it does in print', () => {
    for (const markdown of ['a\\\nb', 'a\\\\ b', '- a\\\\ b', '# a\\\\ b', '# a \\\\ b', '# a\\\\b', '> a\\\n> b', '甄士隱 \\\\ 賈雨村']) {
      expect(brief(typed(markdown)).map(([type, text]) => [type, (text as string).replace(/ +(?=\u2028)/g, '')]), markdown).toEqual(brief(parseMarkdown(markdown)).map(([type, text]) => [type, text]));
      expect(typed(markdown)[0]!.text.includes(`${BREAK} `), markdown).toBe(false);
    }
  });

  it('what stands before a tab among them is indentation still', () => {
    expect(brief(typed('a\\\n\t b'))).toEqual([['paragraph', `a${BREAK} b`, [0, 1, 4, 5]]]);
    expect(brief(typed('a\\\n \tb'))).toEqual([['paragraph', `a${BREAK}b`, [0, 1, 5]]]);
    expect(brief(typed('> a\\\n> \t b'))).toEqual([['blockquote', `a${BREAK} b`, [2, 3, 8, 9]]]);
  });

  it('two breaks in a row keep theirs, each where it was typed', () => {
    expect(brief(typed('a\\\n \\\n  b'))).toEqual([['paragraph', `a${BREAK} ${BREAK}  b`, [0, 1, 3, 4, 6, 7, 8]]]);
    expect(brief(typed('- a\\\\  \\\\  b'))).toEqual([['listItem', `a${BREAK} ${BREAK} b`, [2, 3, 6, 7, 10, 11]]]);
  });

  it('the ones typed on the empty line a break opens at a block\'s end are the block\'s', () => {
    expect(brief(typed('a\\\n  \n\nb'))).toEqual([['paragraph', `a${BREAK}  `, [0, 1, 3, 4]], ['paragraph', 'b', [7]]]);
    expect(typed('a\\\n  \n\nb')[0]).toMatchObject({ sourceStart: 0, sourceEnd: 5, editing: true });
    expect(brief(typed('a\\\n  '))).toEqual([['paragraph', `a${BREAK}  `, [0, 1, 3, 4]]]);
    expect(brief(typed('- a\\\\  \n- b'))).toEqual([['listItem', `a${BREAK} `, [2, 3, 6]], ['listItem', 'b', [10]]]);
    expect(brief(typed('# a\\\\   \n\nb'))).toEqual([['heading', `a${BREAK}  `, [2, 3, 6, 7]], ['paragraph', 'b', [10]]]);
    expect(brief(typed('a\\\\  \n\nb'))).toEqual([['paragraph', `a${BREAK} `, [0, 1, 4]], ['paragraph', 'b', [7]]]);
    expect(brief(typed('> a\\\n>  \n\nb'))).toEqual([['blockquote', `a${BREAK} `, [2, 3, 7]], ['paragraph', 'b', [10]]]);
  });

  it('a space typed on that line leaves the paragraphs as they were', () => {
    for (const blank of ['\n', '\n\n', '\n\n\n', '\n\n\n\n']) {
      const shape = (blocks: ContentBlock[]) => blocks.map((b) => [b.type, b.text.replace(/ +$/, '')]);
      expect(shape(typed(`a\\\n ${blank}b`)), JSON.stringify(blank)).toEqual(shape(typed(`a\\\n${blank}b`)));
    }
  });

  it('print reads them as part of the break, as it did', () => {
    expect(brief(parseMarkdown('a\\\n   b'))).toEqual([['paragraph', `a${BREAK}b`, [0, 1, 6]]]);
    expect(brief(parseMarkdown('- a\\\\   b'))).toEqual([['listItem', `a${BREAK}b`, [2, 3, 8]]]);
    expect(brief(parseMarkdown('# a\\\\   b'))).toEqual([['heading', `a${BREAK}b`, [2, 3, 8]]]);
  });

  it('the block is one the editing layout sets', () => {
    expect(typed('a\\\n b')[0]!.editing).toBe(true);
    expect(typed('- a\\\\  b')[0]!.editing).toBe(true);
    expect(typed('# a\\\\  b')[0]!.editing).toBe(true);
    expect(typed('a\\\nb')[0]!.editing).toBeUndefined();
  });
});

const FORMS = [
  { name: 'a paragraph', write: (a: string, spaces: string, b: string) => `${a}\\\n${spaces}${b}`, at: (a: string) => a.length + 2 },
  { name: 'a quotation', write: (a: string, spaces: string, b: string) => `> ${a}\\\n> ${spaces}${b}`, at: (a: string) => a.length + 6 },
  { name: 'a list item', write: (a: string, spaces: string, b: string) => `- ${a}\\\\ ${spaces}${b}`, at: (a: string) => a.length + 5 },
];

describe('a space typed where the line after a forced break begins, on the page', () => {
  for (const setting of SETTINGS) {
    for (const form of FORMS) {
      it(`${setting.name}, ${form.name}: has a stop of its own and moves the line by its width`, () => {
        const { config, sign } = setting;
        const rest = form.name === 'a paragraph' ? setting.long : setting.b;
        const open = `${setting.b}\n\n`;
        const markdown = `${open}${form.write(setting.a, ' ', rest)}\n\n${setting.b}`;
        const at = open.length + form.at(setting.a);
        expect(markdown[at]).toBe(' ');
        const doc = build(markdown, config);
        const before = stopAt(doc, at);
        const after = stopAt(doc, at + 1);
        expect(after.line).toBe(before.line);
        const width = (after.at - before.at) * sign;
        expect(width).toBeGreaterThan(1);
        // The line starts where it does without the space, and its text a
        // space further in.
        const plain = build(`${open}${form.write(setting.a, '', rest)}\n\n${setting.b}`, config);
        const first = stopAt(plain, at);
        if (config.bodyText?.textAlign !== 'center') {
          expect(before.at).toBeCloseTo(first.at, 6);
          expect(after.at).toBeCloseTo(first.at + width * sign, 6);
        }
        // The line before the break stands where it stood.
        expect(stopAt(doc, open.length + 2).at).toBeCloseTo(stopAt(plain, open.length + 2).at, 6);
        // The point after the space reads back as its offset, and the
        // space is a piece of a range.
        expect(caretAt(doc, after.caret.pageIndex, after.x, after.y)?.offset).toBe(at + 1);
        const [piece, ...others] = rangeRects(doc, { start: at, end: at + 1 });
        expect(others).toEqual([]);
        expect(setting.name === 'vertical' ? piece!.rect.height : piece!.rect.width).toBeCloseTo(width, 6);
        expectCaretsInOrder(doc, 0, markdown.length, sign);
        // The block holds the text it held without it, and the line
        // before the break the words it held.
        const lines = (d: typeof doc) => d.blocks[1]!.lines.map((l) => l.text.trim());
        expect(lines(doc).join('').replace(/\s/g, '')).toBe(lines(plain).join('').replace(/\s/g, ''));
        expect(lines(doc)[0]).toBe(lines(plain)[0]);
      });
    }

    it(`${setting.name}: three of them are three stops, each as wide`, () => {
      const { config, sign } = setting;
      const markdown = `${setting.a}\\\n   ${setting.b}`;
      const doc = build(markdown, config);
      const at = setting.a.length + 2;
      const stops = [0, 1, 2, 3].map((k) => stopAt(doc, at + k));
      expect(new Set(stops.map((s) => s.line)).size).toBe(1);
      const one = (stops[1]!.at - stops[0]!.at) * sign;
      expect(one).toBeGreaterThan(1);
      expect((stops[2]!.at - stops[1]!.at) * sign).toBeCloseTo(one, 6);
      expect((stops[3]!.at - stops[2]!.at) * sign).toBeCloseTo(one, 6);
      expect(stopAt(doc, 0).line).not.toBe(stops[0]!.line);
      expectCaretsInOrder(doc, 0, markdown.length, sign);
    });

    it(`${setting.name}: a line between two breaks that holds nothing but spaces shows them one by one`, () => {
      const { config, sign } = setting;
      const markdown = `${setting.a}\\\n  \\\n${setting.b}`;
      const doc = build(markdown, config);
      const at = setting.a.length + 2;
      const stops = [0, 1, 2].map((k) => stopAt(doc, at + k));
      expect(new Set(stops.map((s) => s.line)).size).toBe(1);
      expect((stops[1]!.at - stops[0]!.at) * sign).toBeGreaterThan(1);
      expect((stops[2]!.at - stops[1]!.at) * sign).toBeGreaterThan(1);
      expect(doc.blocks[0]!.lines).toHaveLength(3);
      expectCaretsInOrder(doc, 0, markdown.length, sign);
    });
  }

  it('on the empty line a break opens at a block\'s end, each has its stop', () => {
    for (const markdown of ['One\\\n  \n\nTwo', '- One\\\\   \n- Two', '> One\\\n>   \n\nTwo']) {
      const doc = build(markdown, JUSTIFIED.config);
      // After `\\\\` the first space ends the break; after `>` it is the mark's.
      const at = markdown.indexOf('  ', 4) + (markdown.startsWith('One') ? 0 : 1);
      const stops = [0, 1, 2].map((k) => stopAt(doc, at + k));
      expect(new Set(stops.map((s) => s.line)).size, markdown).toBe(1);
      expect(stops[0]!.line, markdown).not.toBe(stopAt(doc, markdown.indexOf('One') + 1).line);
      expect(stops[1]!.at - stops[0]!.at, markdown).toBeGreaterThan(1);
      expect(stops[2]!.at - stops[1]!.at, markdown).toBeGreaterThan(1);
      expect(caretAt(doc, stops[2]!.caret.pageIndex, stops[2]!.x, stops[2]!.y)?.offset, markdown).toBe(at + 2);
    }
  });

  it('in a heading the space is one of the title, with its stop', () => {
    const markdown = '# One\\\\  Two\n\nText.';
    const doc = build(markdown, JUSTIFIED.config);
    const before = stopAt(doc, 8);
    const after = stopAt(doc, 9);
    expect(after.line).toBe(before.line);
    expect(after.at - before.at).toBeGreaterThan(1);
    expectCaretsInOrder(doc, 2, 12, 1);
  });

  it('a reference in the text leaves the words after it as they were written', () => {
    const table = { id: 't', typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0, placement: { position: 'here' }, caption: 'Hives', table: { model: { headerRowCount: 0, rows: [[{ content: 'a' }]] } } } as never;
    const words = (markdown: string) => build(markdown, JUSTIFIED.config, true, [table]).blocks.filter((b) => b.type === 'paragraph').map((b) => b.lines.map((l) => l.text).join(' ').replace(/\s+/g, ' ').trim());
    const plain = words('As :ref{id="t"} shows, the hive\\\nrests in winter.');
    expect(plain[0]).toBe('As Tab. 1 shows, the hive rests in winter.');
    expect(words(' As :ref{id="t"} shows, the hive\\\nrests in winter.')).toEqual(plain);
    expect(words('As :ref{id="t"} shows, the hive\\\n rests in winter.')).toEqual(plain);
    expect(words(' As :ref{id="t"} shows, the hive\\\n  rests in winter.')).toEqual(plain);
  });

  it('a text with no space after its forced breaks lays out as without the option', () => {
    // A heading's forced break is left out: under editing it opens a line
    // in the column, where print sets a space (#1867).
    for (const markdown of ['One\\\nTwo three.\n\nFour.', '- One\\\\ two\n- Three', '> One\\\n> two']) {
      const hash = (editing: boolean) => build(markdown, JUSTIFIED.config, editing).blocks.map((b) => [b.type, b.bbox, b.lines.map((l) => [l.text, l.bbox])]);
      expect(hash(true), markdown).toEqual(hash(false));
    }
  });
});

describe('a space typed in a title a design paints', () => {
  // A heading set through its design keeps no line of its own on the
  // page: the band paints its title, a forced break as a line of its own.
  const designed = (config: PostextConfig): PostextConfig => ({
    ...config,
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
  } as PostextConfig);

  // A Chinese title here is set as plain design text
  // (`cjk.composeDesignText: false`); the rows the CJK composer sets are
  // in `designTitleSpaces.test.ts` (#1822).
  const plainRows = { ...VERTICAL, config: { ...VERTICAL.config, cjk: { composeDesignText: false } } as PostextConfig };

  for (const setting of [JUSTIFIED, plainRows]) {
    const { a, b } = setting;
    const head = `# ${a} \\\\ ${b}`;
    // Where the second line of the title begins in the source.
    const second = head.length - b.length;
    // How far apart two stops of a page are, along their line.
    const apart = (doc: ReturnType<typeof build>, from: number, to: number) => (stopAt(doc, to).at - stopAt(doc, from).at) * setting.sign;

    it(`${setting.name}: after a forced break it has a stop of its own and moves the line`, () => {
      const plain = build(`${head}\n\nText.`, designed(setting.config));
      const spaced = build(`${head.slice(0, second)} ${b}\n\nText.`, designed(setting.config));
      expect(stopAt(spaced, second + 1).line).toBe(stopAt(spaced, second).line);
      expect(apart(spaced, second, second + 1)).toBeGreaterThan(1);
      // The letters of the line keep their distances, the space before
      // them; those of the first line stand where they were.
      for (let k = 0; k < b.length; k++) expect(apart(spaced, second + 1 + k, second + 2 + k)).toBeCloseTo(apart(plain, second + k, second + 1 + k), 3);
      expect(stopAt(spaced, second).line).toBe(stopAt(plain, second).line);
      for (let k = 2; k <= 2 + a.length; k++) expect(stopAt(spaced, k).at).toBeCloseTo(stopAt(plain, k).at, 3);
      expectCaretsInOrder(spaced, 2, head.length + 1, setting.sign);
    });

    it(`${setting.name}: where the title begins it has a stop of its own and moves the line`, () => {
      const plain = build(`${head}\n\nText.`, designed(setting.config));
      const spaced = build(`#  ${head.slice(2)}\n\nText.`, designed(setting.config));
      expect(stopAt(spaced, 3).line).toBe(stopAt(spaced, 2).line);
      expect(apart(spaced, 2, 3)).toBeGreaterThan(1);
      for (let k = 0; k < a.length; k++) expect(apart(spaced, 3 + k, 4 + k)).toBeCloseTo(apart(plain, 2 + k, 3 + k), 3);
      // The line after the break is where it was.
      for (let k = 0; k <= b.length; k++) expect(stopAt(spaced, second + 1 + k).at).toBeCloseTo(stopAt(plain, second + k).at, 3);
      expectCaretsInOrder(spaced, 2, head.length + 1, setting.sign);
    });
  }

  it('a title with no space typed in it is painted as without the option', () => {
    const markdown = '# One \\\\ Two\n\nText.';
    const band = (editing: boolean) => build(markdown, designed(JUSTIFIED.config), editing).pages.map((p) => p.openerBand);
    expect(JSON.stringify(band(true))).toBe(JSON.stringify(band(false)));
  });
});
