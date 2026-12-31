// Publish the author's project on the Sandbox layout worker. The preview
// and the Books panel use the same inputs, including the original sources
// of archival copies and the screen alternatives to print originals.
import { metadataText, type PostextConfig, type PostextContent, type Resource } from 'postext';
import type { BuildProgress, LayoutWorkerHandle, PrintedPdf, PrintPdfInput } from 'postext/worker';
import type { PdfWarning } from 'postext-pdf';
import { bookMetadata, composeBookMemo } from '../../book/compose.js';
import type { Chapter } from '../../book/types.js';
import { configFontUses } from '../../controls/fonts/fontLoader.js';
import { pdfArchiveSources } from './archiveSources.js';
import { pdfWriterSettings } from './pdfWriterOptions.js';
import { supplyPictureFonts } from './pictureFonts.js';

type Finding = PrintedPdf['exportDiagnostics'][number];

/** The subset of native publication findings shown by the existing
 *  Checks and conformance panels. Other findings stay on the result. */
export function pdfWarningOf({ code: kind, message, details = {}, page }: Finding): PdfWarning | undefined {
  const { family, weight, style, value, count, fileId, resourceId, characters } = details;
  switch (kind) {
    case 'pdfConformanceConflict':
    case 'pdfaFormScript':
    case 'pdfaAttachmentSkipped':
    case 'pdfaAttachmentMissing':
    case 'pdfaPlacedPdf':
    case 'pdfaTransparency':
      return {
        kind, message,
        ...(typeof value === 'string' ? { value } : {}),
        ...(typeof count === 'number' ? { count } : {}),
      };
    case 'missingGlyph':
      if (typeof family !== 'string' || typeof weight !== 'number' || !Array.isArray(characters)) return;
      return { kind, message, family, weight, style: style === 'italic' ? 'italic' : 'normal',
        characters: characters.filter((s): s is string => typeof s === 'string') };
    case 'missingImage':
      if (typeof fileId !== 'string') return;
      return { kind, fileId, pageIndex: page ?? 0, ...(typeof resourceId === 'string' ? { resourceId } : {}) };
    case 'svgFontUnavailable':
      if (typeof family !== 'string' || typeof weight !== 'number' || typeof fileId !== 'string') return;
      return { kind, family, weight, style: style === 'italic' ? 'italic' : 'normal', fileId,
        ...(typeof resourceId === 'string' ? { resourceId } : {}) };
  }
}

export interface NativePdfJob {
  print: NonNullable<LayoutWorkerHandle['printPdf']>;
  chapters: readonly Chapter[];
  /** Active chapter, with its reading position, or all chapters. */
  chapter?: { id: string; content: PostextContent };
  start?: PostextContent['continuation'];
  config: PostextConfig;
  authored: PostextConfig;
  resources: Resource[];
  document?: PrintPdfInput['document'];
  profileBaseUrl?: string;
  signal?: AbortSignal;
  onComposed?: (progress: BuildProgress) => void;
  onWarning: (warning: PdfWarning) => void;
}

export async function publishPdf(job: NativePdfJob): Promise<PrintedPdf> {
  const { chapters, config, authored, resources, chapter, profileBaseUrl } = job;
  if (!chapters.length) throw new Error('No chapters to compile');
  const source: PrintPdfInput['source'] = chapter ? { content: chapter.content } : {
    chapters: chapters.map(({ id, title }) => ({ id, title, markdown: composeBookMemo(chapters, id).markdown })),
    resources, start: job.start,
  };
  const settings = await pdfWriterSettings(config, resources, { profileBaseUrl, native: true });
  const { resourceBytes, outputProfile, pageNegative, outlines, accessible, colorSpace } = settings;
  const texts = 'content' in source ? source.content.markdown : source.chapters.map(c => c.markdown);
  await supplyPictureFonts(resources, resourceBytes, configFontUses(config, texts).keys());
  const archiveSources = pdfArchiveSources(chapters, authored, resources, chapter?.id);
  const title = metadataText((chapter?.content.metadata ?? bookMetadata(chapters)).title);
  const result = await job.print({
    source, config, resourceBytes, outputProfile, document: job.document,
    ...(title ? { metadata: { title } } : {}),
    pdf: { pageNegative, outlines, accessible, colorSpace, ...(archiveSources ? { archiveSources } : {}) },
  }, { onComposed: job.onComposed, signal: job.signal });
  for (const finding of result.exportDiagnostics) {
    const warning = pdfWarningOf(finding);
    if (warning) job.onWarning(warning);
    else if (finding.severity !== 'info' && finding.code !== 'pdfOutlinedSvgText') console.warn(finding.message);
  }
  return result;
}
