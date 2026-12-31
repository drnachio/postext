// Publish the original chapters on the shared Rust worker. The browser
// supplies the same cover, permission decisions and media as the editor.
import { chainSvgFontProviders, inlineSvgFontsDetailed, type PostextConfig, type PostextContent, type Resource } from 'postext';
import { epubFontProvider, type EpubWarning, type RenderToEpubOptions } from 'postext-epub';
import type { RenderToScormOptions } from 'postext-scorm';
import type { LayoutWorkerHandle, PublicationFace, PublicationOptions, PublishedBook } from 'postext/worker';
import { composeBookMemo } from '../book/compose.js';
import type { Chapter } from '../book/types.js';

export interface ReaderJob {
  publish: NonNullable<LayoutWorkerHandle['publish']>;
  chapters: readonly Chapter[];
  resources: readonly Resource[];
  config: PostextConfig;
  start?: PostextContent['continuation'];
  options: RenderToEpubOptions;
  registered?: readonly string[];
  provideCover?: PublicationOptions['provideCover'];
}

/** Pass original screen files. Never read a print master, or let a
 *  video whose ID resembles a path read a different project member. */
export async function readerFiles(
  resources: readonly Resource[], config: PostextConfig,
  options: Pick<RenderToEpubOptions, 'fonts' | 'svgFonts' | 'resourceBytes' | 'onWarning' | 'onProgress' | 'signal'> & {
    /** Standalone HTML serves the poster without copying the movie. */
    postersOnly?: boolean;
  },
): Promise<Map<string, Uint8Array>> {
  const { fonts, svgFonts, onWarning, resourceBytes, signal, onProgress } = options;
  const ids = new Set<string>();
  const pictures = new Set<string>();
  const unchanged = new Set<string>();
  for (const { bitmap, svg, video } of resources) {
    for (const id of [bitmap?.fileId, svg?.fileId, options.postersOnly ? undefined : video?.fileId, video?.poster?.fileId]) if (id) ids.add(id);
    if (svg?.fileId) (svg.inlineFonts === false ? unchanged : pictures).add(svg.fileId);
  }
  const provider = chainSvgFontProviders(epubFontProvider(fonts ?? []), svgFonts?.provider);
  const inline = svgFonts?.inline !== false && config.diagramStyle?.inlineFonts !== false;
  const decoder = new TextDecoder();
  const encoder = new TextEncoder();
  const files = new Map<string, Uint8Array>();
  let done = 0;
  onProgress?.({ phase: 'resources', done, total: ids.size });
  await Promise.all([...ids].map(async fileId => {
    const file = await resourceBytes?.(fileId);
    signal?.throwIfAborted();
    if (file) {
      let { bytes } = file;
      if (inline && pictures.has(fileId) && !unchanged.has(fileId)) {
        const input = decoder.decode(bytes);
        if (input.includes('<text') || input.includes(':text')) {
          const { svg } = await inlineSvgFontsDetailed(input, provider, {
            withhold: svgFonts?.withhold, standIn: svgFonts?.standIn, maxBytes: svgFonts?.maxBytes,
            onWithheld: family => onWarning?.({ kind: 'fontWithheld', family, fileId }),
            onWarning: warning => onWarning?.({ ...warning, fileId }),
          });
          if (svg !== input) bytes = encoder.encode(svg);
        }
      }
      files.set(fileId, bytes);
    }
    signal?.throwIfAborted();
    onProgress?.({ phase: 'resources', done: ++done, total: ids.size });
  }));
  return files;
}

/** Do not transfer a second copy of the book's registered faces. Only
 *  an open replacement may need a file the editor did not register. */
