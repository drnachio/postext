import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFRef, PDFString, type PDFObject } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument, initMathEngine } from 'postext';
import type { PdfConformance, PdfFormulaMathML, PostextConfig } from 'postext';
import { renderToPdf, type PdfWarning } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// #1976: where a PDF/UA-2 file carries each formula's MathML
// (`pdfGeneration.formulaMathML`): an associated file, MathML structure
// elements under the `Formula`, or nowhere (the /Alt only); a PDF/UA-1
// file never, with a warning when it was asked for. With VERAPDF=1 and a
// `verapdf` binary every mode is validated as ua2, ua2 + 4 and ua2 + 4f.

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

const para = 'Shade leaves hold more chlorophyll per unit of area than leaves grown in full sun, and they hold it in wider grana. ';
const MARKDOWN = [
  '# Leaf pigments',
  '',
  `The absorbance $A = \\varepsilon l c$ was read at two wavelengths, and $\\sqrt{x^2+1} < 3.5$ held. ${para}`,
  '',
  '$$\\frac{a}{b} = c^2$$',
  '',
  '$$\\sum_{i=1}^{n} x_i \\neq \\mathbf{v}$$',
].join('\n');

const metadata = { title: 'Leaf pigments', author: 'Ana Ruiz', description: 'A test thesis' };

async function render(conformance: PdfConformance[], formulaMathML?: PdfFormulaMathML, extra: Partial<PostextConfig> = {}) {
  const cfg: PostextConfig = { ...config, ...extra, pdfGeneration: { ...extra.pdfGeneration, conformance, ...(formulaMathML ? { formulaMathML } : {}) } };
  const doc = buildDocument({ markdown: MARKDOWN, metadata }, cfg);
  const warnings: PdfWarning[] = [];
  const bytes = await renderToPdf(doc, {
    fontProvider,
    date: new Date('2026-12-12T10:00:00Z'),
    onWarning: (w) => warnings.push(w),
    archiveSources: { markdown: [{ name: 'thesis.md', text: MARKDOWN }], config: cfg },
  });
  return { bytes, warnings };
}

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
  const file = path.join(os.tmpdir(), `mathml-${flavour}-${process.pid}.pdf`);
  fs.writeFileSync(file, bytes);
  const out = spawnSync('verapdf', ['--flavour', flavour, '--format', process.env.VERAPDF_FORMAT ?? 'text', file], { encoding: 'utf8' });
  if (process.env.PDFA_KEEP) fs.copyFileSync(file, path.join(process.env.PDFA_KEEP, `mathml-${process.env.PDFA_TAG ?? ''}${flavour}.pdf`));
  fs.unlinkSync(file);
  return out.stdout;
}

const formulas = (pdf: PDFDocument) => elements(pdf).filter((e) => typeOf(e) === 'Formula');
const kidsOf = (pdf: PDFDocument, d: PDFDict): PDFDict[] => {
  const k = d.get(PDFName.of('K'));
  const v = k instanceof PDFRef ? pdf.context.lookup(k) : k;
  const list = v instanceof PDFArray ? v.asArray() : v ? [v] : [];
  return list.map((x) => (x instanceof PDFRef ? pdf.context.lookup(x) : x)).filter((x): x is PDFDict => x instanceof PDFDict && !!x.get(PDFName.of('S')));
};
const text = (o: PDFObject | undefined) => (o instanceof PDFHexString || o instanceof PDFString ? o.decodeText() : undefined);
const actualText = (d: PDFDict) => text(d.lookup(PDFName.of('ActualText')));

beforeAll(async () => {
  await initMathEngine();
}, 60_000);

