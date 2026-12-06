import { describe, expect, it } from 'vitest';
import type { DesignElement, PostextConfig } from '../../types.js';
import type { VDTDesignTextBlock, VDTDocument } from '../../vdt.js';
import { bandTitleBlocks, mirrorsSource } from '../../geometry/bandTitle.js';
import { caretAt, caretRect, rangeRects } from '../../geometry/rangeGeometry.js';
import { installSizedStub } from '../vertical/stub.js';
import { VERTICAL, build, expectCaretsInOrder, stopAt, type Setting } from './kit.js';

// #1822: a title a design paints is set row by row, and a row of Chinese
// or Japanese by the CJK composer (`cjk.composeDesignText`, the default
// for those texts), which starts a row at its first character. With the
// editing option the spaces typed where a row of the title begins (#1805,
// #1809) are set: each with its width and its caret stop, as in a row set
// as plain text. Print, and a title with no space typed in it, are set as
// they were.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });

/** The title's text element: left-aligned, so a row starts where its box does. */
const TITLE: DesignElement = {
  kind: 'text', id: 't', content: '{titleText}', fontSize: pt(16), align: 'left',
  placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: 'fill' } },
};

/** `config` with its first-level headings painted by `element`, across
 *  the page (`span: 'page'`: the band a chapter opens with) or in the
 *  column, in the heading's own design. */
const designed = (config: PostextConfig, element: DesignElement = TITLE, span: 'page' | 'column' = 'column'): PostextConfig => ({
  ...config,
  headings: {
    balancing: { enabled: false },
    levels: [{ level: 1, span, advancedDesign: { enabled: true, slot: { elements: [element] } } }],
  },
} as PostextConfig);

const horizontal = (config: PostextConfig): PostextConfig => ({ ...config, layout: { columns: 1 } } as PostextConfig);
const japanese = (config: PostextConfig): PostextConfig => ({ ...config, locale: 'ja' } as PostextConfig);

// The rows the composer sets: Chinese and Japanese, down the page and
// across it.
const SETTINGS: Setting[] = [
  { ...VERTICAL, name: 'Chinese, vertical' },
  { ...VERTICAL, name: 'Chinese, horizontal', config: horizontal(VERTICAL.config) },
  { ...VERTICAL, name: 'Japanese, vertical', config: japanese(VERTICAL.config), a: 'こころ', b: '先生と私' },
  { ...VERTICAL, name: 'Japanese, horizontal', config: horizontal(japanese(VERTICAL.config)), a: 'こころ', b: '先生と私' },
];

/** The text of the page that mirrors the title. */
function titleOf(doc: VDTDocument): VDTDesignTextBlock {
  for (let p = 0; p < doc.pages.length; p++) {
    const title = bandTitleBlocks(doc, p).find(mirrorsSource);
    if (title) return title;
  }
  throw new Error('no title on the pages');
}
const rows = (doc: VDTDocument) => titleOf(doc).lines.map((l) => [l.text, l.width]);

/** How far apart two stops of a page are, along their line. */
const apart = (doc: VDTDocument, from: number, to: number): number => stopAt(doc, to).at - stopAt(doc, from).at;

