import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/index.js';
import { contentOutline } from '../../../pipeline/continuation.js';
import { computeOutline, outlineFromDoc } from '../../../pipeline/contents/outline.js';
import { expandTocDirectives } from '../../../pipeline/contents/toc.js';
import { captionRuns, firstSentenceRuns, outlineResourcesOf, parseTocOfAttr, resourceOutline } from '../../../pipeline/contents/resourceList.js';
import { parseMarkdown } from '../../../parse/index.js';
import { resolveAllConfig } from '../../../pipeline/config.js';
import { resolveTocConfig, stripTocDefaults } from '../../../defaults/structure/toc.js';
import type { PostextConfig, Resource } from '../../../types.js';
import type { VDTBlock } from '../../../vdt.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });

const filler = (n: number) =>
  Array.from({ length: n }, (_, i) =>
    `Paragraph ${i} with enough words to consume vertical space and force the column and page to overflow onto following pages.`,
  ).join('\n\n');

const config: PostextConfig = {
  page: {
    width: pt(360),
    height: pt(300),
    margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) },
  },
  layout: { layoutType: 'single' },
  headingStyles: [{ id: 'front', numbered: false }],
};

const picture = (id: string, caption?: string, extra: Partial<Resource> = {}): Resource => ({
  id, typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, altText: id,
  bitmap: { fileId: `${id}.png`, format: 'png', width: 200, height: 100 },
  ...(caption !== undefined ? { caption } : {}),
  ...extra,
});

const table = (id: string, caption: string): Resource => ({
  id, typeId: 'table', kind: 'table', createdAt: 0, updatedAt: 0, caption,
  table: { model: { headerRowCount: 1, rows: [[{ content: 'Age', isHeader: true }, { content: 'Rate', isHeader: true }], [{ content: '20' }, { content: '70' }]] } },
});

const resources: Resource[] = [
  picture('heart', 'The heart. Seen from the front, with the great vessels cut away.', { listCaption: 'The heart, front view' }),
  picture('valve', 'A **mitral** valve. Its two cusps, closed.'),
  picture('bare'),
  table('rates', 'Heart rates by age'),
];

const book = `# Lists {style="front" toc="false"}

:::toc{of="figure"}

:::toc{of="table" keep="1"}

# The heart

See :ref{id="heart"} for the whole organ.

${filler(4)}

::resource{id="rates"}

# The valves

The valve of :ref{id="valve"} closes; :ref{id="bare"} has no caption.

${filler(2)}`;

