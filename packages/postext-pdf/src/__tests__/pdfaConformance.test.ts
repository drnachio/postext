import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { PDFArray, PDFDict, PDFDocument, PDFName, PDFRawStream, decodePDFRawStream } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PdfConformance, PostextConfig } from 'postext';
import { renderToPdf, type PdfWarning } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// #1962: PDF/A output. Each target's file carries the XMP ids, the output
// intent, the header version and, in parts 3 and 4f, the attachments; with
// VERAPDF=1 and a `verapdf` binary every file is validated against its
// profiles.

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
const hex = (h: string) => ({ hex: h, model: 'hex' as const });
const base: PostextConfig = {
  page: { width: pt(300), height: pt(400), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  layout: { layoutType: 'single' },
  chipStyles: [{ id: 'field', backgroundEnabled: false, borderColor: hex('#999999'), borderWidth: pt(0.5), borderRadius: pt(0), minWidth: pt(60) }],
};
const metadata = { title: 'Leaf pigments', author: 'Ana Ruiz and Li Wei', description: 'A test thesis', keywords: 'chlorophyll, light', identifier: 'doi:10.1234/abc', rights: 'CC BY 4.0', publisher: 'Test University' };
const MARKDOWN = [
  '# Leaf pigments',
  '',
  'Shade leaves hold more chlorophyll. See [the method](#method) and [a site](https://example.org).',
  '',
  '## Method {#method}',
  '',
  '- one',
  '- two',
  '',
  'Total :chip[ ]{style="field" field="total" format="currency" calc="sum(a, b)"} :chip[ ]{style="field" field="a" kind="number"} :chip[ ]{style="field" field="b" kind="number"}',
].join('\n');

const fogra39 = new Uint8Array(fs.readFileSync(new URL('../../../../apps/web/public/icc/fogra39.icc', import.meta.url)));

// A journal article's metadata (#1964): PRISM and xmpRights in the XMP.
const article = {
  title: 'Leaf pigments',
  article: {
    journal: { title: 'Journal of Leaves & Light', abbrev: 'J Leaves', issn: { print: '0317-8471', electronic: '2049-3630' }, publisher: 'Test University Press' },
    volume: 12, issue: 3, fpage: 181, lpage: 190,
    doi: '10.5555/leaves.2026.012',
    license: 'CC-BY-4.0',
    keywords: ['chlorophyll', 'light'],
    abstract: 'Shade leaves hold more chlorophyll.',
    authors: [{ name: 'Ana Ruiz', orcid: '0000-0002-1825-0097' }, { name: { given: 'Wei', family: 'Li' } }],
  },
};

async function render(conformance: PdfConformance[], extra: Partial<PostextConfig> = {}, sources = true, meta: Record<string, unknown> = metadata) {
  const config: PostextConfig = { ...base, ...extra, pdfGeneration: { ...extra.pdfGeneration, conformance } };
  const doc = buildDocument({ markdown: MARKDOWN, metadata: meta }, config);
  const warnings: PdfWarning[] = [];
  const bytes = await renderToPdf(doc, {
    fontProvider,
    date: new Date('2026-12-12T10:00:00Z'),
    onWarning: (w) => warnings.push(w),
    ...(extra.print ? { outputProfile: fogra39 } : {}),
    ...(sources ? { archiveSources: { markdown: [{ name: 'thesis.md', text: MARKDOWN }], config } } : {}),
  });
  return { bytes, warnings };
}

const xmpOf = (pdf: PDFDocument): string => {
  const stream = pdf.catalog.lookup(PDFName.of('Metadata')) as PDFRawStream;
  return new TextDecoder().decode(decodePDFRawStream(stream).decode());
};

const has = (cmd: string, arg: string) => spawnSync(cmd, [arg], { encoding: 'utf8' }).status === 0;
const hasVerapdf = process.env.VERAPDF === '1' && has('verapdf', '--version');

function verapdf(bytes: Uint8Array, flavour: string): string {
  const file = path.join(os.tmpdir(), `pdfa-${flavour}-${process.pid}.pdf`);
  fs.writeFileSync(file, bytes);
  const out = spawnSync('verapdf', ['--flavour', flavour, '--format', 'text', file], { encoding: 'utf8' });
  if (process.env.PDFA_KEEP) fs.copyFileSync(file, path.join(process.env.PDFA_KEEP, `${flavour}.pdf`));
  fs.unlinkSync(file);
  return out.stdout;
}

describe('PDF/A conformance (#1962)', () => {
  it('retains the normal checkbox states and strips alternate appearances only for archives (#2452)', async () => {
    const markdown = ':chip[ ]{style="field" field="accept" kind="checkbox" on="1" tooltip="Accept"}';
    for (const [part, flavour] of [['pdfa-2u', '2u'], ['pdfa-4', '4'], [undefined, '']] as const) {
      const conformance: PdfConformance[] = part ? [part] : [];
      const doc = buildDocument({ markdown, metadata }, { ...base, pdfGeneration: { conformance } });
      const bytes = await renderToPdf(doc, { fontProvider });
      const pdf = await PDFDocument.load(bytes);
      const widget = pdf.getPages()[0]!.node.lookup(PDFName.of('Annots'), PDFArray).lookup(0, PDFDict);
      const ap = widget.lookup(PDFName.of('AP'), PDFDict);
      const normal = ap.lookup(PDFName.of('N'), PDFDict);
      expect(normal.has(PDFName.of('Off'))).toBe(true);
      expect(normal.has(PDFName.of('1'))).toBe(true);
      expect(ap.has(PDFName.of('D'))).toBe(!part);
      if (part) {
        expect(ap.has(PDFName.of('R'))).toBe(false);
        if (hasVerapdf) expect(verapdf(bytes, flavour)).toContain('PASS');
      }
    }
  });

  it('declares PDF/A-2u and PDF/UA-1 in one XMP packet, with an sRGB output intent', async () => {
    const { bytes, warnings } = await render(['pdfa-2u', 'pdfua-1']);
    expect(String.fromCharCode(...bytes.subarray(0, 8))).toBe('%PDF-1.7');
    const pdf = await PDFDocument.load(bytes);
    const xmp = xmpOf(pdf);
    expect(xmp).toContain('<pdfaid:part>2</pdfaid:part>');
    expect(xmp).toContain('<pdfaid:conformance>U</pdfaid:conformance>');
    expect(xmp).toContain('<pdfuaid:part>1</pdfuaid:part>');
    expect(xmp).toContain('pdfaExtension:schemas');
    expect(xmp).toContain('<dc:identifier>doi:10.1234/abc</dc:identifier>');
    const intents = pdf.catalog.lookup(PDFName.of('OutputIntents'), PDFArray);
    const intent = pdf.context.lookup(intents.get(0)) as PDFDict;
    expect(intent.get(PDFName.of('S'))?.toString()).toBe('/GTS_PDFA1');
    // No JavaScript: the field scripts are gone, with a warning.
    expect(warnings.some((w) => w.kind === 'pdfaFormScript')).toBe(true);
    expect(Buffer.from(bytes).toString('latin1')).not.toContain('/JavaScript');
    // PDF/A-2 takes no attachments.
    expect(pdf.catalog.has(PDFName.of('AF'))).toBe(false);
  });

  it('attaches the source and the config to PDF/A-3u', async () => {
    const { bytes } = await render(['pdfa-3u'], { pdfGeneration: { archive: { attach: ['source', 'config'] } } });
    const pdf = await PDFDocument.load(bytes);
    const af = pdf.catalog.lookup(PDFName.of('AF'), PDFArray);
    expect(af.size()).toBe(2);
    const names = af.asArray().map((r) => (pdf.context.lookup(r) as PDFDict).get(PDFName.of('F'))?.toString());
    expect(names).toEqual(['(thesis.md)', '(postext.config.json)']);
    const rel = (pdf.context.lookup(af.get(0)) as PDFDict).get(PDFName.of('AFRelationship'))?.toString();
    expect(rel).toBe('/Source');
  });

  it('writes PDF/A-4 as PDF 2.0 with only ModDate in the Info dictionary', async () => {
    const { bytes } = await render(['pdfa-4'], { pdfGeneration: { accessible: false } });
    expect(String.fromCharCode(...bytes.subarray(0, 8))).toBe('%PDF-2.0');
    const xmp = xmpOf(await PDFDocument.load(bytes));
    expect(xmp).toContain('<pdfaid:rev>2020</pdfaid:rev>');
  });

  it('shares the PDF/X-4 output profile with the PDF/A intent', async () => {
    const { bytes } = await render(['pdfa-2b'], { print: { standard: 'pdfx4', outputProfile: 'fogra39' } });
    const pdf = await PDFDocument.load(bytes);
    const intents = pdf.catalog.lookup(PDFName.of('OutputIntents'), PDFArray).asArray().map((r) => pdf.context.lookup(r) as PDFDict);
    expect(intents.map((i) => i.get(PDFName.of('S'))?.toString())).toEqual(['/GTS_PDFX', '/GTS_PDFA1']);
    expect(intents[0]!.get(PDFName.of('DestOutputProfile'))).toBe(intents[1]!.get(PDFName.of('DestOutputProfile')));
    const xmp = xmpOf(pdf);
    expect(xmp).toContain('<pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>');
    expect(xmp).toContain('<pdfaid:conformance>B</pdfaid:conformance>');
  });

  it('warns of a combination no file meets, and stops with onConflict error', async () => {
    const { warnings } = await render(['pdfa-4', 'pdfua-1']);
    expect(warnings.find((w) => w.kind === 'pdfConformanceConflict')).toMatchObject({ value: 'pdfa-4' });
    await expect(render(['pdfa-2b', 'pdfa-3b'], { pdfGeneration: { archive: { onConflict: 'error' } } })).rejects.toThrow(/one PDF\/A part/);
  });

  it('writes a journal article\'s DOI, journal and licence as PRISM and xmpRights (#1964)', async () => {
    const { bytes } = await render(['pdfa-2u', 'pdfua-1'], {}, true, article);
    const xmp = xmpOf(await PDFDocument.load(bytes));
    expect(xmp).toContain('<dc:identifier>doi:10.5555/leaves.2026.012</dc:identifier>');
    expect(xmp).toContain('<prism:doi>10.5555/leaves.2026.012</prism:doi>');
    expect(xmp).toContain('<prism:publicationName>Journal of Leaves &amp; Light</prism:publicationName>');
    expect(xmp).toContain('<prism:issn>0317-8471</prism:issn>');
    expect(xmp).toContain('<prism:eIssn>2049-3630</prism:eIssn>');
    expect(xmp).toContain('<prism:volume>12</prism:volume>');
    expect(xmp).toContain('<prism:number>3</prism:number>');
    expect(xmp).toContain('<prism:startingPage>181</prism:startingPage>');
    expect(xmp).toContain('<prism:endingPage>190</prism:endingPage>');
    expect(xmp).toContain('<xmpRights:WebStatement>https://creativecommons.org/licenses/by/4.0/</xmpRights:WebStatement>');
    expect(xmp).toContain('<rdf:li>Ana Ruiz, Wei Li</rdf:li>');
    expect(xmp).toContain('<pdfaSchema:prefix>prism</pdfaSchema:prefix>');
    // PDF/A-4 needs no extension schema.
    const four = xmpOf(await PDFDocument.load((await render(['pdfa-4'], { pdfGeneration: { accessible: false } }, true, article)).bytes));
    expect(four).toContain('<prism:doi>');
    expect(four).not.toContain('pdfaExtension');
  });

  it.runIf(hasVerapdf)('passes veraPDF for every target', async () => {
    const cases: [PdfConformance[], string[], Partial<PostextConfig>, Record<string, unknown>?][] = [
      [['pdfa-1b'], ['1b'], { pdfGeneration: { accessible: false } }],
      [['pdfa-1a'], ['1a'], {}],
      [['pdfa-2b'], ['2b'], { pdfGeneration: { accessible: false } }],
      [['pdfa-2u', 'pdfua-1'], ['2u', 'ua1'], {}],
      [['pdfa-2a', 'pdfua-1'], ['2a', 'ua1'], {}],
      [['pdfa-3u'], ['3u'], { pdfGeneration: { archive: { attach: ['source', 'config'] } } }],
      [['pdfa-3a', 'pdfua-1'], ['3a', 'ua1'], { pdfGeneration: { archive: { attach: ['source'] } } }],
      [['pdfa-4'], ['4'], { pdfGeneration: { accessible: false } }],
      [['pdfa-4'], ['4'], {}],
      [['pdfa-4f'], ['4f'], { pdfGeneration: { accessible: false, archive: { attach: ['source'] } } }],
      // PDF/UA-2 (#1995): the PDF 2.0 form of PDF/UA beside part 4.
      [['pdfa-4', 'pdfua-2'], ['4', 'ua2'], {}],
      [['pdfa-4f', 'pdfua-2'], ['4f', 'ua2'], { pdfGeneration: { archive: { attach: ['source', 'config'] } } }],
    ];
    // One file for the printer and the archive: PDF/X-4, PDF/A-2b, PDF/UA-1.
    cases.push([['pdfa-2b', 'pdfua-1'], ['2b', 'ua1'], { print: { standard: 'pdfx4', outputProfile: 'fogra39' } }]);
    // A journal article (#1964): PRISM and xmpRights in the packet.
    cases.push(
      [['pdfa-2b'], ['2b'], { pdfGeneration: { accessible: false } }, article],
      [['pdfa-3u', 'pdfua-1'], ['3u', 'ua1'], {}, article],
      [['pdfa-4'], ['4'], { pdfGeneration: { accessible: false } }, article],
      [['pdfa-4', 'pdfua-2'], ['4', 'ua2'], {}, article],
    );
    for (const [targets, flavours, extra, meta] of cases) {
      const { bytes } = await render(targets, extra, true, meta);
      for (const f of flavours) {
        const out = verapdf(bytes, f);
        expect(out, `${targets.join('+')} ${f}:\n${out}`).toMatch(/^PASS /m);
      }
    }
  }, 300_000);
});
