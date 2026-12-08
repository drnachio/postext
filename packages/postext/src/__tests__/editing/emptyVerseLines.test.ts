// #1868: an empty line of verse. A single backslash that ends a line of a
// poem set line by line ends it and is not printed; a line that holds only
// that backslash is an empty line of its stanza, with its place (the
// backslash's) and, in the editing layout, a caret. Read alike with and
// without the option; a blank line and a line of spaces end a stanza, as
// ever.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { parseMarkdown } from '../../parse/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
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
// 72 dpi, a 20 pt body on 30 pt leading.
const config = (extra: PostextConfig = {}): PostextConfig => ({
  page: { dpi: 72, width: pt(400), height: pt(600), margins: { top: pt(20), bottom: pt(20), left: pt(40), right: pt(40) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  headings: { balancing: { enabled: false } },
  ...extra,
  bodyText: { fontSize: pt(20), lineHeight: { value: 1.5, unit: 'em' }, firstLineIndent: pt(0), hyphenation: { enabled: false }, ...extra.bodyText },
});
const HORIZONTAL = config();
const VERTICAL = config({ locale: 'ja', layout: { layoutType: 'single', writingMode: 'vertical-rl' } });

const build = (markdown: string, editing: boolean, cfg = HORIZONTAL): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, cfg, createMeasurementCache());
const stanzas = (markdown: string, editing: boolean): ContentBlock[] =>
  parseMarkdown(markdown, editing ? { editing: true } : {}).filter((b) => b.verse?.stanza);
const verseLines = (doc: VDTDocument): VDTLine[] => doc.blocks.flatMap((b) => b.lines.filter((l) => l.verseLine));

/** A poem of two stanzas with an empty line at the start, in the middle
 *  and at the end of them, and a stanza of an empty line alone. */
const POEM = [
  'Before.',
  '',
  ':::verse{align=start}',
  '\\',
  'The hour I first believed',
  '\\',
  'And grace my fears relieved',
  '',
  'Through many dangers',
  '  \\',
  '\\',
  '',
  '\\',
  ':::',
  '',
  'After.',
].join('\n');
/** The same poem without its empty lines. */
const PLAIN = [':::verse{align=start}', 'The hour I first believed', 'And grace my fears relieved', '', 'Through many dangers', ':::'].join('\n');
/** The offsets of the backslashes of `markdown`'s empty lines. */
const emptyAt = (markdown: string): number[] => {
  const out: number[] = [];
  let offset = 0;
  for (const line of markdown.split('\n')) {
    if (line.trim() === '\\') out.push(offset + line.indexOf('\\'));
    offset += line.length + 1;
  }
  return out;
};

describe('the text the parser reads (#1868)', () => {
  for (const editing of [false, true]) {
    describe(editing ? 'with the editing layout' : 'without it', () => {
      it('reads a backslash alone as an empty line of its stanza, at its place', () => {
        const blocks = stanzas(POEM, editing);
        expect(blocks.map((b) => b.text)).toEqual(['\nThe hour I first believed\n\nAnd grace my fears relieved', 'Through many dangers\n\n', '']);
        expect(blocks.map((b) => b.verse!.stanza!.lines.map((l) => (l.empty ? `${l.indent}e` : `${l.indent}`)))).toEqual([['0e', '0', '0e', '0'], ['0', '2e', '0e'], ['0e']]);
        const at = emptyAt(POEM);
        expect(at).toHaveLength(5);
        // The line feed after an empty line maps to its backslash, where
        // its caret stands; a stanza that ends in one has its text end
        // there (`breakEnd`), its range at its last line's end, or at the
        // closing fence's in the last stanza (#1875).
        expect(blocks[0]!.sourceMap[0]).toBe(at[0]);
        expect(blocks[0]!.sourceMap[blocks[0]!.text.indexOf('\n\n') + 1]).toBe(at[1]);
        expect(blocks[1]!.sourceMap[blocks[1]!.text.length - 1]).toBe(at[2]);
        expect(blocks[1]!.breakEnd).toBe(at[3]);
        expect(blocks[1]!.sourceEnd).toBe(at[3]! + 1);
        expect(blocks[2]!.breakEnd).toBe(at[4]);
        expect(blocks[2]!.sourceEnd).toBe(POEM.indexOf('\n\nAfter.'));
        expect(blocks.map((b) => b.editing === true)).toEqual([editing, editing, editing]);
      });

      it('ends a line at a single backslash, which it does not print', () => {
        const md = ':::verse\nOne\\\nTwo  \\\n:::\n';
        const [b] = stanzas(md, editing);
        expect(b!.text).toBe(editing ? 'One\nTwo  ' : 'One\nTwo');
        expect(b!.sourceMap[3]).toBe(md.indexOf('\\'));
        expect(b!.breakEnd).toBe(md.lastIndexOf('\\'));
        expect(b!.sourceEnd).toBe(md.length - 1);
        expect(b!.verse!.stanza!.lines.some((l) => l.empty)).toBe(false);
      });

      it('keeps a stepped empty line, and reads the rest as ever', () => {
        expect(stanzas(':::verse\nOne\n+ \\\n:::\n', editing)[0]!.verse!.stanza!.lines).toEqual([{ indent: 0 }, { indent: 0, stepped: true, empty: true }]);
        // Two backslashes are text; a blank line and a line of spaces end
        // a stanza.
        expect(stanzas(':::verse\nOne\n\\\\\nTwo\n:::\n', editing)[0]!.verse!.stanza!.lines.some((l) => l.empty)).toBe(false);
        expect(stanzas(':::verse\nOne\n\nTwo\n:::\n', editing).map((b) => b.text)).toEqual(['One', 'Two']);
        expect(stanzas(':::verse\nOne\n   \nTwo\n:::\n', editing).map((b) => b.text)).toEqual(['One', 'Two']);
        expect(stanzas(PLAIN, editing).map((b) => b.verse!.stanza!.lines.some((l) => l.empty))).toEqual([false, false]);
      });
    });
  }
});

describe('an empty line of verse laid out (#1868)', () => {
  for (const [name, cfg] of [['horizontal', HORIZONTAL], ['vertical', VERTICAL]] as const) {
    for (const editing of [false, true]) {
      describe(`${name}, ${editing ? 'with' : 'without'} the editing layout`, () => {
        const doc = build(POEM, editing, cfg);
        const lines = verseLines(doc);

        it('sets each as a line of its stanza without text, the other lines as they were', () => {
          expect(lines.map((l) => l.text)).toEqual(['', 'The hour I first believed', '', 'And grace my fears relieved', 'Through many dangers', '', '', '']);
          for (const l of lines.filter((x) => x.text === '')) {
            expect(l.verseLine!.empty).toBe(true);
            expect(l.segments).toEqual([{ kind: 'text', text: '', width: 0, inserted: true }]);
          }
          // The lines of a stanza one leading apart, the empty ones among them.
          for (const b of doc.blocks.filter((x) => x.lines.some((l) => l.verseLine))) {
            b.lines.forEach((l, i) => expect(l.bbox.y - b.lines[0]!.bbox.y).toBeCloseTo(i * 30, 6));
          }
          // The text lines start where they do in the poem without them.
          const plain = verseLines(build(PLAIN, editing, cfg));
          expect(lines.filter((l) => l.text !== '').map((l) => [l.bbox.x, l.bbox.width, l.segments])).toEqual(plain.map((l) => [l.bbox.x, l.bbox.width, l.segments]));
          expect(doc.blocks.filter((b) => b.lines.some((l) => l.verseLine)).map((b) => b.lines.length)).toEqual([4, 3, 1]);
        });

        it('gives each one caret, at its backslash, which a point on the line gives back', () => {
          const empties = lines.filter((l) => l.text === '');
          const carets = new Set<string>();
          emptyAt(POEM).forEach((at, k, all) => {
            const line = empties[k]!;
            expect(line.sourceStart).toBe(at);
            // A stanza's last line runs on to the end of its range: past
            // its backslash, and to the closing fence in the poem's last
            // stanza (#1875).
            expect(line.sourceEnd).toBe(k === all.length - 1 ? POEM.indexOf('\n\nAfter.') : k === 3 ? at + 1 : at);
            const caret = caretRect(doc, at)!;
            expect(caret).not.toBeNull();
            const hit = caretAt(doc, caret.pageIndex, (caret.from.x + caret.to.x) / 2, (caret.from.y + caret.to.y) / 2);
            expect(hit?.offset, `empty line ${k}`).toBe(at);
            carets.add(JSON.stringify(caret));
          });
          // Each its own place, apart from where every line of text starts.
          for (const l of lines.filter((x) => x.text !== '')) carets.add(JSON.stringify(caretRect(doc, POEM.indexOf(l.text))));
          expect(carets.size).toBe(emptyAt(POEM).length + lines.filter((x) => x.text !== '').length);
        });
      });
    }
  }

  it('puts an indented empty line at its indent, a stepped one after the line above', () => {
    const doc = build(':::verse{align=start}\nOne line\n    \\\nTwo\n+ \\\n:::\n', true);
    const [one, indented, two, stepped] = verseLines(doc);
    // Half an em a space, by default.
    expect(indented!.bbox.x - one!.bbox.x).toBeCloseTo(4 * 10, 6);
    expect(indented!.verseLine!.indent).toBeCloseTo(40, 6);
    // A word space (4 px) after the line above ends.
    expect(stepped!.bbox.x).toBeCloseTo(two!.bbox.x + two!.bbox.width + 4, 6);
    expect(stepped!.verseLine!.stepped).toBe(true);
  });

  it('gives an empty line no number', () => {
    const md = [':::verse{align=start}', 'One', '\\', 'Two', 'Three', '\\', 'Four', 'Five', ':::'].join('\n');
    const doc = build(md, false, config({ lineNumbers: { enabled: true, interval: 5 } }));
    const marks = doc.pages.flatMap((p) => p.lineNumberMarks ?? []);
    expect(marks.map((m) => m.label)).toEqual(['5']);
    const block = doc.blocks.find((b) => b.id === marks[0]!.blockId)!;
    expect(block.lines[marks[0]!.lineIndex]!.text).toBe('Five');
    expect(doc.lastLineNumber).toBe(5);
  });

  it('sets a text without the form as before, its empty lines aside', () => {
    expect(verseLines(build(PLAIN, true)).map((l) => l.text)).toEqual(verseLines(build(PLAIN, false)).map((l) => l.text));
    expect(JSON.stringify(build(PLAIN, true).pages)).toBe(JSON.stringify(build(PLAIN, false).pages));
  });
});

describe('typing on an empty line of verse, laid out ahead (#1868)', () => {
  // Numbered, a letter that fills the empty line numbers the lines after
  // it anew: the whole build lays it out.
  const NUMBERED = config({ lineNumbers: { enabled: true, interval: 1 } });
  for (const [name, cfg] of [['horizontal', HORIZONTAL], ['vertical', VERTICAL], ['numbered', NUMBERED]] as const) {
    it(`gives what the build gives, ${name}`, () => {
      let markdown = 'Before.\n\n:::verse\nOne line\nTwo lines\nThree lines\n:::\n\nAfter.\n';
      let doc = build(markdown, true, cfg);
      const ahead = createLayoutAhead({ content: { editing: true }, config: cfg, budget: 1e6 });
      const end = markdown.indexOf('One line') + 'One line'.length;
      // Enter at the end of a line, the letters typed on the empty line
      // it leaves, two of them taken back, and the join.
      const keys = [
        { start: end, end, text: '\n\\' },
        { start: end + 1, end: end + 1, text: 'x' },
        { start: end + 2, end: end + 2, text: 'y' },
        { start: end + 2, end: end + 3, text: '' },
        { start: end + 1, end: end + 2, text: '' },
        { start: end, end: end + 2, text: '' },
      ];
      for (const key of keys) {
        ahead.edit(doc, markdown, { start: key.start, end: key.start, text: '' });
        const result = ahead.edit(doc, markdown, key);
        const after = markdown.slice(0, key.start) + key.text + markdown.slice(key.end);
        const built = build(after, true, cfg);
        if (result.document) {
          expect(result.markdown).toBe(after);
          expect(JSON.stringify(result.document.pages), `key ${JSON.stringify(key)}`).toBe(JSON.stringify(built.pages));
          doc = result.document;
        } else {
          // Only Enter and the join may wait for the build.
          expect(key.text === 'x' || key.text === 'y', `key ${JSON.stringify(key)}: ${result.refused}`).toBe(false);
          doc = built;
        }
        markdown = after;
      }
      expect(markdown).toBe('Before.\n\n:::verse\nOne line\nTwo lines\nThree lines\n:::\n\nAfter.\n');
    });
  }
});
