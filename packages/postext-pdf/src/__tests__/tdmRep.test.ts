import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { PDFDict, PDFDocument, PDFName, PDFRawStream, PDFString, decodePDFRawStream } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PdfConformance, PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// #2413: W3C TDMRep (text and data mining reservation) in the XMP packet of
// every PDF, with the extension schema PDF/A-1, 2 and 3 ask for. With
// VERAPDF=1 and a `verapdf` binary each archival file is validated.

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
const base: PostextConfig = {
  page: { width: pt(300), height: pt(400), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  layout: { layoutType: 'single' },
};
const POLICY = 'https://publisher.example.com/tdm-policy.json?v=1&lang=en';
const tdm = { reservation: 1, policy: POLICY };
const metadata = { title: 'Leaf pigments', author: 'Ana Ruiz', tdm };
// A journal article (#1964): PRISM and xmpRights beside TDMRep.
const article = {
  title: 'Leaf pigments',
  tdm,
  article: {
    journal: { title: 'Journal of Leaves', issn: { print: '0317-8471' } },
    volume: 12, fpage: 181, lpage: 190,
    doi: '10.5555/leaves.2026.012',
    license: 'CC-BY-4.0',
    authors: [{ name: 'Ana Ruiz' }],
  },
};
const MARKDOWN = '# Leaf pigments\n\nShade leaves hold more chlorophyll.\n\n## Method\n\n- one\n- two';
const fogra39 = new Uint8Array(fs.readFileSync(new URL('../../../../apps/web/public/icc/fogra39.icc', import.meta.url)));
const DATE = new Date('2026-12-12T10:00:00Z');

async function render(conformance: PdfConformance[], extra: Partial<PostextConfig> = {}, meta: Record<string, unknown> = metadata, date: Date | undefined = DATE) {
  const config: PostextConfig = { ...base, ...extra, pdfGeneration: { ...extra.pdfGeneration, conformance } };
  const doc = buildDocument({ markdown: MARKDOWN, metadata: meta }, config);
  const bytes = await renderToPdf(doc, {
    fontProvider,
    ...(date ? { date } : {}),
    onWarning: () => {},
    ...(extra.print ? { outputProfile: fogra39 } : {}),
  });
  return { bytes, pdf: await PDFDocument.load(bytes, { updateMetadata: false }) };
}

const xmpOf = (pdf: PDFDocument): string => {
  const stream = pdf.catalog.lookup(PDFName.of('Metadata')) as PDFRawStream;
  // Uncompressed, as XMP readers expect.
  expect(stream.dict.has(PDFName.of('Filter'))).toBe(false);
  return new TextDecoder().decode(decodePDFRawStream(stream).decode());
};

/** The Info `ModDate` as XMP writes a date. */
function infoModDate(pdf: PDFDocument): string | undefined {
  const info = pdf.context.lookup(pdf.context.trailerInfo.Info) as PDFDict | undefined;
  const raw = info?.lookupMaybe(PDFName.of('ModDate'), PDFString)?.decodeText();
  const m = raw && /^D:(\d{4})(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})/.exec(raw);
  return m ? `${m[1]}-${m[2]}-${m[3]}T${m[4]}:${m[5]}:${m[6]}Z` : undefined;
}
const xmpModifyDate = (xmp: string) => /<xmp:ModifyDate>([^<]+)<\/xmp:ModifyDate>/.exec(xmp)?.[1];

function expectTdm(xmp: string, policy = true): void {
  expect(xmp).toContain('xmlns:tdm="http://www.w3.org/ns/tdmrep/"');
  expect(xmp).toContain('<tdm:reservation>1</tdm:reservation>');
  if (policy) expect(xmp).toContain('<tdm:policy>https://publisher.example.com/tdm-policy.json?v=1&amp;lang=en</tdm:policy>');
  expect(xmp.match(/<tdm:reservation>/g)).toHaveLength(1);
}

/** Packets in the saved bytes: a replaced one leaves no orphan behind. */
const packets = (bytes: Uint8Array) => Buffer.from(bytes).toString('latin1').split('<x:xmpmeta').length - 1;

const has = (cmd: string, arg: string) => spawnSync(cmd, [arg], { encoding: 'utf8' }).status === 0;
const hasVerapdf = process.env.VERAPDF === '1' && has('verapdf', '--version');

function verapdf(bytes: Uint8Array, flavour: string): string {
  const file = path.join(os.tmpdir(), `tdm-${flavour}-${process.pid}.pdf`);
  fs.writeFileSync(file, bytes);
  const out = spawnSync('verapdf', ['--flavour', flavour, '--format', 'text', file], { encoding: 'utf8' });
  if (process.env.PDFA_KEEP) fs.copyFileSync(file, path.join(process.env.PDFA_KEEP, `tdm-${flavour}.pdf`));
  fs.unlinkSync(file);
  return out.stdout;
}

