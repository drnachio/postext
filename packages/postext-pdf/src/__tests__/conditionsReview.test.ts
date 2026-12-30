import { layoutFaces } from './layoutFaces.js';
import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { PDFArray, PDFDocument, PDFRawStream, decodePDFRawStream } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);
layoutFaces({ 'EB Garamond': fontBytes });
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

// #1983: a review PDF prints every version's text, marked in the axis colour.
const config = (review: boolean): PostextConfig => ({
  conditions: {
    axes: { audience: { values: ['student', 'teacher'], color: '#c0392b' }, region: { values: ['eu', 'us'], color: '#2563eb' } },
    active: { audience: 'student', region: 'eu' },
    ...(review ? { review } : {}),
  },
});
const markdown = [
  'Call :when[nine hundred]{region=eu}:when[one eight]{region=us} for help.',
  '',
  ':::when{audience=teacher}',
  'Start with the diagram.',
  ':::',
  ':::otherwise',
  'Try the exercise first.',
  ':::',
].join('\n');

function pageContent(doc: PDFDocument, index = 0): string {
  const contents = doc.getPage(index).node.Contents();
  const refs = contents instanceof PDFArray ? contents.asArray() : [contents];
  return refs
    .map((ref) => {
      const s = doc.context.lookup(ref);
      return s instanceof PDFRawStream ? new TextDecoder('latin1').decode(decodePDFRawStream(s).decode()) : '';
    })
    .join('\n');
}

const hasPdftotext = (() => {
  try {
    execFileSync('pdftotext', ['-v'], { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
})();

const textOf = (bytes: Uint8Array): string => {
  const file = path.join(os.tmpdir(), `postext-review-${process.pid}-${Math.random().toString(36).slice(2)}.pdf`);
  fs.writeFileSync(file, bytes);
  const text = execFileSync('pdftotext', ['-raw', file, '-'], { encoding: 'utf8' }).replace(/\s+/g, ' ');
  fs.unlinkSync(file);
  return text;
};

let review: Uint8Array;
let plain: Uint8Array;
beforeAll(async () => {
  review = await renderToPdf(buildDocument({ markdown }, config(true)), { fontProvider });
  plain = await renderToPdf(buildDocument({ markdown }, config(false)), { fontProvider });
  if (process.env.POSTEXT_PDF_OUT) fs.writeFileSync(process.env.POSTEXT_PDF_OUT, review);
}, 60_000);

describe('a review of every version in the PDF', () => {
  it('paints the side bars and bands in the axes’ colours', async () => {
    const content = pageContent(await PDFDocument.load(review));
    // #c0392b and #2563eb as fill colours.
    expect(content).toMatch(/0\.75\d* 0\.22\d* 0\.1[67]\d* rg/);
    expect(content).toMatch(/0\.14\d* 0\.38\d* 0\.92\d* rg/);
    expect(pageContent(await PDFDocument.load(plain))).not.toMatch(/0\.75\d* 0\.22\d* 0\.1[67]\d* rg/);
  });

  it.skipIf(!hasPdftotext)('prints the text of every version with its labels', () => {
    const text = textOf(review);
    for (const t of ['nine hundred', 'one eight', 'Start with the diagram', 'Try the exercise first', 'region: us', 'audience: teacher']) expect(text).toContain(t);
    const one = textOf(plain);
    expect(one).toContain('nine hundred');
    expect(one).not.toContain('one eight');
    expect(one).not.toContain('diagram');
  });
});
