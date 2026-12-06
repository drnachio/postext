import { describe, expect, it } from 'vitest';
import type { DesignElement, PostextConfig } from '../../types.js';
import type { VDTDesignTextBlock, VDTDocument } from '../../vdt.js';
import { bandTitleBlocks, mirrorsSource } from '../../geometry/bandTitle.js';
import { caretRect } from '../../geometry/rangeGeometry.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, VERTICAL, build, expectCaretsInOrder, stopAt, type Setting } from './kit.js';

// #1834: a justified design text, and one with a paragraph indent, cut
// their rows in one piece of code, which starts a row at its first
// character. With the editing option a row set as plain text (a Latin
// title, a Chinese one with `cjk.composeDesignText: false`) keeps the
// spaces typed where it begins (#1805, #1809), as it does in a design text
// aligned to a side: each as wide as a space, never stretched. Under a
// dropped capital they stay out.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });

/** The title's text element, aligned to a side. */
const TITLE: DesignElement = {
  kind: 'text', id: 't', content: '{titleText}', fontSize: pt(16), align: 'left', overflow: 'wrap',
  placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: 'fill' } },
};
const JUSTIFY: DesignElement = { ...TITLE, align: 'justify' } as DesignElement;
const INDENT: DesignElement = { ...TITLE, paragraphIndent: pt(12) } as DesignElement;

const designed = (config: PostextConfig, element: DesignElement): PostextConfig => ({
  ...config,
  headings: {
    balancing: { enabled: false },
    levels: [{ level: 1, advancedDesign: { enabled: true, slot: { elements: [element] } } }],
  },
} as PostextConfig);

const horizontal = (config: PostextConfig): PostextConfig => ({ ...config, layout: { columns: 1 } } as PostextConfig);
const plainRows = (config: PostextConfig): PostextConfig => ({ ...config, cjk: { composeDesignText: false } } as PostextConfig);

// The rows set as plain text.
const SETTINGS: Setting[] = [
  { ...JUSTIFIED, name: 'Latin' },
  { ...VERTICAL, name: 'Chinese, horizontal, plain rows', config: plainRows(horizontal(VERTICAL.config)) },
  { ...VERTICAL, name: 'Chinese, vertical, plain rows', config: plainRows(VERTICAL.config) },
];

/** The text of the page that mirrors the title. */
function titleOf(doc: VDTDocument): VDTDesignTextBlock {
  for (let p = 0; p < doc.pages.length; p++) {
    const title = bandTitleBlocks(doc, p).find(mirrorsSource);
    if (title) return title;
  }
  throw new Error('no title on the pages');
}

/** How far apart two stops of a page are, along their line. */
const apart = (doc: VDTDocument, from: number, to: number): number => stopAt(doc, to).at - stopAt(doc, from).at;