describe('W3C TDMRep in PDF (#2413)', () => {
  it('gives an untagged plain PDF a packet with the reservation, its dates matching the Info ModDate', async () => {
    const { pdf } = await render([], { pdfGeneration: { accessible: false } });
    const xmp = xmpOf(pdf);
    expectTdm(xmp);
    expect(xmp).toContain('<dc:title><rdf:Alt><rdf:li xml:lang="x-default">Leaf pigments</rdf:li></rdf:Alt></dc:title>');
    expect(xmpModifyDate(xmp)).toBe('2026-12-12T10:00:00Z');
    expect(infoModDate(pdf)).toBe(xmpModifyDate(xmp));
  });

  it('keeps the dates in step when the render has no date', async () => {
    const { pdf } = await render([], { pdfGeneration: { accessible: false } }, metadata, undefined);
    const xmp = xmpOf(pdf);
    expect(xmpModifyDate(xmp)).toBeDefined();
    expect(infoModDate(pdf)).toBe(xmpModifyDate(xmp));
  });

  it('adds it to the PDF/UA-1 packet of a tagged file', async () => {
    const { pdf, bytes } = await render(['pdfua-1']);
    expect(packets(bytes)).toBe(1);
    const xmp = xmpOf(pdf);
    expect(xmp).toContain('<pdfuaid:part>1</pdfuaid:part>');
    expectTdm(xmp);
    expect(xmp.match(/<xmp:ModifyDate>/g)).toHaveLength(1);
    expect(infoModDate(pdf)).toBe(xmpModifyDate(xmp));
  });

  it('adds it to the PDF/X-4 packet, whose dates stay as they were', async () => {
    const { pdf, bytes } = await render([], { print: { standard: 'pdfx4', outputProfile: 'fogra39' } });
    expect(packets(bytes)).toBe(1);
    const xmp = xmpOf(pdf);
    expect(xmp).toContain('<pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>');
    expectTdm(xmp);
    expect(xmp.match(/<xmp:ModifyDate>/g)).toHaveLength(1);
    expect(infoModDate(pdf)).toBe(xmpModifyDate(xmp));
  });

  it('declares the tdm extension schema in PDF/A-2, beside PRISM and xmpRights', async () => {
    const { pdf, bytes } = await render(['pdfa-2u', 'pdfua-1'], {}, article);
    expect(packets(bytes)).toBe(1);
    const xmp = xmpOf(pdf);
    expectTdm(xmp, false);
    expect(xmp).toContain('<pdfaSchema:prefix>tdm</pdfaSchema:prefix>');
    expect(xmp).toContain('<pdfaSchema:namespaceURI>http://www.w3.org/ns/tdmrep/</pdfaSchema:namespaceURI>');
    expect(xmp).toContain('<pdfaProperty:name>reservation</pdfaProperty:name><pdfaProperty:valueType>Integer</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category>');
    expect(xmp).toContain('<pdfaProperty:name>policy</pdfaProperty:name><pdfaProperty:valueType>URL</pdfaProperty:valueType>');
    expect(xmp).toContain('<prism:doi>10.5555/leaves.2026.012</prism:doi>');
    expect(xmp).toContain('<pdfaSchema:prefix>prism</pdfaSchema:prefix>');
    expect(xmp).toContain('<xmpRights:WebStatement>https://creativecommons.org/licenses/by/4.0/</xmpRights:WebStatement>');
    expect(infoModDate(pdf)).toBe(xmpModifyDate(xmp));
  });

  it('writes no extension schema in PDF/A-4, and nothing without a valid reservation', async () => {
    const four = xmpOf((await render(['pdfa-4'], { pdfGeneration: { accessible: false } })).pdf);
    expectTdm(four);
    expect(four).not.toContain('pdfaExtension');
    const plain = (await render([], { pdfGeneration: { accessible: false } }, { title: 'x', tdm: { reservation: 'maybe' } })).pdf;
    expect(plain.catalog.has(PDFName.of('Metadata'))).toBe(false);
    const open = xmpOf((await render(['pdfa-2b'], { pdfGeneration: { accessible: false } }, { title: 'x', tdm: { reservation: 0, policy: POLICY } })).pdf);
    expect(open).toContain('<tdm:reservation>0</tdm:reservation>');
    expect(open).not.toContain('<tdm:policy>');
  });

  it.runIf(hasVerapdf)('passes veraPDF with the reservation in every part', async () => {
    const cases: [PdfConformance[], string[], Partial<PostextConfig>, Record<string, unknown>][] = [
      [['pdfa-1b'], ['1b'], { pdfGeneration: { accessible: false } }, metadata],
      [['pdfa-2b'], ['2b'], { pdfGeneration: { accessible: false } }, metadata],
      [['pdfa-2u', 'pdfua-1'], ['2u', 'ua1'], {}, article],
      [['pdfa-3u'], ['3u'], {}, article],
      [['pdfa-4'], ['4'], { pdfGeneration: { accessible: false } }, article],
      [['pdfa-2b', 'pdfua-1'], ['2b', 'ua1'], { print: { standard: 'pdfx4', outputProfile: 'fogra39' } }, metadata],
      [['pdfua-1'], ['ua1'], {}, metadata],
    ];
    for (const [targets, flavours, extra, meta] of cases) {
      const { bytes } = await render(targets, extra, meta);
      for (const f of flavours) {
        const out = verapdf(bytes, f);
        expect(out, `${targets.join('+')} ${f}:\n${out}`).toMatch(/^PASS /m);
      }
    }
  }, 300_000);
});
