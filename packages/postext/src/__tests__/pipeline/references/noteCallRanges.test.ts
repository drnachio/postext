// #1806: a note's call is one character of its paragraph's text, whatever
// the line prints for it (`12`, `(1)`, `（1）`). The lines after it, the
// caret and a click all read their place in the source from that count.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/index.js';
import { createMeasurementCache } from '../../../measure/index.js';
import { caretAt, caretRect } from '../../../geometry/index.js';
import { segmentPlainLength as paintedPlainLength } from '../../../paint/segmentPlainLength.js';
import { lineSource } from '../../../paint/displayList/source.js';
import type { Dimension, PostextConfig } from '../../../types.js';
import type { VDTBlock, VDTDocument } from '../../../vdt.js';
import { installSizedStub } from '../../vertical/stub.js';

// CJK characters and full-width forms 1 em, anything else ½ em (stub.ts).
installSizedStub();

const pt = (value: number): Dimension => ({ value, unit: 'pt' });

const base = (extra: Partial<PostextConfig> = {}): PostextConfig => ({
  page: { width: pt(240), height: pt(600), dpi: 72, margins: { top: pt(30), right: pt(30), bottom: pt(30), left: pt(30) } },
  bodyText: { fontFamily: 'Test Serif', fontSize: pt(10), lineHeight: pt(16), textAlign: 'left', firstLineIndent: pt(0), hyphenation: { enabled: false } },
  headings: { balancing: { enabled: false } },
  layout: { layoutType: 'single' },
  ...extra,
});

const build = (markdown: string, config: PostextConfig, editing = false): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

const body = (doc: VDTDocument): VDTBlock => doc.blocks.find((b) => b.type === 'paragraph' && b.footnoteNote === undefined)!;

/** Each line of the paragraph against the Markdown: the range a line names
 *  reads as the line prints, a call printed for its `[^id]`. */
function expectLinesOnTheirText(doc: VDTDocument, markdown: string, printed: (id: string) => string): void {
  const block = body(doc);
  expect(block.lines.length).toBeGreaterThan(2);
  for (const [i, line] of block.lines.entries()) {
    const source = markdown.slice(line.sourceStart, line.sourceEnd).replace(/\[\^([^\]]+)\]/g, (_m, id: string) => printed(id));
    expect(source.trimEnd(), `line ${i}`).toBe(line.text.trimEnd());
  }
}

const WORDS = 'alder birch cedar dogwood elm fir gorse hazel ivy juniper kapok larch maple nettle oak pine quince rowan sorrel thyme';

describe('the lines after a call printed with several characters (#1806)', () => {
  for (const editing of [false, true]) {
    const mode = editing ? 'editing layout' : 'layout';

    it(`a call set as (1) is one character of the text (${mode})`, () => {
      const markdown = `alder birch[^a] cedar ${WORDS} dogwood[^b] elm ${WORDS}\n\n[^a]: One.\n\n[^b]: Two.\n`;
      const doc = build(markdown, base({ footnotes: { markerTemplate: '({n})' } }), editing);
      const calls = body(doc).lines.flatMap((l) => l.segments ?? []).filter((s) => s.footnoteId !== undefined);
      expect(calls.map((s) => s.text)).toEqual(['(1)', '(2)']);
      expectLinesOnTheirText(doc, markdown, (id) => (id === 'a' ? '(1)' : '(2)'));
    });

    it(`the calls of the tenth note and the next, two digits each, are one character (${mode})`, () => {
      const ids = Array.from({ length: 12 }, (_, i) => `n${i + 1}`);
      const first = ids.slice(0, 9).map((id, i) => `${WORDS.split(' ')[i]}[^${id}] birch cedar dogwood elm`).join(' ');
      const markdown = `${first} juniper[^n10] kapok[^n11] larch[^n12] ${WORDS}\n\n${ids.map((id) => `[^${id}]: Note.`).join('\n\n')}\n`;
      const doc = build(markdown, base(), editing);
      // Two of them on one line: one alone is hidden by the space the
      // break takes after the line.
      const together = body(doc).lines.some((l) => (l.segments ?? []).filter((s) => s.footnoteId !== undefined && s.text.length === 2).length >= 2);
      expect(together).toBe(true);
      expectLinesOnTheirText(doc, markdown, (id) => id.slice(1));
    });

    it(`a call set as （1） down a vertical line (${mode})`, () => {
      const kana = 'あいうえおかきくけこ'.repeat(12);
      const markdown = `${'い'.repeat(12)}[^1]${'う'.repeat(6)}[^2]${kana}\n\n[^1]: 注。\n\n[^2]: 注。\n`;
      const doc = build(markdown, base({
        locale: 'ja',
        bodyText: { fontFamily: 'Test Serif', fontSize: pt(10), lineHeight: pt(18), textAlign: 'justify', firstLineIndent: pt(0) },
        layout: { layoutType: 'single', writingMode: 'vertical-rl' },
        footnotes: { markerPosition: 'right', markerTemplate: '（{n}）' },
      }), editing);
      const block = body(doc);
      expect(block.lines.length).toBeGreaterThan(2);
      for (const [i, line] of block.lines.entries()) {
        const first = (line.segments ?? []).find((s) => !s.inserted)!;
        expect(markdown[line.sourceStart!], `line ${i}`).toBe(first.text[0]);
      }
    });
  }

  it('the caret stands at either side of the call and a click gives each back', () => {
    const markdown = `alder birch[^a] cedar ${WORDS}\n\n[^a]: One.\n`;
    const doc = build(markdown, base({ footnotes: { markerTemplate: '({n})' } }), true);
    const before = markdown.indexOf('[^a]');
    const after = before + '[^a]'.length;
    const a = caretRect(doc, before)!;
    const b = caretRect(doc, after)!;
    const call = body(doc).lines[0]!.segments!.find((s) => s.footnoteId !== undefined)!;
    expect(b.from.x - a.from.x).toBeCloseTo(call.width, 3);
    // Every later offset of the line is where its letter is: the caret of
    // "cedar" stands a space after the call.
    const cedar = caretRect(doc, markdown.indexOf('cedar'))!;
    expect(cedar.from.x).toBeGreaterThan(b.from.x);
    for (const offset of [before, after, markdown.indexOf('cedar'), markdown.indexOf('cedar') + 3]) {
      const c = caretRect(doc, offset)!;
      const hit = caretAt(doc, c.pageIndex, c.from.x, (c.from.y + c.to.y) / 2)!;
      const back = caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined)!;
      expect(back.from.x, `offset ${offset}`).toBeCloseTo(c.from.x, 3);
    }
  });

  it('the painter maps the letters after a call to their own offsets', () => {
    const markdown = `alder birch[^a] cedar ${WORDS}\n\n[^a]: One.\n`;
    const doc = build(markdown, base({ footnotes: { markerTemplate: '({n})' } }));
    const block = body(doc);
    const line = block.lines[0]!;
    const call = line.segments!.find((s) => s.footnoteId !== undefined)!;
    expect(paintedPlainLength(call, false, false)).toBe(1);
    const source = lineSource(block, line);
    const at = source.text.indexOf('cedar');
    expect(source.map[at]).toBe(markdown.indexOf('cedar'));
    expect(source.atoms.filter((x) => x.kind === 'footnote').map((x) => markdown.slice(x.start, x.end))).toEqual(['[^a]']);
  });
});
