import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument, initMathEngine } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// MathML written in the Markdown (#2105) makes the same PDF as the TeX it
// carries: the same drawing, number, /Alt and MathML structure.

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const face = fontkit.create(fontBytes);

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    return { width: (face.layout(s).advanceWidth / face.unitsPerEm) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

beforeAll(async () => {
  await initMathEngine();
}, 60_000);

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config: PostextConfig = {
  page: { width: pt(320), height: pt(420), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  layout: { layoutType: 'single' },
};
const TEX = ['Inline $\\vec{F}=m\\vec{a}$ here.', '', '$$\\frac{a}{b} \\label{eq:f}$$', '', 'See \\eqref{eq:f}.'].join('\n');
const ann = (tex: string) => `<semantics><mi>F</mi><annotation encoding="application/x-tex">${tex}</annotation></semantics>`;
const MATHML = [`Inline <math>${ann('\\vec{F}=m\\vec{a}')}</math> here.`, '', `<math display="block" id="eq:f">${ann('\\frac{a}{b}')}</math>`, '', 'See \\eqref{eq:f}.'].join('\n');

const render = async (markdown: string, cfg: PostextConfig): Promise<Uint8Array> =>
  renderToPdf(buildDocument({ markdown, metadata: { title: 'T', author: 'A' } }, cfg), {
    fontProvider: async () => new Uint8Array(fontBytes),
    date: new Date('2026-12-14T10:00:00Z'),
  });

describe('MathML in the Markdown, in the PDF', () => {
  it.each([
    ['a plain file', config],
    ['a PDF/UA-2 file with MathML structure', { ...config, pdfGeneration: { conformance: ['pdfua-2'], formulaMathML: 'structure' } } satisfies PostextConfig],
  ])('makes %s the TeX makes', async (_name, cfg) => {
    const fromTex = await render(TEX, cfg);
    const fromMathML = await render(MATHML, cfg);
    expect(Buffer.from(fromMathML).equals(Buffer.from(fromTex))).toBe(true);
  });
});