describe('a space typed where a row of a title begins, in a justified design text or one with a paragraph indent', () => {
  for (const setting of SETTINGS) {
    const { a, b } = setting;
    const head = `# ${a} \\\\ ${b}`;
    // Where the second row of the title begins in the source.
    const second = head.length - b.length;
    const afterBreak = `${head.slice(0, second)} ${b}\n\nText.`;
    const atStart = `#  ${head.slice(2)}\n\nText.`;

    for (const [name, element] of [['justified', JUSTIFY], ['with a paragraph indent', INDENT]] as const) {
      const config = designed(setting.config, element);
      const aligned = designed(setting.config, TITLE);

      it(`${setting.name}, ${name}: after a forced break it has a stop of its own and moves the row by its width`, () => {
        const plain = build(`${head}\n\nText.`, config);
        const spaced = build(afterBreak, config);
        expect(titleOf(spaced).sourceText).toBe(`${a}\n ${b}`);
        expect(titleOf(spaced).lines.map((l) => l.text)).toEqual([a, ` ${b}`]);
        const before = caretRect(spaced, second)!;
        const after = caretRect(spaced, second + 1)!;
        expect([after.from.x, after.from.y]).not.toEqual([before.from.x, before.from.y]);
        expect(stopAt(spaced, second + 1).line).toBe(stopAt(spaced, second).line);
        // As wide as in a design text aligned to a side.
        const width = apart(spaced, second, second + 1);
        expect(width).toBeGreaterThan(1);
        expect(width).toBeCloseTo(apart(build(afterBreak, aligned), second, second + 1), 3);
        // The row starts where it started (after its indent), its letters
        // a space further along; the row before the break stands.
        expect(stopAt(spaced, second).at).toBeCloseTo(stopAt(plain, second).at, 3);
        for (let k = 0; k <= b.length; k++) expect(stopAt(spaced, second + 1 + k).at).toBeCloseTo(stopAt(plain, second + k).at + width, 3);
        for (let k = 2; k <= 2 + a.length; k++) expect(stopAt(spaced, k).at).toBeCloseTo(stopAt(plain, k).at, 3);
        expectCaretsInOrder(spaced, 2, head.length + 1, 1);
      });

      it(`${setting.name}, ${name}: where the title begins it has a stop of its own and moves the row by its width`, () => {
        const plain = build(`${head}\n\nText.`, config);
        const spaced = build(atStart, config);
        expect(titleOf(spaced).sourceText).toBe(` ${a}\n${b}`);
        expect(titleOf(spaced).lines.map((l) => l.text)).toEqual([` ${a}`, b]);
        const before = caretRect(spaced, 2)!;
        const after = caretRect(spaced, 3)!;
        expect([after.from.x, after.from.y]).not.toEqual([before.from.x, before.from.y]);
        expect(stopAt(spaced, 3).line).toBe(stopAt(spaced, 2).line);
        const width = apart(spaced, 2, 3);
        expect(width).toBeGreaterThan(1);
        expect(width).toBeCloseTo(apart(build(atStart, aligned), 2, 3), 3);
        expect(stopAt(spaced, 2).at).toBeCloseTo(stopAt(plain, 2).at, 3);
        for (let k = 0; k <= a.length; k++) expect(stopAt(spaced, 3 + k).at).toBeCloseTo(stopAt(plain, 2 + k).at + width, 3);
        for (let k = 0; k <= b.length; k++) expect(stopAt(spaced, second + 1 + k).at).toBeCloseTo(stopAt(plain, second + k).at, 3);
        expectCaretsInOrder(spaced, 2, head.length + 1, 1);
      });

      it(`${setting.name}, ${name}: without the option the title is set as with no space typed`, () => {
        const lines = (markdown: string, editing: boolean) => titleOf(build(markdown, config, editing)).lines;
        const print = lines(`${head}\n\nText.`, false);
        expect(print.map((l) => l.text)).toEqual([a, b]);
        expect(lines(`#  ${a} \\\\  ${b}\n\nText.`, false)).toEqual(print);
        expect(lines(`${head}\n\nText.`, true)).toEqual(print);
      });
    }
  }

  it('a justified row that wraps stretches its word spaces, not the ones typed where it begins', () => {
    const narrow: DesignElement = { ...JUSTIFY, placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: pt(120) } } } as DesignElement;
    const words = 'One two three four five six seven eight';
    const lines = (markdown: string) => titleOf(build(markdown, designed(JUSTIFIED.config, narrow))).lines;
    const spaced = lines(`#   ${words}\n\nText.`);
    const plain = lines(`# ${words}\n\nText.`);
    expect(spaced.length).toBeGreaterThan(1);
    expect(spaced[0]!.text.startsWith('  O')).toBe(true);
    // The first line fills its room, as the same line does without them.
    expect(spaced[0]!.width).toBeCloseTo(plain[0]!.width, 3);
    // The two typed spaces: a run of their own, a quarter of the size
    // each on the stub, whatever the line's word spaces were stretched by.
    const size = 16 / 72 * 300;
    expect(spaced[0]!.runs![0]).toMatchObject({ text: '  ' });
    expect(spaced[0]!.runs![0]!.width).toBeCloseTo(size / 2, 3);
    expect(spaced[0]!.wordSpacingPx).toBeGreaterThan(0);
  });

  it('a title with bold in it keeps them in a justified element that reads its marks', () => {
    const marks: DesignElement = { ...JUSTIFY, inlineMarks: true } as DesignElement;
    const config = { ...designed(JUSTIFIED.config, marks), headings: { ...designed(JUSTIFIED.config, marks).headings, inlineMarks: true } } as PostextConfig;
    const doc = build('#  **One** \\\\  Two\n\nText.', config);
    expect(titleOf(doc).lines.map((l) => l.text)).toEqual([' One', ' Two']);
  });

  it('under a dropped capital the spaces stay out', () => {
    const capped: DesignElement = { ...TITLE, dropCap: { lines: 2 } } as DesignElement;
    const config = designed(JUSTIFIED.config, capped);
    const words = 'One two three four five six seven eight nine ten eleven twelve';
    const texts = (markdown: string) => bandTitleBlocks(build(markdown, config), 0).map((t) => t.lines.map((l) => l.text));
    expect(texts(`#  ${words}\n\nText.`)).toEqual(texts(`# ${words}\n\nText.`));
  });
});
