// The Cover panel and sandbox_cover_export preflight the sheet that the
// printer receives. A checkout can still compare a supplied preview.
import type { VDTDocument } from 'postext';
import type { BuiltCover } from 'postext/production';
import type { LayoutWorkerHandle } from 'postext/worker';
import type { PdfWorkerHandle, RenderProgress } from 'postext-pdf/worker';
import { preflightScope } from '../print/preflightScope.js';
import { printSourcePdf } from '../viewport/pdf/nativePdf.js';
import type { createPdfFontProvider } from '../viewport/pdf/pdfFontProvider.js';
import { pdfWarnings, pdfWriterSettings } from '../viewport/pdf/pdfWriterOptions.js';
import { pdfCheckData } from '../viewport/pdf/usePdfCheck.js';
import type { Warning } from '../warnings/types.js';

/** A file name from a version and what is written of it. */
export const coverFileName = (s: string): string => s.replace(/[^\p{L}\p{N}_-]+/gu, '-').replace(/^-+|-+$/g, '') || 'cover';

type CoverWriter =
  | { print: NonNullable<LayoutWorkerHandle['printPdf']>; signal?: AbortSignal }
  | { doc: VDTDocument; worker: PdfWorkerHandle; fontProvider: ReturnType<typeof createPdfFontProvider> };

export async function writeCoverPdf(
  built: BuiltCover,
  writer: CoverWriter,
  onProgress?: (p: RenderProgress) => void,
): Promise<{ bytes: Uint8Array; findings: readonly Warning[] }> {
  const { config, content, files } = built;
  const resources = content.resources ?? [];
  const { onWarning, fontChecks } = pdfWarnings();
  if ('print' in writer) {
    onProgress?.({ phase: 'prepare', pages: 0, totalPages: 1 });
    const { checks: scope } = preflightScope(config);
    const result = await printSourcePdf({
      print: writer.print, signal: writer.signal, source: { content }, config, resources, files,
      checks: scope, onWarning, onComposed: p => onProgress?.({ phase: 'pages', pages: p.pages, totalPages: p.pages }),
    });
    const { bytes, checks, pages } = result;
    if (pages !== 1 || (scope && checks?.pageNumbers.length !== pages)) {
      throw new Error('Missing or inconsistent printed cover pages');
    }
    onProgress?.({ phase: 'save', pages, totalPages: pages });
    return { bytes, findings: pdfCheckData(config, resources, checks ?? [], fontChecks).findings };
  }
  const { doc, worker, fontProvider } = writer;
  const settings = await pdfWriterSettings(config, resources);
  // The reference PDF worker transfers ownership of these buffers.
  for (const [id, bytes] of Object.entries(files)) settings.resourceBytes.set(id, bytes.slice());
  const bytes = await worker.render([doc], { ...settings, fontProvider, onWarning, ...(onProgress ? { onProgress } : {}) });
  return { bytes, findings: pdfCheckData(config, resources, [doc], fontChecks).findings };
}
