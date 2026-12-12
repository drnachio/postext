import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/build.js';
import { continuationAfter } from '../../../pipeline/continuation.js';
import { createMeasurementCache } from '../../../measure/index.js';
import { effectiveResourceTypes, defaultResourceTypes, numberingConfigOf, numberingScopeOf, stripConfigDefaults } from '../../../index.js';
import { resolveAllConfig } from '../../../pipeline/config.js';
import type { VDTDocument } from '../../../vdt.js';
import type { PostextConfig, Resource } from '../../../types.js';
import { writeArticle } from '../../../jats/__tests__/write.js';

// Deterministic text measurement stub (no DOM in the node test env).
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

/** Chapter-free figure and table numbers in articles (#2007). */

const mm = (value: number) => ({ value, unit: 'mm' as const });

const res = (id: string, typeId: string): Resource => ({
  id, typeId, kind: 'svg', caption: `Caption ${id}.`, createdAt: 0, updatedAt: 0,
  svg: { fileId: `${id}.svg`, width: 400, height: 200 },
});

const RESOURCES = [res('f1', 'figure'), res('f2', 'figure'), res('t1', 'table')];

const base = (extra: Partial<PostextConfig> = {}): PostextConfig => ({
  page: { width: mm(150), height: mm(200), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  headings: { balancing: { enabled: false }, levels: [{ level: 1, breakBefore: { enabled: false } }] },
  ...extra,
});

const TEXT = 'Some words of running text to set the paragraph. ';
const BODY = [
  '# Introduction',
  `${TEXT} See :ref{id="f1"} and :ref{id="t1"}.`,
  '## Methods',
  `${TEXT} Then :ref{id="f2"}.`,
].join('\n\n');
const ARTICLE = `---\ntitle: A study\narticle:\n  type: research-article\n---\n\n${BODY}`;
const BOOK = `---\ntitle: A book\n---\n\n${BODY}`;

const build = (markdown: string, cfg: PostextConfig, extra: { metadata?: Record<string, unknown> } = {}): VDTDocument =>
  buildDocument({ markdown, resources: RESOURCES, ...extra }, cfg, createMeasurementCache());

/** Number printed with each placed resource, by id. */
function numbers(doc: VDTDocument): Record<string, string | undefined> {
  const out: Record<string, string | undefined> = {};
  for (const b of [...doc.blocks, ...doc.pages.flatMap((p) => p.floats ?? [])]) {
    const rb = b.resourceBlock;
    if (rb) out[rb.resource.id] = rb.number;
  }
  return out;
}

/** The text every `:ref` prints, in order. */
function refs(doc: VDTDocument): string[] {
  const out: string[] = [];
  for (const b of doc.blocks) {
    for (const line of b.lines) for (const seg of line.segments ?? []) if (seg.refResourceId) out.push(seg.text);
  }
  return out;
}

describe('numbering.scope (#2007)', () => {
  it('numbers an article\'s figures and tables 1, 2, 3, captions and references alike', () => {
    const doc = build(ARTICLE, base());
    expect(numbers(doc)).toEqual({ f1: '1', f2: '2', t1: '1' });
    // The label and the number are tied by a no-break space.
    expect(refs(doc).map((t) => t.replace(/\s/gu, ' '))).toEqual(['Fig. 1', 'Tab. 1', 'Fig. 2']);
  });

  it('counts through the article with the built-in types written into the config, as the Sandbox and bundles do', () => {
    const doc = build(ARTICLE, base({ resourceTypes: defaultResourceTypes('en') }));
    expect(numbers(doc)).toEqual({ f1: '1', f2: '2', t1: '1' });
  });

  it('reads the book\'s metadata a host hands over (a chapter laid out on its own)', () => {
    const doc = build(BODY, base(), { metadata: { article: { type: 'research-article' } } });
    expect(numbers(doc)).toEqual({ f1: '1', f2: '2', t1: '1' });
  });

  it('leaves a book without `article` numbered by chapter, its config untouched', () => {
    const cfg = base();
    expect(numberingConfigOf(cfg, BOOK)).toBe(cfg);
    const doc = build(BOOK, cfg);
    expect(numbers(doc)).toEqual({ f1: '1.1', f2: '1.2', t1: '1.1' });
    expect(continuationAfter({ markdown: BOOK, resources: RESOURCES }, cfg).numberingScope).toBeUndefined();
  });

  it('keeps chapter numbers in an article under scope `chapter`', () => {
    const doc = build(ARTICLE, base({ numbering: { scope: 'chapter' } }));
    expect(numbers(doc)).toEqual({ f1: '1.1', f2: '1.2', t1: '1.1' });
  });

  it('counts a book through the document under scope `document`', () => {
    const doc = build(BOOK, base({ numbering: { scope: 'document' } }));
    expect(numbers(doc)).toEqual({ f1: '1', f2: '2', t1: '1' });
  });

  it('lets a type the config numbers its own way keep its numbering', () => {
    const types = defaultResourceTypes('en').map((t) => (t.id === 'figure' ? { ...t, numberingTemplate: '{h2}.{n}', resetOn: 'h2' as const } : t));
    const doc = build(ARTICLE, base({ resourceTypes: types }));
    // Figures by section as the config says; tables through the article.
    expect(numbers(doc)).toMatchObject({ f2: '1.1', t1: '1' });
  });

  it('turns the hyphenated chapter numbers of Chinese, Japanese and Arabic too', () => {
    const cfg = numberingConfigOf(base({ locale: 'ja' }), ARTICLE);
    expect(effectiveResourceTypes(cfg).map((t) => [t.numberingTemplate, t.resetOn])).toEqual([['{n}', 'never'], ['{n}', 'never'], ['{n}', 'never']]);
  });

  it('carries the scope to the chapters after an article', () => {
    const cfg = base();
    const after = continuationAfter({ markdown: ARTICLE, resources: RESOURCES }, cfg);
    expect(after.numberingScope).toBe('document');
    const next = buildDocument({ markdown: `# Appendix\n\n${TEXT} See :ref{id="f3"}.`, resources: [...RESOURCES, res('f3', 'figure')], continuation: after }, cfg, createMeasurementCache());
    expect(numbers(next).f3).toBe('3');
  });

  it('keeps equations counted through the document', () => {
    const cfg = numberingConfigOf(base(), ARTICLE);
    expect(resolveAllConfig(cfg).math.equationNumbering).toMatchObject({ numberingTemplate: '{n}', resetOn: 'never' });
  });

  it('reads an unknown scope as `auto`, and strips `auto` as the default', () => {
    expect(numberingScopeOf({ numbering: { scope: 'nonsense' as never } })).toBe('auto');
    expect(stripConfigDefaults({ numbering: { scope: 'auto' } }).numbering).toBeUndefined();
    expect(stripConfigDefaults({ numbering: { scope: 'chapter' } }).numbering).toEqual({ scope: 'chapter' });
  });
});

describe('JATS labels follow the scope (#2007)', () => {
  it('labels the fixture article Figure 1, Table 1 and (1)', async () => {
    const { xml } = await writeArticle();
    expect(xml).toContain('<label>Figure 1</label>');
    expect(xml).toContain('<label>Table 1</label>');
    expect(xml).toContain('<label>(1)</label>');
    expect(xml).toMatch(/rid="fig-sensors">Fig\.\s1<\/xref>/u);
  });

  it('labels by chapter under scope `chapter`', async () => {
    const { xml } = await writeArticle({}, undefined, { config: { locale: 'en', numbering: { scope: 'chapter' } } });
    expect(xml).toContain('<label>Figure 1.1</label>');
    expect(xml).toContain('<label>Table 1.1</label>');
  });
});
