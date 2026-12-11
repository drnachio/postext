import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFString } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildBundle, buildDocument } from 'postext';
import type { PostextConfig, Resource } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);
const face = fontkit.create(fontBytes);

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    const run = face.layout(s);
    return { width: (run.advanceWidth / face.unitsPerEm) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

// Minimal 1x1 PNG bytes for embedding bitmap resources in PDF tests.
const PNG_1X1 = new Uint8Array(Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
  'base64',
));

const pt = (value: number) => ({ value, unit: 'pt' as const });
const filler = (n: number) =>
  Array.from({ length: n }, (_, i) => `Paragraph ${i} with enough words to consume vertical space and force the document across multiple pages.`).join('\n\n');

const textOf = (v: unknown): string | undefined => (v instanceof PDFHexString || v instanceof PDFString ? v.decodeText() : undefined);

interface FoundLink {
  page: number;
  uri?: string;
  destPage?: unknown;
  contents?: string;
}

function collectLinks(pdf: PDFDocument): FoundLink[] {
  const out: FoundLink[] = [];
  pdf.getPages().forEach((page, index) => {
    for (const ref of page.node.Annots()?.asArray() ?? []) {
      const annot = pdf.context.lookup(ref, PDFDict);
      if (annot.get(PDFName.of('Subtype')) !== PDFName.of('Link')) continue;
      const dest = annot.lookup(PDFName.of('Dest'));
      const action = annot.lookup(PDFName.of('A'));
      const uri = action instanceof PDFDict ? textOf(action.get(PDFName.of('URI'))) : undefined;
      out.push({
        page: index,
        ...(uri ? { uri } : {}),
        ...(dest instanceof PDFArray ? { destPage: dest.get(0) } : {}),
        contents: textOf(annot.get(PDFName.of('Contents'))),
      });
    }
  });
  return out;
}

describe('PDF link annotations on images, design elements, and folios (#1948)', () => {
  it('emits internal #toc links on every page folio, external URI links on headers, and linked bitmap figures', async () => {
    const logo: Resource = {
      id: 'logo',
      typeId: 'figure',
      kind: 'bitmap',
      altText: 'Publisher emblem',
      link: 'https://postext.dev',
      bitmap: { fileId: 'f-logo', format: 'png', width: 80, height: 40 },
      placement: { position: 'here' },
      createdAt: 0,
      updatedAt: 0,
    };
    const config: PostextConfig = {
      page: { width: pt(360), height: pt(280), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
      header: {
        elements: [
          {
            kind: 'image',
            id: 'hdr-logo',
            resourceId: 'logo',
            placement: { anchor: { to: 'container', edge: 'bottom-left' }, size: { width: pt(24), height: pt(12) } },
          },
          {
            kind: 'text',
            id: 'hdr-site',
            content: 'Postext',
            fontSize: pt(8),
            link: 'https://postext.dev/docs',
            placement: { anchor: { to: 'container', edge: 'bottom-right' }, size: { width: 'auto', height: 'auto' } },
          },
        ],
      },
      footer: {
        elements: [
          {
            kind: 'text',
            id: 'folio',
            content: '{pageNumber}',
            fontSize: pt(9),
            link: '#toc',
            placement: { anchor: { to: 'container', edge: 'top' }, size: { width: 'auto', height: 'auto' } },
          },
        ],
      },
    };
    const markdown = `:::toc\n\n# Chapter One\n\n::resource{id="logo"}\n\n${filler(8)}\n\n# Chapter Two\n\n${filler(4)}`;
    const doc = buildDocument({ markdown, resources: [logo] }, config);
    expect(doc.pages.length).toBeGreaterThanOrEqual(2);

    const bytes = await renderToPdf(doc, {
      fontProvider,
      accessible: true,
      resourceBytes: (id) => (id === 'f-logo' ? PNG_1X1 : undefined),
    });
    const pdf = await PDFDocument.load(bytes);
    const pages = pdf.getPages();
    const all = collectLinks(pdf);

    // Every page has a header logo URI link, a header text URI link, and a folio internal link to page 0 (TOC).
    for (let i = 0; i < pages.length; i++) {
      const onPage = all.filter((l) => l.page === i);
      expect(onPage.some((l) => l.uri === 'https://postext.dev')).toBe(true);
      expect(onPage.some((l) => l.uri === 'https://postext.dev/docs')).toBe(true);
      expect(onPage.some((l) => l.destPage === pages[0]!.ref)).toBe(true);
    }

    // The embedded figure resource carries a tagged Link annotation with its alt text.
    expect(all.some((l) => l.uri === 'https://postext.dev' && l.contents?.includes('Publisher emblem'))).toBe(true);
  }, 60_000);

  it('links folios across chapters to chapter 1 TOC in multi-chapter bundles', async () => {
    const config: PostextConfig = {
      page: { width: pt(360), height: pt(260), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
      layout: { layoutType: 'single' },
      locale: 'en-us',
      footer: {
        elements: [
          {
            kind: 'text',
            id: 'folio',
            content: '{pageNumber}',
            fontSize: pt(9),
            link: '#toc',
            placement: { anchor: { to: 'container', edge: 'top' }, size: { width: 'auto', height: 'auto' } },
          },
        ],
      },
    };
    const docs = buildBundle({
      chapters: [
        { markdown: `:::toc\n\n# Chapter 1\n\nIntro.` },
        { markdown: `# Chapter 2\n\n${filler(4)}` },
      ],
      config,
    });
    const pdf = await PDFDocument.load(await renderToPdf(docs, { fontProvider }));
    const pages = pdf.getPages();
    const lastPageIdx = pages.length - 1;
    const lastPageLinks = collectLinks(pdf).filter((l) => l.page === lastPageIdx);
    expect(lastPageLinks.some((l) => l.destPage === pages[0]!.ref)).toBe(true);
  }, 60_000);
});
