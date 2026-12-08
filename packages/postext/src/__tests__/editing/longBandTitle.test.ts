import { describe, expect, it } from 'vitest';
import type { DesignElement, PostextConfig, Resource } from '../../types.js';
import type { VDTDesignTextBlock, VDTDocument } from '../../vdt.js';
import { bandTitleBlocks, mirrorsSource } from '../../geometry/bandTitle.js';
import { caretRect, type CaretLine } from '../../geometry/rangeGeometry.js';
import { moveCaret } from '../../geometry/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, VERTICAL, build, expectCaretsInOrder, type Setting } from './kit.js';

// #1864: Backspace at the start of a chapter's first paragraph joins the
// paragraph to the title, which an opener band paints. However long the
// title gets, under the editing option the band sets every line of it and
// every offset of it has a caret on its line: at its first letter, at the
// join and at its end. A reference in the joined words prints a label of
// several characters for one of the heading's map ("Figure 1"): the title
// kept its lines and lost its map, so that every caret stood on the band's
// edge, as tall as the band. A title element whose `overflow` cuts the
// title to one line in print sets the whole of it while editing, the band
// growing with it; print cuts it as before and reports the cut.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });

const titleElement = (overflow?: 'ellipsis-end' | 'clip'): DesignElement => ({
  kind: 'text', id: 'title', content: '{titleText}', fontSize: pt(18), lineHeight: 1.2, align: 'left',
  placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(12) }, size: { width: 'fill' } },
  ...(overflow ? { overflow } : {}),
});
const LEAD: DesignElement = {
  kind: 'text', id: 'lead', content: '{attr.lead}', fontSize: pt(9), lineHeight: 1.2, align: 'left',
  placement: { anchor: { to: '#title', edge: 'below' }, offset: { y: pt(6) }, size: { width: 'fill' } },
};

/** `setting` with chapters opened by a band that paints the title and the
 *  lead, the title cut by `overflow` in print. */
const banded = (setting: Setting, overflow?: 'ellipsis-end' | 'clip'): PostextConfig => ({
  ...setting.config,
  headings: {
    balancing: { enabled: false },
    levels: [{ level: 1, span: 'page', breakBefore: { enabled: true, parity: 'any' }, advancedDesign: { enabled: true, slot: { elements: [titleElement(overflow), LEAD] } } }],
  },
} as PostextConfig);

const FIGURE: Resource = {
  id: 'fig', typeId: 'figure', kind: 'bitmap', caption: 'A frame of brood.', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'fig.png', format: 'png', width: 400, height: 200 },
};

/** The first paragraph of a chapter, `words` long, with a reference to the
 *  figure a third of the way in. */
function paragraph(setting: Setting, words: number): string {
  const pool = setting.long.split(' ');
  const out = Array.from({ length: words }, (_, i) => pool[i % pool.length]!);
  out.splice(Math.floor(words / 3), 0, ':ref{id="fig"}');
  return out.join(' ');
}

interface Joined {
  markdown: string;
  /** Where the title's first letter, the join and the title's end are. */
  first: number;
  join: number;
  end: number;
}

/** A chapter whose first paragraph Backspace joined to its title. */
function joined(setting: Setting, words: number): Joined {
  const title = setting.a;
  const para = paragraph(setting, words);
  const markdown = `# ${title}${para} {lead="A lead"}\n\n${setting.b}\n\n::resource{id="fig"}\n`;
  return { markdown, first: 2, join: 2 + title.length, end: 2 + title.length + para.length };
}

const titleOf = (doc: VDTDocument): VDTDesignTextBlock => {
  const title = bandTitleBlocks(doc, 0).find(mirrorsSource);
  expect(title, 'a band title with a map').toBeDefined();
  return title!;
};

/** How long a caret is: a line's height, never the band's. */
const length = (c: CaretLine): number => Math.hypot(c.to.x - c.from.x, c.to.y - c.from.y);

const SETTINGS: Setting[] = [{ ...JUSTIFIED, name: 'horizontal' }, { ...VERTICAL, name: 'vertical' }];

