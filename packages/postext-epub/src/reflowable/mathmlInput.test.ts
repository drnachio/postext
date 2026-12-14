import { describe, expect, it } from 'vitest';
import { initMathEngine } from 'postext';
import { layOut } from './__tests__/vdt.js';
import { buildReflowablePublication } from './index.js';
import { buildFixedPublication } from '../fixed/index.js';

// MathML written in the Markdown (#2105) makes the same EPUB as the TeX it
// carries: the same drawing, MathML and number, reflowable and fixed.

const TEX = ['Inline $\\vec{F}=m\\vec{a}$ here.', '', '$$\\frac{a}{b} \\label{eq:f}$$', '', 'See \\eqref{eq:f}.'].join('\n');
const ann = (tex: string) => `<semantics><mi>F</mi><annotation encoding="application/x-tex">${tex}</annotation></semantics>`;
const MATHML = [
  `Inline <math>${ann('\\vec{F}=m\\vec{a}')}</math> here.`,
  '',
  `<math display="block" id="eq:f">${ann('\\frac{a}{b}')}</math>`,
  '',
  'See \\eqref{eq:f}.',
].join('\n');
const metadata = { title: 'Sample book', language: 'en-US', modified: new Date(Date.UTC(2026, 11, 14)) };

async function pages(markdown: string, layout: 'reflowable' | 'fixed'): Promise<string> {
  const docs = [layOut(markdown)];
  const pub = layout === 'reflowable' ? await buildReflowablePublication(docs, { layout, metadata }) : await buildFixedPublication(docs, { layout, metadata });
  return pub.items.filter((i) => i.mediaType === 'application/xhtml+xml').map((i) => i.data as string).join('\n');
}

describe('MathML in the Markdown, in the EPUB', () => {
  it.each(['reflowable', 'fixed'] as const)('makes the %s book the TeX makes', async (layout) => {
    await initMathEngine();
    const fromTex = await pages(TEX, layout);
    const fromMathML = await pages(MATHML, layout);
    expect(fromTex).toContain('<math');
    expect(fromMathML).not.toContain('&lt;math');
    expect(fromMathML).toBe(fromTex);
  });
});
