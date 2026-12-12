// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { buildDocument, type PostextConfig } from 'postext';
import { readArchiveReport, renderToPdf, type PdfWarning } from 'postext-pdf';
import { DEFAULT_LABELS } from '../../types/defaultLabels.js';
import { buildConformanceReport, conformanceStatus, validateCommand } from './conformanceData.js';
import { ConformanceReport, VERAPDF_DEMO_URL } from './ConformanceReport.js';

// #1996: the conformance report of the PDF tab, built from a conformant
// render read back from its bytes.

const readFileSync = readFile as (path: URL) => Uint8Array;
const fontBytes = readFileSync(new URL('../../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
// Text measured at half an em a character: the layout need not be exact.
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext() {
    return { font: '16px serif', measureText(this: { font: string }, s: string) { return { width: s.length * (Number(/(\d+(?:\.\d+)?)px/.exec(this.font)?.[1]) || 16) * 0.5 }; } };
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const MARKDOWN = '# Leaf pigments\n\nShade leaves hold more chlorophyll.\n\n- one\n- two\n';

async function conformantRender() {
  const config: PostextConfig = {
    page: { width: pt(300), height: pt(400), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
    locale: 'en-us',
    layout: { layoutType: 'single' },
    // `config` is asked for and not handed over: the writer says so.
    pdfGeneration: { conformance: ['pdfa-3u', 'pdfua-1'], archive: { attach: ['source', 'config'] } },
  };
  const doc = buildDocument({ markdown: MARKDOWN, metadata: { title: 'Leaf pigments' } }, config);
  const warnings: PdfWarning[] = [];
  const bytes = await renderToPdf(doc, {
    fontProvider: async () => new Uint8Array(fontBytes),
    date: new Date('2026-12-12T10:00:00Z'),
    onWarning: (w) => warnings.push(w),
    archiveSources: { markdown: [{ name: '01-leaf-pigments.md', text: MARKDOWN }] },
  });
  return { config, warnings, report: await readArchiveReport(bytes) };
}

describe('conformance report (#1996)', () => {
  it('reports the targets, the changes with their settings, the attachments, the XMP and the checks', async () => {
    const { config, warnings, report } = await conformantRender();
    const data = buildConformanceReport({ config, warnings, report, fileName: 'Leaf-pigments.pdf' })!;
    expect(data.declared).toEqual(['pdfa-3u', 'pdfua-1']);
    expect(data.written).toEqual(['PDF/A-3u', 'PDF/UA-1']);
    expect(data.changes).toEqual([{ payload: expect.objectContaining({ kind: 'pdfArchive', problem: 'attachmentMissing', value: 'config' }), setting: '/pdfGeneration/archive/attach' }]);
    expect(data.attachments).toEqual([expect.objectContaining({ name: '01-leaf-pigments.md', relationship: 'Source', size: MARKDOWN.length })]);
    expect(data.xmp).toContain('pdfuaid:part');
    expect(data.structure?.elements).toBeGreaterThan(2);
    expect(data.checks.filter((c) => !c.ok)).toEqual([]);
    expect(data.checks.map((c) => c.id)).toEqual(['identification', 'xmp', 'outputIntent', 'fonts', 'tagged', 'lang', 'title', 'relationship', 'encryption']);
    expect(data.command).toBe('postext pdf Leaf-pigments.postext --pdfa 3u --pdfua 1 --validate -o Leaf-pigments.pdf');
    const status = conformanceStatus(data, true);
    expect(status).toMatchObject({ read: true, validator: VERAPDF_DEMO_URL, changes: [{ problem: 'attachmentMissing', value: 'config', setting: '/pdfGeneration/archive/attach' }] });
  });

  it('lists a combination no file meets, and fails the identification of what the file left out', async () => {
    const { config, report } = await conformantRender();
    const asked = { ...config, pdfGeneration: { ...config.pdfGeneration, conformance: ['pdfa-3u' as const, 'pdfa-2b' as const] } };
    const data = buildConformanceReport({ config: asked, warnings: [], report, fileName: 'x.pdf' })!;
    expect(data.changes[0]).toMatchObject({ payload: { kind: 'pdfConformanceConflict', value: 'pdfa-2b', suggestion: 'twoPdfA' }, setting: '/pdfGeneration/conformance' });
    expect(data.checks.find((c) => c.id === 'identification')).toEqual({ id: 'identification', ok: false, detail: 'PDF/A-2b' });
  });

  it('has no report without targets', () => {
    expect(buildConformanceReport({ config: {}, warnings: [], report: undefined, fileName: 'a.pdf' })).toBeUndefined();
  });

  it('writes the validate command for the book', () => {
    expect(validateCommand('Field-notes.pdf', ['pdfa-2b'])).toBe('postext pdf Field-notes.postext --pdfa 2b --validate -o Field-notes.pdf');
    expect(validateCommand('My book.pdf', ['pdfua-1'])).toBe('postext pdf "My book.postext" --pdfua 1 --validate -o "My book.pdf"');
    expect(validateCommand('', ['pdfa-4f'])).toBe('postext pdf book.postext --pdfa 4f --validate -o book.pdf');
  });

  it('renders beside the PDF on the server', async () => {
    const { config, warnings, report } = await conformantRender();
    const data = buildConformanceReport({ config, warnings, report, fileName: 'Leaf-pigments.pdf' })!;
    const html = renderToStaticMarkup(createElement(ConformanceReport, {
      data, reading: false, unreadable: false, stale: false, chapterOnly: true, labels: DEFAULT_LABELS, locale: 'en', onClose: () => {}, onOpenSetting: () => {},
    }));
    expect(html).toContain(DEFAULT_LABELS.pdfReport);
    expect(html).toContain('Declared in the file: PDF/A-3u, PDF/UA-1');
    expect(html).toContain('01-leaf-pigments.md');
    expect(html).toContain(DEFAULT_LABELS.warningsPdfaAttachmentMissingTitle);
    expect(html).toContain('Open pdfGeneration.archive.attach');
    expect(html).toContain(data.command);
    expect(html).toContain(`href="${VERAPDF_DEMO_URL}"`);
    expect(html).toContain(DEFAULT_LABELS.pdfReportChapterOnly);
    expect(html).toContain(DEFAULT_LABELS.pdfReportShowXmp);
  });
});