describe('formulaMathML (#1976)', () => {
  it('writes the MathML as an associated file by default, none under PDF/A-4', async () => {
    const pdf = await PDFDocument.load((await render(['pdfua-2'])).bytes);
    expect(formulas(pdf).length).toBe(4);
    for (const f of formulas(pdf)) {
      expect(f.has(PDFName.of('AF'))).toBe(true);
      expect(kidsOf(pdf, f)).toEqual([]);
    }
    const four = await PDFDocument.load((await render(['pdfa-4', 'pdfua-2'])).bytes);
    expect(formulas(four).every((f) => !f.has(PDFName.of('AF')) && kidsOf(four, f).length === 0)).toBe(true);
    // PDF/A-4f lists the files in the EmbeddedFiles tree it requires.
    const fourF = await PDFDocument.load((await render(['pdfa-4f', 'pdfua-2'])).bytes);
    const tree = fourF.catalog.lookup(PDFName.of('Names'), PDFDict).lookup(PDFName.of('EmbeddedFiles'), PDFDict);
    const names = tree.lookup(PDFName.of('Names'), PDFArray).asArray().filter((_, i) => i % 2 === 0).map((n) => text(n));
    expect(names).toEqual(['formula-1.mml', 'formula-2.mml', 'formula-3.mml', 'formula-4.mml']);
  }, 60_000);

  it('writes MathML structure elements under each Formula with structure', async () => {
    const { bytes, warnings } = await render(['pdfua-2'], 'structure');
    expect(warnings.filter((w) => w.kind === 'pdfConformanceConflict')).toEqual([]);
    const pdf = await PDFDocument.load(bytes);
    const ml = 'http://www.w3.org/1998/Math/MathML';
    for (const f of formulas(pdf)) {
      expect(f.has(PDFName.of('AF'))).toBe(false);
      expect(f.lookup(PDFName.of('Alt'))).toBeDefined();
      const [math, ...rest] = kidsOf(pdf, f);
      expect(rest).toEqual([]);
      expect(typeOf(math!)).toBe('math');
      expect(nsUri(pdf, math!)).toBe(ml);
    }
    // The display fraction: math > mrow > mfrac(mi a, mi b), mo =, msup(mi c, mn 2).
    const frac = formulas(pdf).map((f) => kidsOf(pdf, f)[0]!).find((m) => m.has(PDFName.of('A')) && !!m.lookup(PDFName.of('A'), PDFDict).get(PDFName.of('display')))!;
    const attrs = frac.lookup(PDFName.of('A'), PDFDict);
    expect(attrs.get(PDFName.of('O'))).toEqual(PDFName.of('NSO'));
    expect(text(attrs.lookup(PDFName.of('display')))).toBe('block');
    const row = kidsOf(pdf, frac)[0]!;
    expect(typeOf(row)).toBe('mrow');
    const terms = kidsOf(pdf, row);
    expect(terms.map(typeOf)).toEqual(['mfrac', 'mo', 'msup']);
    expect(kidsOf(pdf, terms[0]!).map(actualText)).toEqual(['a', 'b']);
    expect(actualText(terms[1]!)).toBe('=');
    expect(kidsOf(pdf, terms[2]!).map((k) => [typeOf(k), actualText(k)])).toEqual([['mi', 'c'], ['mn', '2']]);
    // Every MathML element is in the MathML namespace, and none owns content.
    const mathEls = elements(pdf).filter((e) => nsUri(pdf, e) === ml);
    expect(mathEls.length).toBeGreaterThan(20);
    for (const e of mathEls) {
      const k = e.lookup(PDFName.of('K'));
      for (const x of k instanceof PDFArray ? k.asArray() : []) expect(pdf.context.lookup(x)).toBeInstanceOf(PDFDict);
      expect(k === undefined || k instanceof PDFArray).toBe(true);
    }
    // The TeX stays out: no annotation element.
    expect(mathEls.map(typeOf)).not.toContain('annotation');
  }, 60_000);

  it('writes structure elements for associated under PDF/A-4, with a warning', async () => {
    const { bytes, warnings } = await render(['pdfa-4', 'pdfua-2'], 'associated');
    expect(warnings.find((w) => w.kind === 'pdfConformanceConflict')).toMatchObject({ value: 'associated' });
    const pdf = await PDFDocument.load(bytes);
    expect(formulas(pdf).every((f) => !f.has(PDFName.of('AF')) && typeOf(kidsOf(pdf, f)[0]!) === 'math')).toBe(true);
  }, 60_000);

  it('keeps the /Alt only with none', async () => {
    const pdf = await PDFDocument.load((await render(['pdfua-2'], 'none')).bytes);
    for (const f of formulas(pdf)) {
      expect(f.has(PDFName.of('AF'))).toBe(false);
      expect(kidsOf(pdf, f)).toEqual([]);
      expect(f.lookup(PDFName.of('Alt'))).toBeDefined();
    }
  }, 60_000);

  it('writes no MathML in a PDF/UA-1 file and warns when it was asked for', async () => {
    for (const mode of ['associated', 'structure'] as const) {
      const { bytes, warnings } = await render(['pdfua-1'], mode);
      expect(warnings.find((w) => w.kind === 'pdfConformanceConflict')).toMatchObject({ value: mode });
      expect(JSON.stringify(warnings.find((w) => w.kind === 'pdfConformanceConflict'))).toMatch(/formulaMathML \\"/);
      const pdf = await PDFDocument.load(bytes);
      expect(formulas(pdf).every((f) => !f.has(PDFName.of('AF')) && kidsOf(pdf, f).length === 0)).toBe(true);
    }
    // `auto` and `none` ask for nothing: no warning.
    for (const mode of ['auto', 'none'] as const) {
      const { warnings } = await render(['pdfua-1'], mode);
      expect(warnings.filter((w) => w.kind === 'pdfConformanceConflict')).toEqual([]);
    }
  }, 60_000);

  it('stops the export with onConflict error', async () => {
    await expect(render(['pdfua-1'], 'structure', { pdfGeneration: { archive: { onConflict: 'error' } } })).rejects.toThrow(/only a PDF\/UA-2 file carries MathML/);
  }, 60_000);

  it.runIf(hasVerapdf)('passes veraPDF in every mode as ua2, ua2 + 4 and ua2 + 4f', async () => {
    // PDF/A-4f needs an embedded file: with no MathML file the book's
    // Markdown is attached.
    const attach: Partial<PostextConfig> = { pdfGeneration: { archive: { attach: ['source'] } } };
    const cases: [PdfConformance[], string[]][] = [
      [['pdfua-2'], ['ua2']],
      [['pdfa-4', 'pdfua-2'], ['ua2', '4']],
      [['pdfa-4f', 'pdfua-2'], ['ua2', '4f']],
    ];
    for (const mode of ['associated', 'structure', 'none'] as const) {
      for (const [targets, flavours] of cases) {
        const { bytes } = await render(targets, mode, targets.includes('pdfa-4f') && mode !== 'associated' ? attach : {});
        for (const f of flavours) {
          const out = verapdf(bytes, f);
          expect(out, `${mode} ${targets.join('+')} ${f}:\n${out}`).toMatch(/^PASS /m);
        }
      }
    }
  }, 600_000);
});
