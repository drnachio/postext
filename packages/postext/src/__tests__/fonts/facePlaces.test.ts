import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { documentFontFacePlaces, documentFontFaces, faceRequestKey } from '../../fonts/faces.js';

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

const mm = (value: number) => ({ value, unit: 'mm' as const });

describe('documentFontFacePlaces (#2415)', () => {
  it('gives the first page and source of every face the pages set', () => {
    const filler = Array.from({ length: 40 }, (_, i) => `Paragraph ${i} of plain text that fills the page.`).join('\n\n');
    const markdown = `${filler}\n\nAt last some **bold** words.`;
    const doc = buildDocument({ markdown }, {
      page: { width: mm(100), height: mm(120), dpi: 96, margins: { top: mm(10), bottom: mm(10), left: mm(10), right: mm(10) } },
      layout: { layoutType: 'single' },
      bodyText: { fontFamily: 'Place Serif' },
    });
    expect(doc.pages.length).toBeGreaterThan(1);
    const places = documentFontFacePlaces(doc);
    // Every face the document sets has a place.
    for (const face of documentFontFaces(doc)) expect(places.has(faceRequestKey(face))).toBe(true);
    const regular = places.get('place serif|400|normal');
    expect(regular).toMatchObject({ pageIndex: 0 });
    expect(regular!.sourceStart).toBe(0);
    // The bold is first set on the last page, in the last paragraph.
    const bold = places.get('place serif|700|normal');
    expect(bold!.pageIndex).toBe(doc.pages.length - 1);
    expect(markdown.slice(bold!.sourceStart)).toMatch(/^At last/);
  });
});
