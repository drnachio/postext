import { beforeEach, expect, it, vi } from 'vitest';
import type { PostextConfig, Resource, VDTDocument } from 'postext';
import type { PrintPdfInput, PrintedPdf } from 'postext/worker';
import type { BookPlan, Chapter } from '../../book/types.js';
import type { LayoutSource } from '../../context/SandboxContext/hooks.js';
import { pdfWarningOf } from './nativePdf.js';
import { buildPdfResourceBytes } from './pdfResourceBytes.js';
import { previewPdf } from './previewPdf.js';
import { pdfCheckData } from './usePdfCheck.js';
import { preflightScope } from '../../print/preflightScope.js';
import { supplyPictureFonts } from './pictureFonts.js';

const stored = vi.hoisted(() => new Map<string, Uint8Array>());
const provider = vi.hoisted(() => vi.fn());
vi.mock('../../storage/blobStore.js', () => ({
  getBlob: async (id: string) => stored.has(id) ? { bytes: stored.get(id) } : null,
}));
vi.mock('../../controls/media/svgFontProvider.js', () => ({
  sandboxSvgFontProvider: () => provider,
  withholdNonRedistributable: (name: string) => name === 'Private',
}));

beforeEach(() => { stored.clear(); provider.mockReset(); });

it('keeps the original and a usable alternative under distinct IDs', async () => {
  const sources = ['original.tiff', 'screen.png', 'master.pdf', 'map.svg', 'poster.png'];
  sources.forEach((name, i) => stored.set(name, Uint8Array.of(i)));
  const resources = [
    { kind: 'bitmap', bitmap: { printFileId: sources[0], fileId: sources[1] } },
    { kind: 'svg', svg: { pdfFileId: sources[2], fileId: sources[3] } },
    { kind: 'video', video: { poster: { fileId: sources[4] } } },
  ] as Resource[];
  const result = await buildPdfResourceBytes(resources, {}, true);
  expect(result.bytes).toEqual(stored);
  expect(result.previews.size).toBe(0);
  const proof = await buildPdfResourceBytes(resources, { diagramStyle: { singleInk: true } }, true);
  expect(proof.bytes.has('map.svg')).toBe(true);
  expect(proof.bytes.has('master.pdf')).toBe(false);
  const reference = await buildPdfResourceBytes(resources, {});
  expect(reference.bytes.get('screen.png')).toEqual(Uint8Array.of(0));
  expect(reference.previews.get('screen.png')).toEqual(Uint8Array.of(1));
  expect(reference.bytes.get('map.svg')).toEqual(Uint8Array.of(2));
});

it('adds picture-only faces without changing stored SVG bytes or borrowing a private font', async () => {
  const image = '<svg xmlns="http://www.w3.org/2000/svg"><text font-family="Body">body</text>' +
    '<text font-family="Private">secret</text><text font-family="Other">à</text></svg>';
  const bytes = new TextEncoder().encode(image);
  const files = new Map([['drawing', bytes]]);
  const picture = { kind: 'svg', svg: { fileId: 'drawing' } } as Resource;
  provider.mockResolvedValue(Uint8Array.of(0x77, 0x4f, 0x46, 0x32, 1, 2, 3, 4));
  await supplyPictureFonts([picture, picture], files, ['BODY']);
  expect(provider).toHaveBeenCalledOnce();
  expect(provider.mock.calls[0]?.[0]).toBe('Other');
  expect(new TextDecoder().decode(files.get('drawing'))).toContain('@font-face');
  expect(new TextDecoder().decode(bytes)).toBe(image);
});

it('delivers structured glyph, image and archive checks without interpreting English messages', () => {
  const base = { source: null, page: null, message: 'detail', severity: 'warning' as const };
  const face = { family: 'Book', style: 'italic', weight: 600, characters: ['雪', '❄'] };
  expect(pdfWarningOf({ ...base, code: 'missingGlyph', details: face })).toEqual({
    kind: 'missingGlyph', ...face, message: 'detail',
  });
  expect(pdfWarningOf({ ...base, code: 'missingImage', page: 4, details: { fileId: 'page:1', resourceId: 'photo' } }))
    .toEqual({ kind: 'missingImage', pageIndex: 4, fileId: 'page:1', resourceId: 'photo' });
  expect(pdfWarningOf({ ...base, code: 'pdfaAttachmentMissing', details: { value: 'source' } }))
    .toEqual({ kind: 'pdfaAttachmentMissing', value: 'source', message: 'detail' });
});

function setup() {
  const chapters: Chapter[] = ['One', 'Two'].map((title, i) => ({
    id: String(i), title, markdown: `# ${title}`, createdAt: 0, updatedAt: 0,
  }));
  const plan = { chapters: [{ continuation: { pageIndexOffset: 3 } }, {}] } as BookPlan;
  const document = { pages: [{}, {}] } as VDTDocument;
  const bytes = Uint8Array.of(37, 80, 68, 70);
  const printPdf = vi.fn(async (_input: PrintPdfInput): Promise<PrintedPdf> => ({
    bytes, document, pages: 2, exportDiagnostics: [], diagnostics: [],
  }));
  const worker = { build: vi.fn(), warm: vi.fn(), printPdf };
  const authored: PostextConfig = { pdfGeneration: { archive: { attach: ['source'] } } };
  const job = {
    plan, chapters, worker, resources: [], chapter: null, config: {}, authored,
    current: () => true, pdfWorker: vi.fn(), onProgress: vi.fn(), onComposed: vi.fn(),
    onRender: vi.fn(), onWarning: vi.fn(),
  };
  return { job, document, bytes, printPdf };
}

