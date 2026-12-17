import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/index.js';
import { renderToHtml } from '../../../html-backend/html-backend.js';
import { collectContentWarnings } from '../../../pipeline/contentWarnings.js';
import type { PostextConfig } from '../../../types.js';
import type { VDTDocument, VDTLine } from '../../../vdt.js';
import { fontPx } from '../../fontPx.js';

// #2010: code callouts. The stub font: 7 px a character, a space 4 px.
class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    let w = 0;
    for (const c of s) w += c === ' ' ? 4 : 7;
    void fontPx;
    return { width: w };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (extra: PostextConfig = {}, height = 600): PostextConfig => ({
  page: { dpi: 72, width: pt(400), height: pt(height), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  ...extra,
  bodyText: { fontSize: pt(20), lineHeight: { value: 1.5, unit: 'em' }, firstLineIndent: pt(0), hyphenation: { enabled: false } },
});
const md = [
  '```js {#lst:sum callouts}',
  'const a = 1; // <1>',
  'const b = a + 1; // <2>',
  'print(b)',
  '```',
  '',
  '1. One.',
  '2. Two.',
  '',
  'Line :conum[2] adds.',
].join('\n');
const codeLines = (doc: VDTDocument): VDTLine[] => doc.blocks.filter((b) => b.type === 'code').flatMap((b) => b.lines);

describe('code callouts in the layout (#2010)', () => {
  it('ends marked lines with glyphs kept out of the line text', () => {
    const doc = buildDocument({ markdown: md }, config());
    const lines = codeLines(doc);
    expect(lines.map((l) => l.text)).toEqual(['const a = 1;', 'const b = a + 1;', 'print(b)']);
    expect(lines.map((l) => l.codeLine?.callouts)).toEqual([[1], [2], undefined]);
    const glyph = lines[0]!.segments!.find((s) => s.codeCallout)!;
    expect(glyph.chip!.runs[0]!.text).toBe('1');
    expect(glyph.codeCallout!.href).toBe('#lst:sum-1-item');
    // `column`: both glyphs end at one x.
    const end = (l: VDTLine) => l.bbox.x + l.segments!.reduce((w, s) => w + s.width, 0);
    expect(end(lines[0]!)).toBeCloseTo(end(lines[1]!), 3);
  });

  it('draws each item of the list with its glyph', () => {
    const doc = buildDocument({ markdown: md }, config());
    const items = doc.blocks.filter((b) => b.type === 'listItem');
    expect(items.map((b) => b.bulletChip?.runs[0]?.text)).toEqual(['1', '2']);
    expect(items[0]!.bulletText).toBeUndefined();
  });

  it('sets "Line n" labels with show: lines, and no glyph in the code', () => {
    const doc = buildDocument({ markdown: md }, config({ codeStyle: { callouts: { show: 'lines' } } }));
    expect(codeLines(doc).every((l) => !l.segments!.some((s) => s.codeCallout))).toBe(true);
    expect(doc.blocks.filter((b) => b.type === 'listItem').map((b) => b.bulletText)).toEqual(['Line 1', 'Line 2']);
  });

  it('cites a marker as "line n" with show: lines, and as the glyph otherwise', () => {
    const cited = (doc: VDTDocument) => doc.blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines)
      .flatMap((l) => l.segments ?? []).find((s) => s.chip && !s.codeCallout)!.chip!;
    expect(cited(buildDocument({ markdown: md }, config())).runs[0]!.text).toBe('2');
    expect(cited(buildDocument({ markdown: md }, config({ codeStyle: { callouts: { show: 'lines' } } }))).runs[0]!.text).toBe('line 2');
  });

  it('inks bare glyphs with the background colour', () => {
    const doc = buildDocument({ markdown: md }, config({ codeStyle: { callouts: { glyph: 'parenthesised', background: { hex: '#16707a', model: 'hex' } } } }));
    const glyph = codeLines(doc)[0]!.segments!.find((s) => s.codeCallout)!;
    expect(glyph.chip!.runs[0]!.text).toBe('(1)');
    expect(glyph.chip!.color).toBe('#16707a');
  });

  it('drops the list with show: none', () => {
    const doc = buildDocument({ markdown: md }, config({ codeStyle: { callouts: { show: 'none' } } }));
    expect(doc.blocks.some((b) => b.type === 'listItem')).toBe(false);
    expect(codeLines(doc).map((l) => l.text)).toEqual(['const a = 1;', 'const b = a + 1;', 'print(b)']);
  });

  it('keeps the markers out of the HTML selection and links them to their items', () => {
    const doc = buildDocument({ markdown: md }, config());
    const html = renderToHtml(doc);
    expect(html).toContain('class="pt-conum" data-value="1" aria-hidden="true"');
    expect(html).toMatch(/<a class="pt-conum"[^>]*href="#[^"]*lst%3Asum-1-item"/);
    expect(html).toMatch(/<div class="pt-bullet pt-conum-item" style="[^"]*font:[^;"]+;/);
  });

  it('anchors the markers for :conum and :ref', () => {
    const doc = buildDocument({ markdown: md }, config());
    const ids = (doc.anchors ?? []).map((a) => a.id);
    expect(ids).toEqual(expect.arrayContaining(['lst:sum', 'lst:sum-1', 'lst:sum-2', 'lst:sum-1-item', 'lst:sum-2-item']));
  });

  it('warns when markers and items do not match', () => {
    const w = collectContentWarnings('```py {callouts}\nx = 1  # <1>\ny = 2  # <2>\n```\n\n1. One.\n3. Three.\n');
    expect(w.filter((x) => x.kind === 'codeCallout').map((x) => (x as { problem: string }).problem)).toEqual(['orphanItem', 'missingItem']);
  });
});