describe('a title too long for its opener band, under the editing option (#1864)', () => {
  for (const setting of SETTINGS) {
    for (const words of [60, 300]) {
      for (const overflow of [undefined, 'ellipsis-end'] as const) {
        const name = `${setting.name}, ${words} words${overflow ? `, ${overflow} in print` : ''}`;
        const text = joined(setting, words);
        const config = banded(setting, overflow);

        it(`${name}: the band sets every line of it, with its map`, () => {
          const doc = build(text.markdown, config, true, [FIGURE]);
          const title = titleOf(doc);
          expect(title.sourceStart).toBe(text.first);
          expect(title.sourceMap).toHaveLength(title.sourceText!.length);
          // Every character the title prints is on a line: nothing is cut.
          expect(title.lines.map((l) => l.text).join('').replace(/\s/g, '')).toBe(title.sourceText!.replace(/\s/g, ''));
          expect(title.lines.length).toBeGreaterThan(1);
          // What print cuts is still flagged, on the whole title.
          if (overflow) expect(title.truncated?.mode).toBe(overflow);
          else expect(title.truncated).toBeUndefined();
          // The band grows with the title while the page holds it: its
          // lines stand in it. A title taller than the page runs on past
          // the page's foot, as a heading taller than its page does in
          // print, every line set.
          const band = doc.pages[0]!.openerBand!.bbox;
          const area = doc.pages[0]!.contentArea;
          const lines = title.bbox;
          expect(lines.x).toBeGreaterThanOrEqual(band.x - 1e-6);
          expect(lines.x + lines.width).toBeLessThanOrEqual(band.x + band.width + 1e-6);
          expect(lines.y).toBeGreaterThanOrEqual(band.y - 1e-6);
          if (lines.y + lines.height <= area.y + area.height) expect(lines.y + lines.height).toBeLessThanOrEqual(band.y + band.height + 1e-6);
          else expect(band.y + band.height).toBeGreaterThan(area.y + area.height);
          if (setting.name === 'horizontal' && words === 60) expect(lines.y + lines.height).toBeLessThanOrEqual(area.y + area.height);
        });

        it(`${name}: carets at its first letter, at the join and at its end stand on its lines`, () => {
          const doc = build(text.markdown, config, true, [FIGURE]);
          const title = titleOf(doc);
          const band = doc.pages[0]!.openerBand!.bbox;
          // A line's height: the distance between two baselines.
          const pitch = Math.abs(title.lines[1]!.baselineY - title.lines[0]!.baselineY);
          for (const offset of [text.first, text.join, text.end]) {
            const caret = caretRect(doc, offset);
            expect(caret, `caret at ${offset}`).not.toBeNull();
            expect(caret!.blockId).toBe('band0');
            expect(length(caret!), `caret at ${offset}`).toBeCloseTo(pitch, 3);
            expect(length(caret!)).toBeLessThan(Math.max(band.width, band.height) / 4);
          }
          // The first letter starts the first line, the end closes the last.
          const first = caretRect(doc, text.first)!;
          const end = caretRect(doc, text.end)!;
          expect(first).not.toEqual(end);
          expect(title.lines.length).toBeGreaterThan(1);
        });

        it(`${name}: every offset of it has a caret, in order on its line`, () => {
          const doc = build(text.markdown, config, true, [FIGURE]);
          expectCaretsInOrder(doc, text.first, text.end, setting.sign);
        });
      }
    }
  }
});

describe('a title cut to one line in print (#1864)', () => {
  for (const setting of SETTINGS) {
    it(`${setting.name}: print cuts it and reports the cut, editing sets it whole and still reports it`, () => {
      const text = joined(setting, 60);
      const config = banded(setting, 'ellipsis-end');
      const cut = (doc: VDTDocument) => (doc.contentWarnings ?? []).filter((w) => w.kind === 'designTextTruncated' && w.elementId === 'title');
      const printed = build(text.markdown, config, false, [FIGURE]);
      const printedTitle = bandTitleBlocks(printed, 0).find((b) => b.elementId === 'title')!;
      expect(printedTitle.lines).toHaveLength(1);
      expect(printedTitle.lines[0]!.text.endsWith('…')).toBe(true);
      expect(cut(printed)).toHaveLength(1);
      const editing = build(text.markdown, config, true, [FIGURE]);
      expect(titleOf(editing).lines.length).toBeGreaterThan(1);
      expect(cut(editing)).toHaveLength(1);
      expect(cut(editing)[0]).toEqual(cut(printed)[0]);
    });
  }
});

