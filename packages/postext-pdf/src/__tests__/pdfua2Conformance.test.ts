import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { PDFArray, PDFDict, PDFDocument, PDFName, PDFRawStream, PDFRef, PDFString, decodePDFRawStream, type PDFObject } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument, initMathEngine } from 'postext';
import type { PdfConformance, PostextConfig, Resource } from 'postext';
import { renderToPdf, type PdfWarning } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// #1995: PDF/UA-2 (ISO 14289-2), the PDF 2.0 form of PDF/UA, alone and
// with PDF/A-4: the structure namespaces, `Title`, `FENote` with `/Ref`
// both ways, MathML as an associated file of each `Formula`, structure
// destinations, and the XMP part 2. With VERAPDF=1 and a `verapdf` binary
// the book is validated as ua2 + 4 (and 4f); a PDF/UA-1 render stays as it
// was.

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
  page: { width: pt(320), height: pt(420), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  layout: { layoutType: 'single' },
  headingStyles: [{ id: 'front', numbered: false }],
};

const resources: Resource[] = [{
  id: 't1',
  typeId: 'table',
  kind: 'table',
  caption: 'Pigments by leaf.',
  altText: 'Two leaves and their chlorophyll',
  createdAt: 0,
  updatedAt: 0,
  table: { model: { headerRowCount: 1, rows: [[{ content: 'Leaf' }, { content: 'Chlorophyll' }], [{ content: 'Shade' }, { content: '2.1' }], [{ content: 'Sun' }, { content: '1.4' }]] } },
}];

const para = 'Shade leaves hold more chlorophyll per unit of area than leaves grown in full sun, and they hold it in wider grana. ';
const MARKDOWN = [
  '# Leaf pigments',
  '',
  '# Contents {style="front" toc="false"}',
  '',
  ':::toc',
  '',
  '# Method {#method}',
  '',
  `Leaves were cut at noon.[^cut] The absorbance $A = \\varepsilon l c$ was read at two wavelengths, as :ref{id=t1} lists. ${para}`,
  '',
  '$$\\frac{a}{b} = c^2$$',
  '',
  '- one',
  '- two',
  '',
  '1. first',
  '2. second',
  '',
  '- [ ] to weigh',
  '- [x] weighed',
  '',
  '> A quoted paragraph about light.',
  '',
  '```',
  'absorbance = log10(I0 / I)',
  '```',
  '',
  '::resource{id=t1}',
  '',
  '# Results',
  '',
  `See [the method](#method) and [a site](https://example.org). ${para.repeat(2)}`,
  '',
  '[^cut]: Cut with a clean blade and kept in the dark.',
].join('\n');

const metadata = { title: 'Leaf pigments', author: 'Ana Ruiz', description: 'A test thesis' };

async function render(conformance: PdfConformance[], extra: Partial<PostextConfig> = {}) {
  const cfg: PostextConfig = { ...config, ...extra, pdfGeneration: { ...extra.pdfGeneration, conformance } };
  const doc = buildDocument({ markdown: MARKDOWN, metadata, resources }, cfg);
  const warnings: PdfWarning[] = [];
  const bytes = await renderToPdf(doc, {
    fontProvider,
    date: new Date('2026-12-12T10:00:00Z'),
    onWarning: (w) => warnings.push(w),
    archiveSources: { markdown: [{ name: 'thesis.md', text: MARKDOWN }], config: cfg },
  });
  return { bytes, warnings };
}

const xmpOf = (pdf: PDFDocument): string => {
  const stream = pdf.catalog.lookup(PDFName.of('Metadata')) as PDFRawStream;
  return new TextDecoder().decode(decodePDFRawStream(stream).decode());
};

/** Every structure element of the file, from the tree root down. */
function elements(pdf: PDFDocument): PDFDict[] {
  const root = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
  const out: PDFDict[] = [];
  const walk = (obj: PDFObject | undefined): void => {
    const v = obj instanceof PDFRef ? pdf.context.lookup(obj) : obj;
    if (v instanceof PDFArray) v.asArray().forEach(walk);
    else if (v instanceof PDFDict && v.get(PDFName.of('S'))) {
      out.push(v);
      walk(v.get(PDFName.of('K')));
    }
  };
  walk(root.get(PDFName.of('K')));
  return out;
}
const typeOf = (d: PDFDict) => d.get(PDFName.of('S'))?.toString().slice(1);
const nsUri = (pdf: PDFDocument, d: PDFDict) => (pdf.context.lookup(d.get(PDFName.of('NS'))) as PDFDict | undefined)?.lookup(PDFName.of('NS'), PDFString).decodeText();

const has = (cmd: string, arg: string) => spawnSync(cmd, [arg], { encoding: 'utf8' }).status === 0;
const hasVerapdf = process.env.VERAPDF === '1' && has('verapdf', '--version');