it('uses the print report without a second composition or a transfer of the book', async () => {
  const { job, bytes, printPdf } = setup();
  const checks: NonNullable<PrintedPdf['checks']> = {
    pageNumbers: [12, 13], pageIndexOffset: 3,
    issues: [
      { kind: 'rgbImage', fileId: 'original', converted: true, severity: 'info', pageIndex: 3 },
      { kind: 'rgbImage', fileId: 'original', converted: true, severity: 'info', pageIndex: 4 },
      { kind: 'lowImageResolution', fileId: 'photo', ppi: 72, minimum: 300, severity: 'critical',
        pageIndex: 4, sourceStart: 51, sourceEnd: 58, rect: { x: 1, y: 1, width: 40, height: 60 } },
    ],
  };
  printPdf.mockResolvedValueOnce({ bytes, checks, pages: 2, exportDiagnostics: [], diagnostics: [] });
  const config = { page: { cutLines: { enabled: true } } };
  const result = await previewPdf({ ...job, config });
  expect(result.docs()).toEqual([]);
  expect(result.bytes).toBe(bytes);
  expect(result.checks).toBe(checks);
  expect(pdfCheckData(config, [], result.checks!, []).findings).toEqual([
    { id: 'preflight-lowImageResolution-4-0', sourceStart: 51, sourceEnd: 58,
      payload: { kind: 'preflight', page: 13, check: { kind: 'lowImageResolution', fileId: 'photo', ppi: 72, minimum: 300, severity: 'critical' } } },
    { id: 'preflight-rgbImage-3-1',
      payload: { kind: 'preflight', page: 12, check: { kind: 'rgbImage', fileId: 'original', converted: true, severity: 'info' } } },
  ]);
  expect(job.worker.build).not.toHaveBeenCalled();
  expect(job.pdfWorker).not.toHaveBeenCalled();
  expect(printPdf.mock.calls[0]![0]).toMatchObject({
    source: { start: { pageIndexOffset: 3 }, chapters: [{ id: '0' }, { id: '1' }] },
    document: false, checks: 'press', pdf: { archiveSources: { markdown: [{ text: '# One' }, { text: '# Two' }] } },
  });
});

it('requires the requested report even on an office printer', async () => {
  const { job, printPdf } = setup();
  const config: PostextConfig = { print: { preflight: { minOfficeMargin: { value: 5, unit: 'mm' } } } };
  await expect(previewPdf({ ...job, config })).rejects.toThrow('did not return the print checks');
  expect(printPdf.mock.calls[0]![0]).toMatchObject({ document: false, checks: 'office' });
});

it('skips the page transfer for an ordinary PDF and keeps font checks available', async () => {
  const { job, bytes, printPdf } = setup();
  printPdf.mockResolvedValueOnce({ bytes, pages: 2, exportDiagnostics: [], diagnostics: [] });
  const result = await previewPdf(job);
  expect(printPdf.mock.calls[0]![0].document).toBe(false);
  expect(result.docs()).toEqual([]);
  expect(pdfCheckData({}, [], result.docs(), [])).toMatchObject({ preflightRan: false, cutLines: false });
  expect(result.bytes).toBe(bytes);
  expect(result.pages).toBe(2);
});

it('needs the page tree only when a configured check can use it', () => {
  expect(preflightScope({}).needsPages).toBe(false);
  expect(preflightScope({ print: { standard: 'pdfx4' } }).needsPages).toBe(true);
  expect(preflightScope({ pdfGeneration: { forceColorSpace: true, colorSpace: 'cmyk' } }).needsPages).toBe(true);
  expect(preflightScope({ print: { preflight: { minOfficeMargin: { value: 5, unit: 'mm' } } } }))
    .toMatchObject({ needsPages: true, press: false });
  const disabled = { page: { cutLines: { enabled: true } }, print: { preflight: { enabled: false } } };
  expect(preflightScope(disabled).needsPages).toBe(false);
  expect(pdfCheckData(disabled, [], [], [])).toMatchObject({ preflightRan: false, cutLines: true });
});

it('preserves the error for a missing press profile and skips both writers', async () => {
  const { job, printPdf } = setup();
  const config: PostextConfig = { print: {
    standard: 'pdfx4', outputProfile: 'custom', customProfile: { name: 'Press', fileId: 'missing-profile' },
  } };
  await expect(previewPdf({ ...job, config })).rejects.toThrow('custom output profile Press is missing');
  expect(printPdf).not.toHaveBeenCalled();
  expect(job.pdfWorker).not.toHaveBeenCalled();
});

it('prints a continued chapter with its outline, numbering and only its own attachment', async () => {
  const { job, printPdf } = setup();
  const chapter = {
    chapterId: '1', book: { markdown: '# Two', metadata: { title: 'Book' } },
    plan: { outline: { chapters: [] }, laterPageIds: ['end'] },
    continuation: { pageIndexOffset: 8 },
  } as unknown as LayoutSource;
  await previewPdf({ ...job, chapter });
  expect(printPdf.mock.calls[0]![0]).toMatchObject({
    document: true, source: { content: { markdown: '# Two', outline: chapter.plan.outline, laterPageIds: ['end'], continuation: chapter.continuation } },
    metadata: { title: 'Book' }, pdf: { archiveSources: { markdown: [{ text: '# Two' }] } },
  });
  printPdf.mockRejectedValueOnce(new Error('Failed to publish'));
  await expect(previewPdf(job)).rejects.toThrow('Failed to publish');
  expect(job.pdfWorker).not.toHaveBeenCalled();
});
