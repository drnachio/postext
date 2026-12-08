// #1875: a poem that ends in an empty line (`\`, #1868) ends at its
// closing fence, as any other poem does. Its last stanza's range runs to
// the end of the `:::` line; where its text ends, the empty line's
// backslash, is `breakEnd`. Every offset of the empty last line gives its
// caret, in the editing layout and in print.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { parseMarkdown } from '../../parse/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import type { ContentBlock } from '../../parse/index.js';
import type { PostextConfig, VDTDocument, VDTLine } from '../../index.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    let w = 0;
    for (const c of s) w += c === ' ' ? 4 : 7;
    return { width: w };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (extra: PostextConfig = {}): PostextConfig => ({
  page: { dpi: 72, width: pt(400), height: pt(600), margins: { top: pt(20), bottom: pt(20), left: pt(40), right: pt(40) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  headings: { balancing: { enabled: false } },
  ...extra,
  bodyText: { fontSize: pt(20), lineHeight: { value: 1.5, unit: 'em' }, firstLineIndent: pt(0), hyphenation: { enabled: false } },
});
const HORIZONTAL = config();
const VERTICAL = config({ locale: 'ja', layout: { layoutType: 'single', writingMode: 'vertical-rl' } });

const parse = (markdown: string, editing: boolean): ContentBlock[] => parseMarkdown(markdown, editing ? { editing: true } : {});
const stanzas = (markdown: string, editing: boolean): ContentBlock[] => parse(markdown, editing).filter((b) => b.verse?.stanza);
const build = (markdown: string, editing: boolean, cfg = HORIZONTAL): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, cfg, createMeasurementCache());
const verseLines = (doc: VDTDocument): VDTLine[] => doc.blocks.flatMap((b) => b.lines.filter((l) => l.verseLine));

/** The end of the line `at` is on. */
const lineEnd = (md: string, at: number): number => {
  const i = md.indexOf('\n', at);
  return i < 0 ? md.length : i;
};
/** The end of the poem's closing fence: the first `:::` line after its
 *  opening one. */
const fenceEnd = (md: string, open = md.indexOf(':::verse')): number => lineEnd(md, md.indexOf('\n:::', open) + 1);
/** The offsets of the backslashes of `md`'s empty lines. */
const emptyAt = (md: string): number[] => {
  const out: number[] = [];
  let offset = 0;
  for (const line of md.split('\n')) {
    if (line.trim() === '\\') out.push(offset + line.indexOf('\\'));
    offset += line.length + 1;
  }
  return out;
};

/** The issue's poem: its last stanza ends in an empty line. */
const ONE = [':::verse', 'The hour', 'And grace', '', 'Second stanza', '\\', ':::'].join('\n');
/** The same poem with two empty lines at its end. */
const TWO = [':::verse', 'The hour', 'And grace', '', 'Second stanza', '\\', '\\', ':::', '', 'After.'].join('\n');
/** A last stanza of an empty line alone. */
const ALONE = [':::verse', 'The hour', 'And grace', '', '\\', ':::', '', 'After.'].join('\n');
/** A poem that ends in an empty line, in a box with its own fence. */
const BOXED = [':::callout', 'In a box.', '', ':::verse', 'The hour', 'And grace', '', 'Second stanza', '\\', ':::', ':::', '', 'After.'].join('\n');
/** The poem without its empty line. */
const PLAIN = [':::verse', 'The hour', 'And grace', '', 'Second stanza', ':::'].join('\n');
/** The empty line in the middle of its stanza. */
const MIDDLE = [':::verse', 'The hour', 'And grace', '', '\\', 'Second stanza', ':::'].join('\n');

const POEMS = { one: ONE, two: TWO, alone: ALONE, boxed: BOXED } as const;

describe('where a poem that ends in an empty line ends (#1875)', () => {
  for (const editing of [false, true]) {
    describe(editing ? 'with the editing layout' : 'in print', () => {
      it('ends the issue\'s poem at its closing fence, as one that does not end so', () => {
        const last = stanzas(ONE, editing).at(-1)!;
        expect(last.sourceStart).toBe(29);
        expect(last.sourceEnd).toBe(48);
        expect(last.breakEnd).toBe(43);
        // As the poem without it, and with it in the middle of a stanza.
        expect(stanzas(PLAIN, editing).at(-1)!.sourceEnd).toBe(fenceEnd(PLAIN));
        expect(stanzas(MIDDLE, editing).at(-1)!.sourceEnd).toBe(fenceEnd(MIDDLE));
      });

      for (const [name, md] of Object.entries(POEMS)) {
        it(`ends the last stanza at the fence: ${name}`, () => {
          const all = stanzas(md, editing);
          const last = all.at(-1)!;
          const at = emptyAt(md);
          expect(last.verse!.stanza!.last).toBe(true);
          expect(last.verse!.stanza!.lines.at(-1)!.empty).toBe(true);
          expect(last.sourceEnd).toBe(fenceEnd(md));
          // Its text ends at the last empty line's backslash.
          expect(last.breakEnd).toBe(at.at(-1));
          // Every offset of the poem, from its fence to its closing one,
          // belongs to a stanza or lies between two.
          expect(all[0]!.sourceStart).toBe(md.indexOf(':::verse'));
          for (let k = 1; k < all.length; k++) expect(all[k]!.sourceStart).toBeGreaterThan(all[k - 1]!.sourceEnd);
        });
      }

      it('keeps the box\'s own fence for the box', () => {
        const blocks = parse(BOXED, editing);
        const end = blocks.find((b) => b.type === 'containerEnd')!;
        const last = stanzas(BOXED, editing).at(-1)!;
        expect(blocks.find((b) => b.type === 'containerStart')!.containerName).toBe('callout');
        expect(last.sourceEnd).toBe(fenceEnd(BOXED));
        expect(end.sourceStart).toBeGreaterThan(last.sourceEnd);
        expect(BOXED.slice(end.sourceStart, end.sourceEnd).trim()).toBe(':::');
        expect(blocks.at(-1)!.text).toBe('After.');
      });

      it('ends a stanza before the last at its last line\'s end, past its backslash', () => {
        const md = [':::verse', 'One', '\\', '', 'Two', ':::'].join('\n');
        const [first] = stanzas(md, editing);
        expect(first!.sourceEnd).toBe(lineEnd(md, md.indexOf('\\')));
        expect(first!.breakEnd).toBe(md.indexOf('\\'));
      });

      it('leaves a stanza whose last line ends in text as it was', () => {
        for (const b of [...stanzas(PLAIN, editing), ...stanzas(MIDDLE, editing)]) expect(b.breakEnd).toBeUndefined();
      });
    });
  }
});

describe('the caret on an empty last line (#1875)', () => {
  for (const [dir, cfg] of [['horizontal', HORIZONTAL], ['vertical', VERTICAL]] as const) {
    for (const editing of [false, true]) {
      for (const [name, md] of Object.entries(POEMS)) {
        it(`${dir}, ${editing ? 'editing' : 'print'}: ${name}`, () => {
          const doc = build(md, editing, cfg);
          const lines = verseLines(doc);
          const empties = lines.filter((l) => l.verseLine!.empty);
          const at = emptyAt(md);
          expect(empties).toHaveLength(at.length);
          // The last stanza's block runs to the fence.
          const block = doc.blocks.find((b) => b.lines.includes(empties.at(-1)!))!;
          expect(block.sourceEnd).toBe(fenceEnd(md));
          at.forEach((offset, k) => {
            const line = empties[k]!;
            expect(line.sourceStart).toBe(offset);
            // The last runs on to the fence, as a last line of text does.
            expect(line.sourceEnd).toBe(k === at.length - 1 ? fenceEnd(md) : offset);
            const caret = caretRect(doc, offset)!;
            expect(caret, `empty line ${k}`).not.toBeNull();
            const hit = caretAt(doc, caret.pageIndex, (caret.from.x + caret.to.x) / 2, (caret.from.y + caret.to.y) / 2);
            expect(hit?.offset, `empty line ${k}`).toBe(offset);
          });
          // Up to the end of the closing fence, the caret stands on the
          // empty last line, as it stands at the end of a last line of text.
          const last = caretRect(doc, at.at(-1)!)!;
          for (let o = at.at(-1)!; o <= fenceEnd(md); o++) expect(caretRect(doc, o), `offset ${o}`).toEqual(last);
          const plain = build(PLAIN, editing, cfg);
          const textEnd = caretRect(plain, PLAIN.indexOf('Second stanza') + 'Second stanza'.length)!;
          for (let o = PLAIN.indexOf('Second stanza') + 'Second stanza'.length; o <= fenceEnd(PLAIN); o++) expect(caretRect(plain, o)).toEqual(textEnd);
        });
      }
    }
  }
});

describe('an empty last line laid out ahead (#1875)', () => {
  for (const [dir, cfg] of [['horizontal', HORIZONTAL], ['vertical', VERTICAL]] as const) {
    it(`gives what the build gives, places included, ${dir}`, () => {
      let markdown = 'Before.\n\n:::verse\nOne line\nTwo lines\n:::\n\nAfter.\n';
      let doc = build(markdown, true, cfg);
      const ahead = createLayoutAhead({ content: { editing: true }, config: cfg, budget: 1e6 });
      const end = markdown.indexOf('Two lines') + 'Two lines'.length;
      // Enter at the end of the poem's last line, a letter typed on the
      // empty last line it leaves and taken back, a second empty line, and
      // the joins.
      const keys = [
        { start: end, end, text: '\n\\' },
        { start: end + 1, end: end + 1, text: 'x' },
        { start: end + 1, end: end + 2, text: '' },
        { start: end + 2, end: end + 2, text: '\n\\' },
        { start: end + 2, end: end + 4, text: '' },
        { start: end, end: end + 2, text: '' },
      ];
      for (const key of keys) {
        ahead.edit(doc, markdown, { start: key.start, end: key.start, text: '' });
        const result = ahead.edit(doc, markdown, key);
        const after = markdown.slice(0, key.start) + key.text + markdown.slice(key.end);
        const built = build(after, true, cfg);
        const last = stanzas(after, true).at(-1)!;
        expect(last.sourceEnd, `key ${JSON.stringify(key)}`).toBe(fenceEnd(after));
        if (result.document) {
          expect(result.markdown).toBe(after);
          expect(JSON.stringify(result.document.pages), `key ${JSON.stringify(key)}`).toBe(JSON.stringify(built.pages));
          const places = (d: VDTDocument) => d.blocks.map((b) => [b.sourceStart, b.sourceEnd, b.lines.map((l) => [l.sourceStart, l.sourceEnd])]);
          expect(places(result.document), `key ${JSON.stringify(key)}`).toEqual(places(built));
          doc = result.document;
        } else {
          doc = built;
        }
        markdown = after;
      }
      expect(markdown).toBe('Before.\n\n:::verse\nOne line\nTwo lines\n:::\n\nAfter.\n');
    });
  }
});