function verapdf(bytes: Uint8Array, flavour: string): string {
  const file = path.join(os.tmpdir(), `pdfua2-${flavour}-${process.pid}.pdf`);
  fs.writeFileSync(file, bytes);
  const out = spawnSync('verapdf', ['--flavour', flavour, '--format', 'text', file], { encoding: 'utf8' });
  if (process.env.PDFA_KEEP) fs.copyFileSync(file, path.join(process.env.PDFA_KEEP, `ua2-${flavour}.pdf`));
  fs.unlinkSync(file);
  return out.stdout;
}

beforeAll(async () => {
  await initMathEngine();
}, 60_000);

describe('PDF/UA-2 (#1995)', () => {
  it('writes PDF 2.0 with pdfuaid part 2 beside PDF/A-4', async () => {
    const { bytes, warnings } = await render(['pdfa-4', 'pdfua-2']);
    expect(warnings.filter((w) => w.kind === 'pdfConformanceConflict')).toEqual([]);
    expect(String.fromCharCode(...bytes.subarray(0, 8))).toBe('%PDF-2.0');
    const xmp = xmpOf(await PDFDocument.load(bytes));
    expect(xmp).toContain('<pdfaid:part>4</pdfaid:part>');
    expect(xmp).toContain('<pdfuaid:part>2</pdfuaid:part>');
    expect(xmp).toContain('<pdfuaid:rev>2024</pdfuaid:rev>');
    // Alone, too.
    const alone = await render(['pdfua-2']);
    expect(String.fromCharCode(...alone.bytes.subarray(0, 8))).toBe('%PDF-2.0');
    expect(xmpOf(await PDFDocument.load(alone.bytes))).toContain('<pdfuaid:part>2</pdfuaid:part>');
  }, 60_000);

  it('puts every element in a structure namespace, the document in PDF 2.0\'s', async () => {
    const pdf = await PDFDocument.load((await render(['pdfua-2'])).bytes);
    const root = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
    const uris = root.lookup(PDFName.of('Namespaces'), PDFArray).asArray().map((r) => (pdf.context.lookup(r) as PDFDict).lookup(PDFName.of('NS'), PDFString).decodeText());
    expect(uris).toEqual(['http://iso.org/pdf2/ssn', 'http://iso.org/pdf/ssn', 'http://www.w3.org/1998/Math/MathML']);
    const els = elements(pdf);
    expect(typeOf(els[0]!)).toBe('Document');
    expect(nsUri(pdf, els[0]!)).toBe('http://iso.org/pdf2/ssn');
    for (const el of els) expect(nsUri(pdf, el)).toBeDefined();
    // PDF 1.7's own types stay in its namespace.
    const toc = els.find((e) => typeOf(e) === 'TOC')!;
    expect(nsUri(pdf, toc)).toBe('http://iso.org/pdf/ssn');
  }, 60_000);

  it('tags the title, the footnote and the formulas as PDF 2.0 reads them', async () => {
    const pdf = await PDFDocument.load((await render(['pdfua-2'])).bytes);
    const els = elements(pdf);
    const types = els.map(typeOf);
    expect(types.filter((t) => t === 'Title')).toHaveLength(1);
    expect(types).not.toContain('Note');
    const note = els.find((e) => typeOf(e) === 'FENote')!;
    const attrs = note.lookup(PDFName.of('A'), PDFDict);
    expect(attrs.get(PDFName.of('O'))).toEqual(PDFName.of('FENote'));
    expect(attrs.get(PDFName.of('NoteType'))).toEqual(PDFName.of('Footnote'));
    // Its number is its label.
    const kids = note.lookup(PDFName.of('K'), PDFArray).asArray().map((k) => pdf.context.lookup(k));
    expect(kids.filter((k): k is PDFDict => k instanceof PDFDict && !!k.get(PDFName.of('S'))).map(typeOf)).toEqual(['Lbl']);
    // The note and its marker refer to each other.
    const cites = note.lookup(PDFName.of('Ref'), PDFArray).asArray();
    expect(cites).toHaveLength(1);
    const marker = pdf.context.lookup(cites[0]) as PDFDict;
    expect(typeOf(marker)).toBe('Link');
    expect(marker.lookup(PDFName.of('Ref'), PDFArray).asArray().map((r) => pdf.context.lookup(r))).toContain(note);
    // Each formula carries its MathML.
    const formulas = els.filter((e) => typeOf(e) === 'Formula');
    expect(formulas.length).toBeGreaterThanOrEqual(2);
    for (const f of formulas) {
      const spec = pdf.context.lookup(f.lookup(PDFName.of('AF'), PDFArray).get(0)) as PDFDict;
      expect(spec.get(PDFName.of('AFRelationship'))).toEqual(PDFName.of('Supplement'));
      const file = pdf.context.lookup(spec.lookup(PDFName.of('EF'), PDFDict).get(PDFName.of('F'))) as PDFRawStream;
      expect(file.dict.get(PDFName.of('Subtype'))).toEqual(PDFName.of('application/mathml+xml'));
      expect(new TextDecoder().decode(decodePDFRawStream(file).decode())).toMatch(/^<math xmlns="http:\/\/www.w3.org\/1998\/Math\/MathML"/);
    }
    // Every contents entry names its target.
    for (const toci of els.filter((e) => typeOf(e) === 'TOCI')) expect(toci.get(PDFName.of('Ref'))).toBeInstanceOf(PDFArray);
    // Lists with labels never say `None`.
    for (const l of els.filter((e) => typeOf(e) === 'L')) {
      expect(l.lookup(PDFName.of('A'), PDFDict).get(PDFName.of('ListNumbering'))).not.toEqual(PDFName.of('None'));
    }
  }, 60_000);

  it('lands every link and outline entry on an element (structure destinations)', async () => {
    const pdf = await PDFDocument.load((await render(['pdfua-2'])).bytes);
    let gotos = 0;
    for (const page of pdf.getPages()) {
      for (const ref of page.node.Annots()?.asArray() ?? []) {
        const annot = pdf.context.lookup(ref) as PDFDict;
        expect(annot.has(PDFName.of('Dest'))).toBe(false);
        const action = annot.lookup(PDFName.of('A'), PDFDict);
        if (action.get(PDFName.of('S'))?.toString() !== '/GoTo') continue;
        gotos++;
        const sd = action.lookup(PDFName.of('SD'), PDFArray);
        expect((pdf.context.lookup(sd.get(0)) as PDFDict).get(PDFName.of('Type'))).toEqual(PDFName.of('StructElem'));
      }
    }
    expect(gotos).toBeGreaterThan(0);
    const outlines = pdf.catalog.lookup(PDFName.of('Outlines'), PDFDict);
    const first = outlines.lookup(PDFName.of('First'), PDFDict);
    expect(first.lookup(PDFName.of('A'), PDFDict).get(PDFName.of('SD'))).toBeInstanceOf(PDFArray);
  }, 60_000);

  it('leaves the MathML out of a PDF/A-4 file, which takes no attachment', async () => {
    const four = await PDFDocument.load((await render(['pdfa-4', 'pdfua-2'])).bytes);
    expect(elements(four).filter((e) => typeOf(e) === 'Formula').every((f) => !f.has(PDFName.of('AF')))).toBe(true);
    const fourF = await PDFDocument.load((await render(['pdfa-4f', 'pdfua-2'])).bytes);
    expect(elements(fourF).filter((e) => typeOf(e) === 'Formula').every((f) => f.has(PDFName.of('AF')))).toBe(true);
  }, 60_000);

  it('falls back to PDF/UA-1 on an earlier PDF/A part or PDF/X, with a warning', async () => {
    const { bytes, warnings } = await render(['pdfa-2a', 'pdfua-2']);
    expect(warnings.find((w) => w.kind === 'pdfConformanceConflict')).toMatchObject({ value: 'pdfua-2' });
    expect(String.fromCharCode(...bytes.subarray(0, 8))).toBe('%PDF-1.7');
    const pdf = await PDFDocument.load(bytes);
    expect(xmpOf(pdf)).toContain('<pdfuaid:part>1</pdfuaid:part>');
    expect(elements(pdf).map(typeOf)).toContain('Note');
    await expect(render(['pdfa-3u', 'pdfua-2'], { pdfGeneration: { archive: { onConflict: 'error' } } })).rejects.toThrow(/PDF\/UA-2 is PDF 2.0/);
  }, 60_000);

  it('keeps a PDF/UA-1 file as it was: no namespaces, Note, page destinations', async () => {
    const pdf = await PDFDocument.load((await render(['pdfua-1'])).bytes);
    expect(pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict).has(PDFName.of('Namespaces'))).toBe(false);
    const els = elements(pdf);
    expect(els.some((e) => e.has(PDFName.of('NS')) || e.has(PDFName.of('Ref')) || e.has(PDFName.of('AF')))).toBe(false);
    expect(els.map(typeOf)).toContain('Note');
    expect(els.map(typeOf)).not.toContain('Title');
    expect(xmpOf(pdf)).toContain('<pdfuaid:part>1</pdfuaid:part>');
  }, 60_000);

  it.runIf(hasVerapdf)('passes veraPDF as ua2 + 4 and ua2 + 4f', async () => {
    const cases: [PdfConformance[], string[], Partial<PostextConfig>][] = [
      [['pdfa-4', 'pdfua-2'], ['ua2', '4'], {}],
      [['pdfa-4f', 'pdfua-2'], ['ua2', '4f'], { pdfGeneration: { archive: { attach: ['source'] } } }],
      [['pdfua-2'], ['ua2'], {}],
    ];
    for (const [targets, flavours, extra] of cases) {
      const { bytes } = await render(targets, extra);
      for (const f of flavours) {
        const out = verapdf(bytes, f);
        expect(out, `${targets.join('+')} ${f}:\n${out}`).toMatch(/^PASS /m);
      }
    }
  }, 300_000);
});
