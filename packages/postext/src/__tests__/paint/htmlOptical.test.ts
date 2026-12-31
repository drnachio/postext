import { describe, expect, it, vi } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { renderToHtml } from '../../html-backend/render.js';

describe('the optical size of a page exported to HTML (#2763)', () => {
  it('pins the CSS optical size after the font shorthand and releases it between documents', () => {
    vi.stubGlobal('OffscreenCanvas', class {
      getContext() {
        return { font: '', measureText(text: string) { return { width: text.length * 7 }; } };
      }
    });
    try {
      const doc = buildDocument({ markdown: 'Hamburgefonts **bold**.' }, {
        page: { dpi: 300 },
        bodyText: { fontFamily: 'Roboto Flex', fontSize: { value: 40, unit: 'pt' } },
      });
      const plain = renderToHtml(doc);
      expect(plain).toContain("'Roboto Flex'");
      const html = renderToHtml({ ...doc, opticalFonts: ['Roboto Flex'] });
      expect(html).toMatch(/font:[^;]*'Roboto Flex'[^;]*;font-variation-settings:'opsz' 53\.3;/);
      expect(renderToHtml(doc)).toBe(plain);
      expect(renderToHtml({ ...doc, opticalFonts: ['Other'] })).toBe(plain);
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