describe('lists of resources (:::toc{of}, #1949)', () => {
  it('reads the types a directive lists', () => {
    expect(parseTocOfAttr(undefined)).toBeUndefined();
    expect(parseTocOfAttr('figure')).toEqual(['figure']);
    expect(parseTocOfAttr('figure, table figure')).toEqual(['figure', 'table']);
    expect(parseTocOfAttr(' ')).toBeUndefined();
  });

  it('puts each numbered resource in the outline after the block that first cites it', () => {
    const blocks = parseMarkdown(book);
    const resolved = resolveAllConfig(config);
    const outline = computeOutline(blocks, resolved, undefined, undefined, outlineResourcesOf(config, resources, undefined));
    expect(outline.map((e) => [e.kind, e.number, e.title])).toEqual([
      ['heading', '', 'Lists'],
      ['heading', '1', 'The heart'],
      ['resource', '1.1', 'The heart. Seen from the front, with the great vessels cut away.'],
      ['resource', '1.1', 'Heart rates by age'],
      ['heading', '2', 'The valves'],
      ['resource', '2.1', 'A mitral valve. Its two cusps, closed.'],
      ['resource', '2.2', ''],
    ]);
    const heart = outline[2]!;
    expect(heart.listed).toBe(false);
    expect(heart.resource).toEqual({ id: 'heart', typeId: 'figure', prefix: 'Figure', short: { title: 'The heart, front view', spans: [{ text: 'The heart, front view', bold: false, italic: false }] } });
    expect(outline[5]!.spans).toEqual([
      { text: 'A ', bold: false, italic: false },
      { text: 'mitral', bold: true, italic: false },
      { text: ' valve. Its two cusps, closed.', bold: false, italic: false },
    ]);
    // Without the resources the outline lists none (an older host).
    expect(computeOutline(blocks, resolved).some((e) => e.kind === 'resource')).toBe(false);
    expect(resourceOutline(outline, new Set(['table'])).map((e) => e.resource!.id)).toEqual(['rates']);
  });

  it('flattens a caption for a list and cuts its first sentence', () => {
    const runs = captionRuns('Graph of $y=x^2$ from :ref{id="other"}.\\\\ Second line *here*. More.', (id) => (id === 'other' ? 'Fig. 3' : undefined));
    expect(runs.map((r) => r.text).join('')).toBe('Graph of y=x^2 from Fig. 3. Second line here. More.');
    expect(firstSentenceRuns(runs).map((r) => r.text).join('')).toBe('Graph of y=x^2 from Fig. 3');
    expect(firstSentenceRuns([{ text: 'One sentence.', bold: false, italic: false }]).map((r) => r.text).join('')).toBe('One sentence.');
    expect(firstSentenceRuns([{ text: '心脏。正面。', bold: false, italic: false }]).map((r) => r.text).join('')).toBe('心脏');
    expect(firstSentenceRuns([{ text: 'Why? Because.', bold: false, italic: false }]).map((r) => r.text).join('')).toBe('Why?');
  });

  it('expands into a row per resource of the types listed, the short caption first', () => {
    const blocks = parseMarkdown(book);
    const resolved = resolveAllConfig(config);
    const outline = computeOutline(blocks, resolved, undefined, undefined, outlineResourcesOf(config, resources, undefined));
    const rows = expandTocDirectives(blocks, outline, resolved).filter((b) => b.toc && b.toc.group?.role !== 'continuation');
    expect(rows.map((b) => [b.toc!.list, b.toc!.listHead ?? false, b.toc!.number, b.text])).toEqual([
      ['figure', false, '1.1', 'The heart, front view'],
      ['figure', false, '2.1', 'A mitral valve. Its two cusps, closed.'],
      ['figure', false, '2.2', '\u00a0'],
      // keep="1": the table goes under its chapter's title.
      ['table', true, '1', 'The heart'],
      ['table', false, '1.1', 'Heart rates by age'],
    ]);
    expect(rows[0]!.toc!.resourceId).toBe('heart');
    // `caption="sentence"` and `label="prefixed"` on the directive.
    const sentence = parseMarkdown(':::toc{of="figure" caption="sentence" label="prefixed"}');
    const cut = expandTocDirectives(sentence, outline, resolved).filter((b) => b.toc);
    expect(cut.map((b) => [b.toc!.number, b.text])).toEqual([
      ['Figure 1.1', 'The heart, front view'],
      ['Figure 2.1', 'A mitral valve'],
      ['Figure\u00a02.2', '\u00a0'],
    ]);
  });

  it('prints the page each resource landed on, links to it and raises the caption warnings', () => {
    const doc = buildDocument({ markdown: book, resources }, config);
    const placed = new Map<string, number>();
    const seat = (b: VDTBlock) => {
      const id = b.resourceBlock?.resource.id;
      if (id && !placed.has(id)) placed.set(id, b.pageIndex);
    };
    for (const b of doc.blocks) seat(b);
    for (const p of doc.pages) for (const b of p.floats ?? []) seat(b);
    const rows = doc.blocks.filter((b) => b.tocEntry?.resourceId !== undefined);
    expect(rows.map((b) => b.tocEntry!.resourceId)).toEqual(['heart', 'valve', 'bare', 'rates']);
    for (const row of rows) {
      const page = placed.get(row.tocEntry!.resourceId!)!;
      expect(row.tocEntry!.pageIndex).toBe(page);
      expect(row.lines.at(-1)!.segments!.at(-1)!.text).toBe(doc.pages[page]!.pageLabel);
    }
    const kinds = (doc.contentWarnings ?? []).filter((w) => w.kind === 'listCaptionMissing' || w.kind === 'listCaptionLonger');
    expect(kinds.map((w) => [w.kind, 'resourceId' in w ? w.resourceId : ''])).toEqual([['listCaptionMissing', 'bare']]);
    // The chapter-by-chapter route: the outline of the laid-out document
    // carries the same pages.
    const text = contentOutline({ markdown: book, resources }, config).outline;
    expect(contentOutline({ markdown: book, resources }, config).hasLists).toBe(true);
    const laid = outlineFromDoc(doc, text).filter((e) => e.kind === 'resource');
    expect(laid.map((e) => e.pageIndex)).toEqual(['heart', 'rates', 'valve', 'bare'].map((id) => placed.get(id)));
  });

  it('warns when a short caption is longer than the caption', () => {
    const long = [picture('p', 'Short.', { listCaption: 'A short caption that is much longer than the caption itself' })];
    const doc = buildDocument({ markdown: ':::toc{of="figure"}\n\n# One\n\nSee :ref{id=\"p\"}.', resources: long }, config);
    expect((doc.contentWarnings ?? []).filter((w) => w.kind === 'listCaptionLonger')).toHaveLength(1);
  });

  it('resolves and strips the list styles', () => {
    const resolved = resolveTocConfig({ lists: { table: { label: 'prefixed', caption: 'sentence', fontSize: pt(9) } } }, resolveAllConfig({}).bodyText);
    expect(resolved.lists.table!.label).toBe('prefixed');
    expect(resolved.lists.table!.caption).toBe('sentence');
    expect(resolved.lists.table!.fontSize).toEqual(pt(9));
    expect(resolved.list.label).toBe('number');
    // The number is set in the title's weight, not the chapters' bold.
    expect(resolved.list.numberFontWeight).toBe(resolved.list.fontWeight);
    expect(stripTocDefaults({ lists: { figure: { label: 'number', caption: 'full' }, table: { label: 'prefixed' } } })).toEqual({ lists: { table: { label: 'prefixed' } } });
  });
});
