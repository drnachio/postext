import { describe, expect, it } from 'vitest';
import type { DesignElement, PostextConfig } from '../../types.js';
import type { VDTDesignTextBlock, VDTDocument } from '../../vdt.js';
import { bandTitleBlocks, mirrorsSource } from '../../geometry/bandTitle.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, VERTICAL, build, expectCaretsInOrder, stopAt, type Setting } from './kit.js';

// #1833: a design reads the title it prints back from the heading's own
// lines, which the page does not show. Where those lines are broken in a
// run of typed spaces the run hangs past the line (`hangingSpaces`), and
// the title read back held one space for it: shorter than the title
// written, so its forced break was not set and no character of it mapped
// to the source. A title with spaces typed where it begins and after its
// forced break is one such, in a column its own lines do not fit.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });

const TITLE: DesignElement = {
  kind: 'text', id: 't', content: '{titleText}', fontSize: pt(16), align: 'left',
  placement: { anchor: { to: 'container', edge: 'top-left' }, size: { width: 'fill' } },
};

const designed = (config: PostextConfig, span: 'page' | 'column'): PostextConfig => ({
  ...config,
  headings: {
    balancing: { enabled: false },
    levels: [{ level: 1, span, advancedDesign: { enabled: true, slot: { elements: [TITLE] } } }],
  },
} as PostextConfig);

const horizontal = (config: PostextConfig): PostextConfig => ({ ...config, layout: { columns: 1 } } as PostextConfig);
const plainRows = (config: PostextConfig): PostextConfig => ({ ...config, cjk: { composeDesignText: false } } as PostextConfig);

const SETTINGS: Setting[] = [
  { ...VERTICAL, name: 'Chinese, horizontal, the composer', config: horizontal(VERTICAL.config) },
  { ...VERTICAL, name: 'Chinese, horizontal, plain rows', config: plainRows(horizontal(VERTICAL.config)) },
  { ...VERTICAL, name: 'Chinese, vertical, the composer' },
  { ...VERTICAL, name: 'Chinese, vertical, plain rows', config: plainRows(VERTICAL.config) },
  { ...JUSTIFIED, name: 'Latin' },
];

/** The text of the page that mirrors the title. */
function titleOf(doc: VDTDocument): VDTDesignTextBlock {
  for (let p = 0; p < doc.pages.length; p++) {
    const title = bandTitleBlocks(doc, p).find(mirrorsSource);
    if (title) return title;
  }
  throw new Error('no title on the pages');
}

/** The lines of the heading itself, which its design reads the title from. */
const ownLines = (doc: VDTDocument) => doc.pages.flatMap((p) => p.columns.flatMap((c) => c.blocks)).find((b) => b.type === 'heading')!.lines;

describe('a title with spaces typed where it begins and after its forced break, painted by a design', () => {
  for (const setting of SETTINGS) {
    const { a, b } = setting;
    // The first space after the marker, and after the break, is its own.
    const head = `#    ${a} \\\\    ${b}`;
    const markdown = `${head}\n\nText.`;
    /** Where the three spaces of each row begin in the source. */
    const first = 2;
    const second = head.length - b.length - 3;

    for (const span of ['column', 'page'] as const) {
      it(`${setting.name}, ${span}: both rows are set with their spaces, and every offset has a place`, () => {
        const doc = build(markdown, designed(setting.config, span));
        const title = titleOf(doc);
        expect(title.lines.map((l) => l.text)).toEqual([`   ${a}`, `   ${b}`]);
        expect(title.sourceText).toBe(`   ${a}\n   ${b}`);
        expectCaretsInOrder(doc, first, head.length, 1);
        // Three stops in each row, each a space from the one before, and
        // the letters after them.
        let one: number | undefined;
        for (const at of [first, second]) {
          const stops = [0, 1, 2, 3].map((k) => stopAt(doc, at + k));
          expect(new Set(stops.map((s) => s.line)).size).toBe(1);
          one ??= stops[1]!.at - stops[0]!.at;
          expect(one).toBeGreaterThan(1);
          for (let k = 1; k < stops.length; k++) expect(stops[k]!.at - stops[k - 1]!.at).toBeCloseTo(one, 3);
        }
        expect(stopAt(doc, second).line).not.toBe(stopAt(doc, first).line);
        // The two rows start at one place along their lines.
        expect(stopAt(doc, second).at).toBeCloseTo(stopAt(doc, first).at, 3);
      });
    }

    it(`${setting.name}: without the option the title is set as with no space typed`, () => {
      const config = designed(setting.config, 'column');
      const lines = (source: string) => titleOf(build(source, config, false)).lines;
      expect(lines(markdown)).toEqual(lines(`# ${a} \\\\ ${b}\n\nText.`));
    });
  }

  it('the case of the issue: the title is read back whole from the heading\'s own lines', () => {
    const doc = build(`#    甄士隱 \\\\    賈雨村\n\nText.`, designed(horizontal(VERTICAL.config), 'column'));
    // Under editing the heading's own lines part at its forced break, as
    // the title's rows do (#1867), each with the spaces typed where it begins.
    const own = ownLines(doc);
    expect(own.map((l) => l.text)).toEqual(['   甄士隱', '   賈雨村']);
    expect(titleOf(doc).sourceText).toBe('   甄士隱\n   賈雨村');
  });

  it('a run of spaces the heading\'s own lines are broken in, with no forced break, stays whole in the title', () => {
    const title = 'One two three four five six seven eight nine ten eleven twelve   thirteen fourteen';
    const doc = build(`# ${title}\n\nText.`, designed(JUSTIFIED.config, 'column'));
    // The heading's lines part at the run; the title holds its three spaces.
    const own = ownLines(doc);
    const at = own.findIndex((l) => l.text === 'twelve');
    expect(at).toBeGreaterThanOrEqual(0);
    expect(own[at]!.hangingSpaces?.count).toBe(2);
    expect(own[at + 1]!.text.startsWith('thirteen')).toBe(true);
    expect(titleOf(doc).sourceText).toBe(title);
    expectCaretsInOrder(doc, 2, 2 + title.length, 1);
  });
});
