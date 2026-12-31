import { beforeEach, expect, it, vi } from 'vitest';
import type { VDTDocument } from 'postext';
import type { BuiltCover } from 'postext/production';
import type { PdfWorkerHandle } from 'postext-pdf/worker';
import type { PublicationOptions, PrintedPdf, PrintPdfInput } from 'postext/worker';
import { writeCoverPdf } from './coverPdf.js';

const check = vi.hoisted(() => vi.fn(() => ({ findings: [] })));
vi.mock('../viewport/pdf/usePdfCheck.js', () => ({ pdfCheckData: check }));
vi.mock('../storage/blobStore.js', () => ({
  getBlob: async (id: string) => ({ bytes: Uint8Array.of(id === 'print' ? 8 : 9) }),
}));

beforeEach(() => check.mockClear());

function sheet() {
  const built = {
    config: {},
    content: { markdown: '# Jacket', resources: [
      { id: 'picture', kind: 'bitmap', bitmap: { fileId: 'screen', printFileId: 'print' } },
      { id: 'barcode', kind: 'svg', svg: { fileId: 'code' } },
    ] },
    files: { code: new TextEncoder().encode('<svg/>') },
  } as unknown as BuiltCover;
  const document = { pages: [{ width: 720 }] } as VDTDocument;
  const bytes = Uint8Array.of(37, 80, 68, 70);
  const print = vi.fn(async (_input: PrintPdfInput, options?: PublicationOptions): Promise<PrintedPdf> => {
    options?.onComposed?.({ pages: 1, pass: 1, blocks: 1, totalBlocks: 1 });
    return { bytes, document, pages: 1, diagnostics: [], exportDiagnostics: [
      { code: 'missingGlyph', severity: 'warning', source: null, page: null, message: 'Letter', details: {
        family: 'Book', weight: 400, style: 'normal', characters: ['α'],
      } },
    ] };
  });
  return { built, document, bytes, print };
}

it('prints the cover source with generated artwork, originals and previews, then checks the printed revision', async () => {
  const { built, document, bytes, print } = sheet();
  const phases: string[] = [];
  const result = await writeCoverPdf(built, { print }, step => phases.push(step.phase));
  expect(result.bytes).toBe(bytes);
  expect(phases).toEqual(['prepare', 'pages', 'save']);
  const [job] = print.mock.calls[0]!;
  expect(job.source).toEqual({ content: built.content });
  expect(job.document).toBe(true);
  expect(job.resourceBytes?.get('code')).toEqual(built.files.code);
  expect(job.resourceBytes?.get('screen')).toEqual(Uint8Array.of(9));
  expect(job.resourceBytes?.get('print')).toEqual(Uint8Array.of(8));
  expect(check).toHaveBeenCalledWith(built.config, built.content.resources, [document],
    [expect.objectContaining({ kind: 'missingGlyph', family: 'Book', characters: ['α'] })]);
});

it('does not deliver an obsolete sheet or check an unrelated preview', async () => {
  const { print, built, bytes } = sheet();
  const cancel = new AbortController();
  cancel.abort();
  await expect(writeCoverPdf(built, { print, signal: cancel.signal })).rejects.toMatchObject({ name: 'AbortError' });
  expect(print).not.toHaveBeenCalled();
  print.mockResolvedValueOnce({ bytes, pages: 1, diagnostics: [], exportDiagnostics: [] });
  await expect(writeCoverPdf(built, { print })).rejects.toThrow('printed cover pages');
  print.mockRejectedValueOnce(new Error('profile unavailable'));
  await expect(writeCoverPdf(built, { print })).rejects.toThrow('profile unavailable');
  expect(check).not.toHaveBeenCalled();
});

it('lets the checkout compare a supplied sheet without giving away its artwork buffers', async () => {
  const { built, bytes, document } = sheet();
  const render = vi.fn(async (_docs: unknown, _settings: { resourceBytes: Map<string, Uint8Array> }) => bytes);
  const worker = { render } as unknown as PdfWorkerHandle;
  const result = await writeCoverPdf(built, { doc: document, worker, fontProvider: vi.fn() });
  expect(result.bytes).toBe(bytes);
  const [docs, settings] = render.mock.calls[0]!;
  expect(docs).toEqual([document]);
  expect(settings.resourceBytes.get('code')).toEqual(built.files.code);
  expect(settings.resourceBytes.get('code')?.buffer).not.toBe(built.files.code!.buffer);
});
