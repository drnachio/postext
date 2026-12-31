import type { PostextConfig, Resource, VDTDocument } from 'postext';
import type { PrintChecks } from 'postext/session';
import type { PdfWarning, PdfWorkerHandle, RenderProgress } from 'postext-pdf/worker';
import { planContent } from '../../book/jumps.js';
import { layoutCacheKey } from '../../book/layoutKeys.js';
import { layOutBookPrint } from '../../book/printChain.js';
import type { BookPlan, Chapter } from '../../book/types.js';
import type { LayoutSource } from '../../context/SandboxContext/hooks.js';
import { rasterizePdfPage } from '../../panels/resources/print/printFiles.js';
import { preflightScope } from '../../print/preflightScope.js';
import { perfSpan } from '../../perf/marks.js';
import type { BuildProgress, LayoutWorkerApi } from '../../worker/useLayoutWorker.js';
import { pdfArchiveSources } from './archiveSources.js';
import { publishPdf } from './nativePdf.js';
import { createPdfFontProvider } from './pdfFontProvider.js';
import { pdfWriterSettings } from './pdfWriterOptions.js';

interface PreviewJob {
  plan: BookPlan;
  chapters: readonly Chapter[];
  resources: Resource[];
  chapter: LayoutSource | null;
  config: PostextConfig;
  authored: PostextConfig;
  worker: LayoutWorkerApi;
  pdfWorker: () => PdfWorkerHandle;
  current: () => boolean;
  onProgress: (progress: BuildProgress) => void;
  onComposed: (pages: number, documents: number) => void;
  onRender: (progress: RenderProgress) => void;
  onWarning: (warning: PdfWarning) => void;
}

/** One revision supplies both the downloadable file and the pages that
 *  feed preflight. A superseded job never updates the viewer. */
export async function previewPdf(job: PreviewJob): Promise<{ bytes: Uint8Array; pages: number; docs: () => VDTDocument[]; checks?: PrintChecks }> {
  const { plan, chapters, chapter, resources, authored, config, worker, onWarning, onProgress } = job;
  const content = chapter && {
    markdown: chapter.book.markdown, metadata: chapter.book.metadata,
    resources, continuation: chapter.continuation, ...planContent(chapter.plan),
  };
  if (worker.printPdf) {
    // A chapter still updates the editor's page index. For a whole
    // book the panel needs the findings and printed numbers only.
    const { checks: scope } = preflightScope(config);
    const { bytes, pages, document, checks } = await publishPdf({
      print: worker.printPdf, chapters, resources, config, authored, document: !!chapter, checks: scope,
      ...(chapter && content ? { chapter: { id: chapter.chapterId, content } } : { start: plan.chapters[0]?.continuation }),
      onWarning, onComposed: p => {
        if (!job.current()) return;
        onProgress(p);
        job.onComposed(p.pages, 1);
      },
    });
    if (scope && !checks) throw new Error('The PDF worker did not return the print checks');
    if (chapter && !document) throw new Error('The PDF worker did not return the printed chapter');
    return { bytes, pages, checks, docs: () => document ? [document] : [] };
  }

  // The reference build in a checkout supplies the original layout API.
  const docs = chapter && content
    ? [await worker.build(content, config, {
      onProgress,
      cacheKey: layoutCacheKey({
        markdown: content.markdown, metadata: content.metadata, config, resources,
        continuation: chapter.continuation, continuationKey: chapter.plan.continuationKey, outlineKey: chapter.plan.outlineKey,
      }),
    })]
    : await layOutBookPrint({
      plan, chapters, resources, config, build: worker.build,
      onChapter: (index, count, pages) => onProgress({ pass: index + 1, blocks: index, totalBlocks: count, pages }),
    });
  if (!job.current()) throw new DOMException('Aborted', 'AbortError');
  const pages = docs.reduce((n, d) => n + d.pages.length, 0);
  job.onComposed(pages, docs.length);
  const bytesSpan = perfSpan('pdf.resourceBytes');
  const settings = await pdfWriterSettings(config, resources);
  bytesSpan.end({ resources: settings.resourceBytes.size });
  const archiveSources = pdfArchiveSources(chapters, authored, resources, chapter?.chapterId);
  const bytes = await job.pdfWorker().render(docs, {
    ...settings, ...(archiveSources ? { archiveSources } : {}),
    fontProvider: createPdfFontProvider(), rasterizePdf: rasterizePdfPage, onWarning, onProgress: job.onRender,
  });
  return { bytes, pages, docs: () => docs };
}
