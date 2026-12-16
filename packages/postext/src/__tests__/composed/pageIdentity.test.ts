import { describe, expect, it } from 'vitest';
import { buildDocument, renderToHtml, collectPageLabelRuns } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';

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

const BASE_CONFIG = {
  page: { width: pt(300), height: pt(400) },
  pageTemplates: [
    {
      id: 'p',
      header: false,
      footer: false,
      frames: [{
        name: 'body',
        width: pt(200),
        height: pt(200),
        placement: { anchor: { to: 'page' as const, edge: 'top-left' as const }, offset: { x: pt(40), y: pt(60) } },
      }],
      decoration: {
        elements: [{
          kind: 'text' as const,
          id: 'folio',
          content: '{pageNumber}',
          placement: { anchor: { to: 'page' as const, edge: 'bottom-right' as const }, offset: { x: pt(20), y: pt(20) } },
        }],
      },
    },
    {
      id: 'sp',
      spread: true,
      header: false,
      footer: false,
      frames: [{
        name: 'body',
        width: pt(200),
        height: pt(200),
        placement: { anchor: { to: 'page' as const, edge: 'top-left' as const }, offset: { x: pt(40), y: pt(60) } },
      }],
    },
  ],
};

describe('composed-page identity: printed label & stable id (#2287)', () => {
  it('stamps page.id, page.pageLabel, {pageNumber}, top-of-page anchors and HTML data attributes', () => {
    const md = [
      '::::page{template="p" id="cover" label="Cover"}',
      '::::',
      '',
      '::::page{template="p" id="leaf-12" label="12"}',
      ':::frame{slot="body"}',
      'See [cover](#cover).',
      ':::',
      '::::',
    ].join('\n');
    const doc = buildDocument({ markdown: md }, BASE_CONFIG, createMeasurementCache());
    expect(doc.pages).toHaveLength(2);
    expect(doc.pages[0]!.id).toBe('cover');
    expect(doc.pages[0]!.pageLabel).toBe('Cover');
    expect(doc.pages[0]!.explicitPageLabel).toBe(true);
    expect(doc.pages[1]!.id).toBe('leaf-12');
    expect(doc.pages[1]!.pageLabel).toBe('12');
    expect(doc.pages[1]!.pageNumberValue).toBe(12);

    // {pageNumber} in template decoration prints the explicit label.
    const decTexts = (idx: number) =>
      (doc.pages[idx]!.composed?.decoration?.blocks ?? [])
        .filter((b) => b.kind === 'text')
        .flatMap((b) => b.lines.map((l) => l.text));
    expect(decTexts(0)).toContain('Cover');
    expect(decTexts(1)).toContain('12');

    // Empty composed page anchor lands on page 0 (does NOT leak onto page 1's text block).
    const coverAnchor = doc.anchors?.find((a) => a.id === 'cover');
    const leafAnchor = doc.anchors?.find((a) => a.id === 'leaf-12');
    expect(coverAnchor).toEqual({ id: 'cover', kind: 'anchor', pageIndex: 0, x: 0, y: 0 });
    expect(leafAnchor).toEqual({ id: 'leaf-12', kind: 'anchor', pageIndex: 1, x: 0, y: 0 });

    // HTML output exposes data-page-label and data-page-id.
    const html = renderToHtml(doc);
    expect(html).toContain('data-page-label="Cover"');
    expect(html).toContain('data-page-id="cover"');
    expect(html).toContain('data-page-label="12"');
    expect(html).toContain('data-page-id="leaf-12"');

    // No identity warnings for valid Cover -> 12 transition.
    expect((doc.contentWarnings ?? []).filter((w) =>
      w.kind === 'duplicatePageId' || w.kind === 'duplicatePageLabel' || w.kind === 'pageLabelOutOfSequence',
    )).toEqual([]);
  });

  it('assigns N and N+1 across spread pages and keeps id on the opening page', () => {
    const md = '::::page{template="sp" spread id="map-spread" label="12"}\n:::frame{slot="body"}\nMap\n:::\n::::\n';
    const doc = buildDocument({ markdown: md }, BASE_CONFIG, createMeasurementCache());
    const spreadPages = doc.pages.filter((p) => p.composed?.spread !== undefined);
    expect(spreadPages).toHaveLength(2);
    expect(spreadPages[0]!.id).toBe('map-spread');
    expect(spreadPages[1]!.id).toBeUndefined();
    expect(spreadPages[0]!.pageLabel).toBe('12');
    expect(spreadPages[1]!.pageLabel).toBe('13');
  });

  it('allows explicitly unlabelled pages (label="") without triggering folioMissing', () => {
    const md = [
      '::::page{template="p" label=""}\n:::frame{slot="body"}\nFront\n:::\n::::',
      '::::page{template="p" label="1"}\n:::frame{slot="body"}\nOne\n:::\n::::',
      '::::page{template="p" label="2"}\n:::frame{slot="body"}\nTwo\n:::\n::::',
      '::::page{template="p" label="3"}\n:::frame{slot="body"}\nThree\n:::\n::::',
    ].join('\n\n');
    const doc = buildDocument({ markdown: md }, BASE_CONFIG, createMeasurementCache());
    expect(doc.pages[0]!.pageLabel).toBe('');
    expect((doc.contentWarnings ?? []).filter((w) => w.kind === 'folioMissing')).toEqual([]);
    const runs = collectPageLabelRuns(doc.pages.map((p) => ({
      value: p.pageNumberValue,
      label: p.pageLabel,
      format: p.pageNumberFormat,
      ...(p.explicitPageLabel && p.pageLabel === '' ? { custom: true } : {}),
    })));
    expect(runs[0]!.custom).toBe(true);
    expect(runs[1]!.startAt).toBe(1);
    expect(runs[1]!.endPageIndex).toBe(3);
  });

  it('warns on duplicate page ids, duplicate printed labels, and out-of-sequence labels', () => {
    const md = [
      '::::page{template="p" id="dup" label="10"}\n:::frame{slot="body"}\nA\n:::\n::::',
      '::::page{template="p" id="dup" label="10"}\n:::frame{slot="body"}\nB\n:::\n::::',
      '::::page{template="p" id="skip" label="14"}\n:::frame{slot="body"}\nC\n:::\n::::',
    ].join('\n\n');
    const doc = buildDocument({ markdown: md }, BASE_CONFIG, createMeasurementCache());
    const kinds = (doc.contentWarnings ?? []).map((w) => w.kind);
    expect(kinds).toContain('duplicatePageId');
    expect(kinds).toContain('duplicatePageLabel');
    expect(kinds).toContain('pageLabelOutOfSequence');
  });
});