describe('a space typed where a row of a title begins, in a title the CJK composer sets for a design', () => {
  for (const setting of SETTINGS) {
    const { a, b } = setting;
    const head = `# ${a} \\\\ ${b}`;
    // Where the second row of the title begins in the source.
    const second = head.length - b.length;
    // A space of the title's face, on the stub: a quarter of its size,
    // which a letter of the title is as wide as.
    const space = (doc: VDTDocument) => apart(doc, second, second + 1) / 4;

    for (const span of ['column', 'page'] as const) {
      const config = designed(setting.config, TITLE, span);

      it(`${setting.name}, ${span}: after a forced break it has a stop of its own and moves the row by its width`, () => {
        const plain = build(`${head}\n\nText.`, config);
        const spaced = build(`${head.slice(0, second)} ${b}\n\nText.`, config);
        expect(titleOf(spaced).sourceText).toBe(`${a}\n ${b}`);
        expect(titleOf(spaced).lines.map((l) => l.text)).toEqual([a, ` ${b}`]);
        // Two places for the offsets before the space and after it.
        const before = caretRect(spaced, second)!;
        const after = caretRect(spaced, second + 1)!;
        expect([after.from.x, after.from.y]).not.toEqual([before.from.x, before.from.y]);
        expect(stopAt(spaced, second + 1).line).toBe(stopAt(spaced, second).line);
        const width = apart(spaced, second, second + 1);
        expect(width).toBeCloseTo(space(plain), 3);
        // The row starts where it started, its letters a space further
        // along, each as far from the next as it was.
        expect(stopAt(spaced, second).at).toBeCloseTo(stopAt(plain, second).at, 3);
        for (let k = 0; k <= b.length; k++) expect(stopAt(spaced, second + 1 + k).at).toBeCloseTo(stopAt(plain, second + k).at + width, 3);
        // The row before the break stands where it stood.
        for (let k = 2; k <= 2 + a.length; k++) expect(stopAt(spaced, k).at).toBeCloseTo(stopAt(plain, k).at, 3);
        // The point after the space reads back as its offset, and the
        // space is a piece of a range.
        const stop = stopAt(spaced, second + 1);
        expect(caretAt(spaced, stop.caret.pageIndex, stop.x, stop.y)?.offset).toBe(second + 1);
        expect(rangeRects(spaced, { start: second, end: second + 1 })).toHaveLength(1);
        expectCaretsInOrder(spaced, 2, head.length + 1, 1);
      });

      it(`${setting.name}, ${span}: where the title begins it has a stop of its own and moves the row by its width`, () => {
        const plain = build(`${head}\n\nText.`, config);
        const spaced = build(`#  ${head.slice(2)}\n\nText.`, config);
        expect(titleOf(spaced).sourceText).toBe(` ${a}\n${b}`);
        expect(titleOf(spaced).lines.map((l) => l.text)).toEqual([` ${a}`, b]);
        const before = caretRect(spaced, 2)!;
        const after = caretRect(spaced, 3)!;
        expect([after.from.x, after.from.y]).not.toEqual([before.from.x, before.from.y]);
        expect(stopAt(spaced, 3).line).toBe(stopAt(spaced, 2).line);
        const width = apart(spaced, 2, 3);
        expect(width).toBeCloseTo(space(plain), 3);
        expect(stopAt(spaced, 2).at).toBeCloseTo(stopAt(plain, 2).at, 3);
        for (let k = 0; k <= a.length; k++) expect(stopAt(spaced, 3 + k).at).toBeCloseTo(stopAt(plain, 2 + k).at + width, 3);
        // The row after the break is where it was.
        for (let k = 0; k <= b.length; k++) expect(stopAt(spaced, second + 1 + k).at).toBeCloseTo(stopAt(plain, second + k).at, 3);
        expectCaretsInOrder(spaced, 2, head.length + 1, 1);
      });
    }

    it(`${setting.name}: three of them are three stops, each as wide`, () => {
      const config = designed(setting.config);
      // The first space after the marker, and after the break, is its own.
      for (const markdown of [`#    ${a} \\\\ ${b}\n\nText.`, `# ${a} \\\\    ${b}\n\nText.`]) {
        const doc = build(markdown, config);
        const at = markdown.indexOf('   ') + 1;
        const stops = [0, 1, 2, 3].map((k) => stopAt(doc, at + k));
        expect(new Set(stops.map((s) => s.line)).size).toBe(1);
        const one = stops[1]!.at - stops[0]!.at;
        expect(one).toBeGreaterThan(1);
        expect(stops[2]!.at - stops[1]!.at).toBeCloseTo(one, 3);
        expect(stops[3]!.at - stops[2]!.at).toBeCloseTo(one, 3);
      }
    });

    it(`${setting.name}: the rows are the ones the same title has set as plain text`, () => {
      const plainRows = { ...setting.config, cjk: { composeDesignText: false } } as PostextConfig;
      for (const markdown of [`#  ${a} \\\\  ${b}\n\nText.`, `#   ${a} \\\\ ${b}\n\nText.`]) {
        const composed = rows(build(markdown, designed(setting.config)));
        const set = rows(build(markdown, designed(plainRows)));
        expect(composed.map(([text]) => text)).toEqual(set.map(([text]) => text));
        composed.forEach(([, width], i) => expect(width).toBeCloseTo(set[i]![1] as number, 6));
      }
    });

    it(`${setting.name}: without the option the title is set as with no space typed`, () => {
      const config = designed(setting.config);
      const lines = (markdown: string, editing: boolean) => titleOf(build(markdown, config, editing)).lines;
      const print = lines(`${head}\n\nText.`, false);
      expect(print.map((l) => l.text)).toEqual([a, b]);
      expect(lines(`#  ${a} \\\\  ${b}\n\nText.`, false)).toEqual(print);
      // And a title with none is painted as without the option.
      expect(lines(`${head}\n\nText.`, true)).toEqual(print);
    });
  }

  const { a, b } = VERTICAL;

  it('a row that wraps keeps them on its first line', () => {
    const narrow: DesignElement = { ...TITLE, placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: pt(40) } } } as DesignElement;
    const doc = build(`#  ${a}${b}\n\nText.`, designed(horizontal(VERTICAL.config), narrow));
    const lines = titleOf(doc).lines.map((l) => l.text);
    expect(lines.length).toBeGreaterThan(1);
    expect(lines[0]!.startsWith(' ')).toBe(true);
    expect(lines.join('')).toBe(` ${a}${b}`);
    expect(apart(doc, 2, 3)).toBeGreaterThan(1);
    expectCaretsInOrder(doc, 2, 3 + a.length + b.length, 1);
  });

  it('a justified row keeps them too', () => {
    const justified: DesignElement = { ...TITLE, align: 'justify', overflow: 'wrap' } as DesignElement;
    const doc = build(`#  ${a} \\\\  ${b}\n\nText.`, designed(horizontal(VERTICAL.config), justified));
    expect(titleOf(doc).lines.map((l) => l.text)).toEqual([` ${a}`, ` ${b}`]);
    expect(apart(doc, 2, 3)).toBeGreaterThan(1);
  });

  it('a title with bold in it keeps them in an element that reads its marks', () => {
    const marks: DesignElement = { ...TITLE, inlineMarks: true } as DesignElement;
    const config = { ...designed(horizontal(VERTICAL.config), marks), headings: { ...designed(VERTICAL.config, marks).headings, inlineMarks: true } } as PostextConfig;
    const markdown = `#  **${a}** \\\\  ${b}\n\nText.`;
    const doc = build(markdown, config);
    expect(titleOf(doc).lines.map((l) => l.text)).toEqual([` ${a}`, ` ${b}`]);
  });

  it('the spaces a template writes before the title are the composer\'s to drop, with the option and without it', () => {
    const led: DesignElement = { ...TITLE, content: ' {titleText}' } as DesignElement;
    const config = designed(horizontal(VERTICAL.config), led);
    const lines = (markdown: string, editing: boolean) => titleOf(build(markdown, config, editing)).lines;
    const print = lines(`# ${a} \\\\ ${b}\n\nText.`, false);
    expect(print.map((l) => l.text)).toEqual([a, b]);
    expect(lines(`# ${a} \\\\ ${b}\n\nText.`, true)).toEqual(print);
    // One typed after it is the title's, and set.
    expect(lines(`#  ${a} \\\\ ${b}\n\nText.`, true).map((l) => l.text)).toEqual([` ${a}`, b]);
  });

  it('a title on the row of a number keeps its place in the row', () => {
    const numbered: DesignElement = { ...TITLE, content: '第一回{titleText}' } as DesignElement;
    const config = designed(horizontal(VERTICAL.config), numbered);
    const lines = (editing: boolean) => titleOf(build(`#  ${a}\n\nText.`, config, editing)).lines.map((l) => l.text);
    expect(lines(false)).toEqual([`第一回${a}`]);
    expect(lines(true)).toEqual([`第一回 ${a}`]);
  });
});