export function readerFonts(config: PostextConfig, { fonts = [] }: Pick<RenderToEpubOptions, 'fonts'>, registered: readonly string[] = []) {
  const allowed = new Set(registered.filter(name => !config.customFonts?.some(f => f.name === name && f.redistributable === false)));
  const replacements: PublicationFace[] = [];
  for (const font of fonts) {
    if (font.redistributable === false) continue;
    const custom = config.customFonts?.find(item => item.name === font.family);
    if (custom?.redistributable !== false) allowed.add(font.family);
    else if (custom.fallback && custom.fallback !== font.family) {
      const standIn = custom.fallback;
      if (config.customFonts?.some(item => item.name === standIn && item.redistributable === false)) continue;
      allowed.add(standIn);
      replacements.push({ ...font, standIn });
    }
  }
  return { redistributableFamilies: [...allowed], ...(replacements.length ? { replacements } : {}) };
}

export function epubWarningOf({ code, message, details = {} }: PublishedBook['exportDiagnostics'][number]): EpubWarning | undefined {
  const { fileId, resourceId, family, weight, style } = details;
  if (code === 'missingImage' && typeof fileId === 'string') {
    return { kind: 'missingImage', fileId, ...(typeof resourceId === 'string' ? { resourceId } : {}) };
  }
  if (code === 'font-withheld' && typeof family === 'string') return { kind: 'fontWithheld', family };
  if (code === 'svgFontUnavailable' && typeof family === 'string' && typeof weight === 'number' && typeof fileId === 'string') {
    return { kind: 'svgFontUnavailable', fileId, family, weight, style: style === 'italic' ? 'italic' : 'normal' };
  }
  // The estimate below has both the measured size and the chosen limit.
  if (code === 'epub.epubWeight') return;
  return { kind: 'unsupported', detail: message };
}

/** The tab and the Books panel share the worker request and warnings. */
export function publishEpub(job: ReaderJob): Promise<PublishedBook> {
  return publishReader(job);
}

export function publishCourse(job: Omit<ReaderJob, 'options' | 'provideCover'> & { options: RenderToScormOptions }): Promise<PublishedBook> {
  return publishReader(job, job.options);
}

async function publishReader(job: ReaderJob, course?: RenderToScormOptions): Promise<PublishedBook> {
  const { chapters, resources, start, config, options } = job;
  const { layout, cover, signal, onProgress, onReport, onWarning, kindlePanelView } = options;
  const { modified, ...fields } = options.metadata;
  const metadata = { ...fields, ...(modified ? { modified: modified.toISOString() } : {}) };
  signal?.throwIfAborted();
  const resourceBytes = await readerFiles(resources, config, options);
  const source = {
    chapters: chapters.map(({ id, title }) => ({ id, title, markdown: composeBookMemo(chapters, id).markdown })),
    resources, start,
  };
  const common = { source, config, metadata, resourceBytes, cover: cover?.bytes, ...readerFonts(config, options, job.registered) };
  const result = await job.publish(course ? {
    ...common, format: 'scorm',
    scorm: { layout, version: course.version, items: course.items, passingScore: course.passingScore },
  } : {
    ...common, format: layout === 'fixed' ? 'epub-fixed' : 'epub', kindlePanelView,
    ...(cover?.showsFirstPage ? { coverShowsFirstPage: true } : {}),
  }, {
    signal, provideCover: job.provideCover,
    onComposed: p => onProgress?.({ phase: 'documents', done: 0, total: layout === 'fixed' ? p.pages : chapters.length }),
  });
  signal?.throwIfAborted();
  const report = result.epubReport;
  if (!course && !report) throw new Error('The publication worker did not return an EPUB report');
  for (const finding of result.exportDiagnostics) {
    const warning = epubWarningOf(finding);
    if (warning) onWarning?.(warning);
  }
  if (report?.overLimit) onWarning?.({
    kind: 'epubWeight', megabytes: report.delivery.megabytes, limit: config.epubGeneration?.delivery?.warnAboveMb ?? 0,
  });
  if (report) onReport?.(report);
  onProgress?.({ phase: 'package', done: 1, total: 1 });
  return result;
}
