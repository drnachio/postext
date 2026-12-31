// A print job owns a fresh handle on the worker's existing native engine.
// Its project contains only the supplied files. No host paths cross the ABI.
import type { BuildProgress } from '../pipeline/build.js';
import { documentLanguageOf } from '../hyphenation/locale.js';
import { contentHasScore, initMusicEngine, markdownHasScore } from '../music/index.js';
import { engraveScores } from '../session/engraving.js';
import { manuscript } from '../session/manuscript.js';
import type { Diagnostic, ExportOptions } from '../session/index.js';
import type { PostextConfig, PostextContent, Resource } from '../types.js';
import type { ResolvedConfig, VDTDocument } from '../vdt.js';
import { resolveDebugConfig } from '../defaults/output/debug.js';
import type { FontFaceLike } from '../fonts/faces.js';
import { chapterFiles, type NativeLayout } from '../vdt/nativeLayout.js';
import { documentSettings, settingsWith } from '../vdt/nativeContext.js';

/** Print a single chapter in its book context or compose a complete project. */
export interface PrintPdfInput {
  source: { content: PostextContent } | {
    chapters: readonly { id: string; title?: string; markdown: string }[];
    resources?: readonly Resource[];
    start?: PostextContent['continuation'];
  };
  config?: PostextConfig;
  /** Files keyed by their opaque IDs, including any print originals. */
  resourceBytes?: ReadonlyMap<string, Uint8Array>;
  /** Alternatively, send the original under the screen ID and its preview here. */
  previewBytes?: ReadonlyMap<string, Uint8Array>;
  outputProfile?: Uint8Array;
  pdf?: Omit<NonNullable<ExportOptions['pdf']>, 'profileFile'>;
  metadata?: ExportOptions['metadata'];
  /** Include the printed revision for preflight. With `'deferred'` keep
   *  its compact bytes until `readDocument()` is called on the result. */
  document?: boolean | 'deferred';
}

/** All findings and the file come from the same composed revision. */
export interface PrintedPdf {
  bytes: Uint8Array;
  pages: number;
  diagnostics: Diagnostic[];
  exportDiagnostics: Diagnostic[];
  document?: VDTDocument;
  /** Decode the deferred page tree once, even after the worker closes. */
  readDocument?: () => VDTDocument;
}

export interface PrintReply extends Omit<PrintedPdf, 'document' | 'readDocument'> {
  document?: {
    tree: Uint8Array;
    deferred?: boolean;
    config: ResolvedConfig;
    faces?: readonly FontFaceLike[];
    originals?: ReadonlyMap<string, string>;
  };
}

type Asset = readonly [string, Uint8Array];

/** Never stage a file at a name controlled by the resource, even for an
 *  ID that looks like a path. Missing IDs stay missing in the project. */
function printAssets(request: PrintPdfInput) {
  const files: Asset[] = [];
  const handles = new Map<string, string>();
  const originals = new Map<string, string>();
  let next = 0;
  const add = (bytes?: Uint8Array, id?: string) => {
    const name = `assets/${next++}`;
    if (bytes) files.push([name, bytes]);
    if (id !== undefined) originals.set(name, id);
    return name;
  };
  const file = (id: string) => {
    const found = handles.get(id);
    if (found) return found;
    const name = add(request.resourceBytes?.get(id), id);
    handles.set(id, name);
    return name;
  };
  const prepare = (resource: Resource): Resource => {
    const { bitmap, svg, video } = resource;
    if (bitmap) {
      const preview = request.previewBytes?.get(bitmap.fileId);
      const { printFileId, ...image } = bitmap;
      const master = preview ? printFileId ?? bitmap.fileId : printFileId;
      const original = preview ? add(request.resourceBytes?.get(bitmap.fileId), master)
        : master && request.resourceBytes?.has(master) ? file(master) : undefined;
      return { ...resource, bitmap: {
        ...image, fileId: preview ? add(preview, bitmap.fileId) : file(bitmap.fileId),
        ...(original ? { printFileId: original } : {}),
      } };
    }
    if (svg) {
      const { pdfFileId, ...image } = svg;
      const master = pdfFileId && request.resourceBytes?.has(pdfFileId) ? file(pdfFileId) : undefined;
      return { ...resource, svg: { ...image, fileId: file(svg.fileId), ...(master ? { pdfFileId: master } : {}) } };
    }
    if (video?.poster?.fileId) return {
      ...resource, video: { ...video, poster: { ...video.poster, fileId: file(video.poster.fileId) } },
    };
    return resource;
  };
  const profileFile = request.outputProfile ? add(request.outputProfile) : undefined;
  return { files, originals, prepare, profileFile };
}

/** Return host IDs, never the temporary project names, in findings. */
function findings(items: Diagnostic[], ids: Map<string, string>): Diagnostic[] {
  return items.map(d => {
    const name = d.details?.fileId;
    const fileId = typeof name === 'string' ? ids.get(name) : undefined;
    if (fileId === undefined) return d;
    const message = d.message.replace(/\bassets\/\d+\b/g, key => ids.get(key) ?? key);
    return { ...d, message, details: { ...d.details, fileId } };
  });
}

export async function printPdf(
  layout: NativeLayout, request: PrintPdfInput, bundled: boolean, cancelled: () => boolean,
  composed: (progress: BuildProgress) => void,
): Promise<PrintReply> {
  const { session } = layout;
  const { config, source } = request;
  const { files, originals, prepare, profileFile } = printAssets(request);
  const chapter = 'content' in source;
  const content = chapter
    ? { ...source.content, resources: source.content.resources?.map(prepare) }
    : { markdown: '', resources: source.resources?.map(prepare) };
  const scores = contentHasScore(content) || (!chapter && source.chapters.some(c => markdownHasScore(c.markdown)));
  const [book] = await Promise.all([
    chapter ? undefined : manuscript({
      chapters: source.chapters, config, resources: content.resources, lang: documentLanguageOf(config), start: source.start,
    }, request.metadata?.title ?? 'Document'),
    scores && initMusicEngine(),
    session.loadWriters(),
  ]);
  if (cancelled()) throw new DOMException('Aborted', 'AbortError');
  const input = book ? book.files() : chapterFiles(content, config);
  session.openProject([...input, ...files], {
    fontMatching: 'css', ...(bundled ? { bundledFallbacks: true, fontFallback: 'requested' } : {}),
    ...(chapter && source.content.metadata ? { metadata: source.content.metadata } : {}),
  });
  const first = session.compose();
  const summary = scores ? engraveScores(session) ?? first : first;
  const { parsedBlocks: blocks, passes } = summary.statistics;
  composed({ pages: summary.pages, pass: passes, blocks, totalBlocks: blocks });
  const bytes = session.export('pdf', {
    metadata: request.metadata, pdf: { ...request.pdf, profileFile },
  });
  const exportDiagnostics = findings(session.exportDiagnostics(), originals);
  const diagnostics = findings(session.diagnostics(), originals);
  const reply: PrintReply = { bytes, pages: summary.pages, diagnostics, exportDiagnostics };
  if (request.document) {
    // Defer the joined text, needed only to resolve viewer settings.
    if (!chapter) content.markdown = source.chapters.map(c => c.markdown).join('\n\n');
    reply.document = {
      tree: session.documentTree(), deferred: request.document === 'deferred',
      config: chapter ? documentSettings(session, content, config) : settingsWith(session, content, config),
      ...(resolveDebugConfig(config?.debug).warnings.missingFont ? { faces: layout.composedFaces() } : {}),
      ...(originals.size ? { originals } : {}),
    };
  }
  return reply;
}
