import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFRef, PDFString } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// #1988: a glossary in the tagged PDF. An abbreviation's short form is a
// `Span` with its expansion as `/E`; the list is an `L` with an `LI` per
// entry, the headword its `Lbl`, the definition its `LBody`.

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

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config: PostextConfig = {
  page: { width: pt(360), height: pt(420), margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) } },
  layout: { layoutType: 'single' },
  locale: 'en-us',
};

const book = `:::terms
pdfua:
  short: PDF/UA
  long: PDF for Universal Accessibility
  description: The ISO standard for accessible PDF.
kerning:
  term: kerning
  description: The space between a pair of letters.
:::

# Tagging

We tag for :gls{pdfua}. Later uses read :gls{pdfua} in short, and :gls{kerning} is defined.

# Glossary

:::glossary
`;

interface Elem { type: string; kids: Elem[]; e?: string; content: boolean }

const textOf = (v: unknown): string | undefined => (v instanceof PDFHexString || v instanceof PDFString ? v.decodeText() : undefined);

function readElem(pdf: PDFDocument, ref: PDFRef): Elem {
  const dict = pdf.context.lookup(ref, PDFDict);
  const e = textOf(dict.get(PDFName.of('E')));
  const elem: Elem = { type: (dict.get(PDFName.of('S')) as PDFName).decodeText(), kids: [], content: false, ...(e !== undefined ? { e } : {}) };
  const k = dict.get(PDFName.of('K'));
  for (const kid of k instanceof PDFArray ? k.asArray() : k ? [k] : []) {
    if (kid instanceof PDFRef) elem.kids.push(readElem(pdf, kid));
    else elem.content = true;
  }
  return elem;
}

const all = (e: Elem): Elem[] => [e, ...e.kids.flatMap(all)];

let bytes: Uint8Array;
let root: Elem;

beforeAll(async () => {
  const doc = buildDocument({ markdown: book, metadata: { title: 'Glossary book' } }, config);
  bytes = await renderToPdf(doc, { fontProvider });
  const pdf = await PDFDocument.load(bytes);
  const treeRoot = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
  root = readElem(pdf, (treeRoot.get(PDFName.of('K')) as PDFArray).get(0) as PDFRef);
}, 60_000);

describe('glossary semantics in the tagged PDF (#1988)', () => {
  it('gives an abbreviation\'s short form its expansion', () => {
    const spans = all(root).filter((e) => e.type === 'Span' && e.e !== undefined);
    // The first use spells the long form out; the later one is the short form.
    expect(spans).toHaveLength(1);
    expect(spans[0]!.e).toBe('PDF for Universal Accessibility');
    expect(spans[0]!.content).toBe(true);
  });

  it('tags the list as L › LI › Lbl + LBody', () => {
    const lists = all(root).filter((e) => e.type === 'L');
    expect(lists).toHaveLength(1);
    const items = lists[0]!.kids;
    expect(items).toHaveLength(2);
    for (const item of items) {
      expect(item.type).toBe('LI');
      expect(item.kids.map((k) => k.type)).toEqual(['Lbl', 'LBody']);
      // The headword's words are read in the label, the definition in the body.
      expect(item.kids.every((k) => k.content)).toBe(true);
    }
  });

  const hasVerapdf = process.env.VERAPDF === '1' && spawnSync('verapdf', ['--version'], { encoding: 'utf8' }).status === 0;
  it.skipIf(!hasVerapdf)('passes veraPDF (PDF/UA-1)', () => {
    const file = path.join(os.tmpdir(), `postext-glossary-ua-${process.pid}.pdf`);
    fs.writeFileSync(file, bytes);
    const out = spawnSync('verapdf', ['--flavour', 'ua1', '--format', 'text', file], { encoding: 'utf8' });
    fs.unlinkSync(file);
    expect(out.stdout).toMatch(/^PASS /m);
  }, 120_000);
});
