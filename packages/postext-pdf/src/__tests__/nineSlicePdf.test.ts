import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { PDFArray, PDFDocument, PDFRawStream, decodePDFRawStream } from 'pdf-lib';
import { buildDocument, type PostextConfig, type Resource } from 'postext';
import { renderToPdf } from '../index.js';

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext() {
    return { font: '', measureText: (s: string) => ({ width: s.length * 6, fontBoundingBoxAscent: 9, fontBoundingBoxDescent: 3 }) };
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });

// Opaque 2x1 RGB PNG (no alpha SMask, so it embeds as a single /Subtype /Image XObject).
const TINY_PNG = Uint8Array.from(
  Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAC0lEQVR4nGNgAAMAAAcAAbKGrPQAAAAASUVORK5CYII=',
    'base64',
  ),
);

function pageContentStream(pdfDoc: PDFDocument, pageIndex: number): string {
  const page = pdfDoc.getPage(pageIndex);
  const contents = page.node.Contents();
  const refs = contents instanceof PDFArray ? contents.asArray() : [contents];
  const chunks: string[] = [];
  for (const ref of refs) {
    const stream = pdfDoc.context.lookup(ref);
    if (stream instanceof PDFRawStream) {
      chunks.push(new TextDecoder('latin1').decode(decodePDFRawStream(stream).decode()));
    }
  }
  return chunks.join('\n');
}

describe('nine-slice image rendering in PDF (#2310)', () => {
  it('embeds the single image XObject once and emits 9 clipped patch draws for fit: slice', async () => {
    const resources: Resource[] = [{
      id: 'border',
      typeId: 'figure',
      kind: 'bitmap',
      createdAt: 0,
      updatedAt: 0,
      bitmap: { fileId: 'border.png', format: 'png', width: 120, height: 40, resolution: 72 },
      altText: '',
    }];
    const config: PostextConfig = {
      locale: 'en',
      page: { dpi: 72 },
      pageTemplates: [{
        id: 'sliced',
        area: 'trim',
        header: false,
        footer: false,
        decoration: {
          elements: [{
            id: 'panel',
            kind: 'image',
            resourceId: 'border',
            fit: 'slice',
            slice: { top: pt(10), right: pt(10), bottom: pt(10), left: pt(10) },
            placement: {
              anchor: { to: 'page', edge: 'top-left' },
              offset: { x: pt(30), y: pt(30) },
              size: { width: pt(120), height: pt(80) },
            },
          }],
        },
        frames: [{ name: 'copy', width: pt(110), placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(35), y: pt(55) } } }],
      }],
    };
    const doc = buildDocument({ markdown: '::::page{template="sliced"}\n\n:::frame{slot="copy"}\nTest\n:::\n\n::::\n', resources }, config);
    const bytes = await renderToPdf(doc, {
      fontProvider,
      accessible: false,
      resourceBytes: (id) => (id === 'border.png' ? TINY_PNG : undefined),
    });
    const rawText = new TextDecoder('latin1').decode(bytes);
    expect(rawText.startsWith('%PDF-')).toBe(true);
    // Single image XObject embedded once, drawn 9 times inside clipped rectangles.
    const xobjCount = (rawText.match(/\/Subtype\s+\/Image/g) ?? []).length;
    expect(xobjCount).toBe(1);
    const pdfDoc = await PDFDocument.load(bytes);
    const ops = pageContentStream(pdfDoc, 0);
    const doCount = (ops.match(/\/[A-Za-z0-9_-]+\s+Do\b/g) ?? []).length;
    expect(doCount).toBe(9);
  });
});
