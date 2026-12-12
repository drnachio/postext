import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PdfConformance, PostextConfig } from 'postext';
import { renderToPdf, type PdfWarning } from '../pdf-backend/index.js';
import { readArchiveReport } from '../archive/report.js';
import { parseFontString } from '../fontString.js';

// #1996: the conformance report reads back what a conformant render wrote.

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);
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

const pt = (value: number) => ({ value, unit: 'pt' as const });
const base: PostextConfig = {
  page: { width: pt(300), height: pt(400), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  layout: { layoutType: 'single' },
};
const MARKDOWN = '# Leaf pigments\n\nShade leaves hold more chlorophyll.\n\n## Method\n\n- one\n- two\n';

async function render(conformance: PdfConformance[], extra: PostextConfig['pdfGeneration'] = {}) {
  const config: PostextConfig = { ...base, pdfGeneration: { ...extra, conformance } };
  const doc = buildDocument({ markdown: MARKDOWN, metadata: { title: 'Leaf pigments', author: 'Ana Ruiz' } }, config);
  const warnings: PdfWarning[] = [];
  const bytes = await renderToPdf(doc, {
    fontProvider,
    date: new Date('2026-12-12T10:00:00Z'),
    onWarning: (w) => warnings.push(w),
    archiveSources: { markdown: [{ name: 'thesis.md', text: MARKDOWN }], config },
  });
  return { bytes, warnings };
}

describe('readArchiveReport (#1996)', () => {
  it('reads the targets, the XMP, the attachments and the structure of a PDF/A-3a + PDF/UA-1 file', async () => {
    const { bytes } = await render(['pdfa-3a', 'pdfua-1'], { archive: { attach: ['source', 'config'] } });
    const r = await readArchiveReport(bytes);
    expect(r.pdfa).toEqual({ part: 3, conformance: 'A' });
    expect(r.pdfua).toBe(1);
    expect(r.xmp).toContain('<pdfaid:part>3</pdfaid:part>');
    expect(r.pdfaOutputIntent).toBe(true);
    expect(r.fontsNotEmbedded).toEqual([]);
    expect(r.marked).toBe(true);
    expect(r.displayDocTitle).toBe(true);
    expect(r.title).toBe('Leaf pigments');
    expect(r.lang).toMatch(/^en/i);
    expect(r.encrypted).toBe(false);
    const names = r.attachments.map((a) => a.name).sort();
    expect(names).toContain('thesis.md');
    const source = r.attachments.find((a) => a.name === 'thesis.md')!;
    expect(source.relationship).toBe('Source');
    expect(source.size).toBe(new TextEncoder().encode(MARKDOWN).length);
    expect(source.mimeType).toMatch(/markdown/);
    expect(r.structure!.elements).toBeGreaterThan(3);
    expect(r.structure!.roles.H1).toBe(1);
    expect(r.structure!.roles.L).toBe(1);
  });

  it('reads a plain PDF/A-2b file: no attachments, no PDF/UA', async () => {
    const { bytes } = await render(['pdfa-2b'], { accessible: false });
    const r = await readArchiveReport(bytes);
    expect(r.pdfa).toEqual({ part: 2, conformance: 'B' });
    expect(r.pdfua).toBeUndefined();
    expect(r.attachments).toEqual([]);
    expect(r.structure).toBeUndefined();
  });
});