describe('the caret walks a reference\'s label in a band title as one step (#1864)', () => {
  it('stands before the label and after it, never among its characters, as in the text', () => {
    const setting = { ...JUSTIFIED, name: 'horizontal' };
    const config = banded(setting);
    const words = 'as :ref{id="fig"} shows';
    const markdown = `# ${setting.a} ${words} {lead="A lead"}\n\n${setting.b} ${words}.\n\n::resource{id="fig"}\n`;
    const doc = build(markdown, config, true, [FIGURE]);
    expect(titleOf(doc).sourceText).toMatch(/as .+ shows$/);
    // In the title and in the paragraph, the same steps over the label.
    for (const from of [markdown.indexOf(':ref'), markdown.lastIndexOf(':ref')]) {
      const after = markdown.indexOf(' shows', from);
      const next = moveCaret(doc, markdown, { offset: from }, 'next');
      expect(next.offset).toBeGreaterThan(from);
      expect(next.offset).toBeLessThanOrEqual(after);
      // Drawn after the label, where the space after it begins.
      expect(caretRect(doc, next.offset, { affinity: next.affinity })).toEqual(caretRect(doc, after, { affinity: 'downstream' }));
      expect(moveCaret(doc, markdown, { offset: after }, 'previous').offset).toBe(from);
      // Every offset inside the reference's markup has the caret of one of
      // its two places.
      for (let offset = from + 1; offset < after; offset++) {
        expect([caretRect(doc, from), caretRect(doc, after)]).toContainEqual(caretRect(doc, offset));
      }
    }
    const inTitle = markdown.indexOf(':ref');
    const inText = markdown.lastIndexOf(':ref');
    expect(moveCaret(doc, markdown, { offset: inTitle }, 'next').offset - inTitle).toBe(moveCaret(doc, markdown, { offset: inText }, 'next').offset - inText);
  });
});

describe('the keys that make and unmake a long title, laid out ahead (#1864)', () => {
  for (const setting of SETTINGS) {
    it(`${setting.name}: the join, and Enter at the join, agree with the build`, () => {
      const config = banded(setting, 'ellipsis-end');
      const title = setting.a;
      const para = paragraph(setting, 60);
      const attrs = ' {lead="A lead"}';
      const tail = `\n\n${setting.b}\n\n::resource{id="fig"}\n`;
      const apart = `# ${title}${attrs}\n\n${para}${tail}`;
      const together = `# ${title}${para}${attrs}${tail}`;
      const at = 2 + title.length;
      const ahead = createLayoutAhead({ content: { resources: [FIGURE], editing: true }, config, budget: 1e6 });
      const keys: Array<[string, string, { start: number; end: number; text: string }]> = [
        // Backspace at the start of the paragraph: its words go up to the
        // title, the heading's attributes stay at the line's end.
        [apart, together, { start: at, end: apart.length - tail.length, text: para + attrs }],
        // Enter at the join takes them down again.
        [together, apart, { start: at, end: at + para.length + attrs.length, text: `${attrs}\n\n${para}` }],
        // Enter typed at the join as it is: the line feeds alone.
        [together, `${together.slice(0, at)}\n\n${together.slice(at)}`, { start: at, end: at, text: '\n\n' }],
      ];
      for (const [before, after, edit] of keys) {
        const doc = build(before, config, true, [FIGURE]);
        // Idle after the layout before: the caret's place readied, as the
        // page editor readies it.
        ahead.edit(doc, before, { start: edit.start, end: edit.start, text: '' });
        const next = ahead.edit(doc, before, edit);
        expect(next.document, `refused: ${next.refused}`).toBeDefined();
        expect(next.markdown).toBe(after);
        // The pages and the blocks the worker's build sets (its warnings
        // are the worker's to give).
        const built = build(after, config, true, [FIGURE]);
        expect(JSON.stringify(next.document!.pages)).toBe(JSON.stringify(built.pages));
        expect(JSON.stringify(next.document!.blocks)).toBe(JSON.stringify(built.blocks));
      }
      // The caret after the join stands on the band's line.
      const joined = build(together, config, true, [FIGURE]);
      expect(caretRect(joined, at)?.blockId).toBe('band0');
      expect(length(caretRect(joined, at)!)).toBeLessThan(Math.max(joined.pages[0]!.openerBand!.bbox.width, joined.pages[0]!.openerBand!.bbox.height) / 2);
    });
  }
});
