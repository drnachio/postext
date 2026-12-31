// A print job owns a fresh handle on the worker's existing native engine.
// Its project contains only the supplied files. No host paths cross the ABI.
import type { BuildProgress } from '../pipeline/build.js';
import { documentLanguageOf } from '../hyphenation/locale.js';
import { contentHasScore, initMusicEngine, markdownHasScore } from '../music/index.js';
import { engraveScores } from '../session/engraving.js';
import { manuscript } from '../session/manuscript.js';
import type { Companion, Diagnostic, EpubWeightReport, ExportOptions, PrintChecks, PrintCheckScope } from '../session/index.js';
import type { PostextConfig, PostextContent, Resource } from '../types.js';
import type { ResolvedConfig, VDTDocument } from '../vdt.js';
import { resolveDebugConfig } from '../defaults/output/debug.js';
import type { FontFaceLike } from '../fonts/faces.js';
import { chapterFiles, type NativeLayout } from '../vdt/nativeLayout.js';
import { documentSettings, settingsWith } from '../vdt/nativeContext.js';

/** Print a single chapter in its book context or compose a complete project. */
interface PublicationSource {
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
  metadata?: ExportOptions['metadata'];
  /** Include the printed revision for preflight. With `'deferred'` keep
   *  its compact bytes until `readDocument()` is called on the result. */
  document?: boolean | 'deferred';
}

/** A print job may also supply the target press profile. */
export interface PrintPdfInput extends PublicationSource {
  outputProfile?: Uint8Array;
  /** Request preflight findings independently of the page tree. */
  checks?: PrintCheckScope;
  pdf?: Omit<NonNullable<ExportOptions['pdf']>, 'profileFile'>;
}

/** A file supplied in place of a family that may not be distributed.
 *  It is registered only for this publication, under the requested name. */
export interface PublicationFace {
  family: string;
  /** When set, supply this face under the declared open fallback's name.
   *  Only the fallback's redistribution permission can apply to it. */
  standIn?: string;
  weight: string | number;
  style: string;
  unicodeRange?: string;
  bytes: Uint8Array;
}

export interface ReaderInput extends PublicationSource {
  /** Registered families the host permits this file to redistribute.
   *  Omit for none. Embedded font permissions still apply. */
  redistributableFamilies?: readonly string[];
  /** A nonempty replacement family takes precedence over registered faces. */
  replacements?: readonly PublicationFace[];
}

/** A publication uses its own native session and the worker's existing font bytes. */
export type PublicationInput = (PrintPdfInput & { format: 'pdf' })
  | (ReaderInput & {
      format: 'idml';
      idml?: ExportOptions['idml'];
      /** Compose all conditional text or the active version only. */
      conditions?: 'all' | 'active';
      /** Request editable font companions, subject to both permissions. */
      embedFonts?: boolean;
    })
  | (ReaderInput & {
      format: 'html' | 'html-flow';
      /** At least two declared variants. The first opens in the reader
       *  and supplies the optional document and page count. */
      versions?: readonly string[];
      html?: ExportOptions['html'];
    })
  | (ReaderInput & {
      format: 'scorm';
      scorm?: Omit<NonNullable<ExportOptions['scorm']>, 'coverFile'>;
      cover?: Uint8Array;
    })
  | (ReaderInput & {
      format: 'epub' | 'epub-fixed';
      cover?: Uint8Array;
      /** Keep the cover image in the catalogue without repeating page one. */
      coverShowsFirstPage?: boolean;
      kindlePanelView?: boolean;
    });

export interface PublicationCover {
  bytes: Uint8Array;
  /** True when the image is a rendering of the book's first page. */
  showsFirstPage?: boolean;
}

export interface PublicationOptions {
  signal?: AbortSignal;
  /** Layout complete. The same revision now goes to the writer. */
  onComposed?: (progress: BuildProgress) => void;
  /** Supply an EPUB cover once the book's length is known. The worker
   *  remains available to lay out a jacket. Use instead of input.cover.
   *  Calling firstPage() decodes just that page, once, for painting. */
  provideCover?: (book: { pages: number; firstPage: () => VDTDocument | undefined }) => Promise<PublicationCover | undefined>;
}

/** All findings and the file come from the same composed revision. */
interface PublicationResult {
  bytes: Uint8Array;
  pages: number;
  diagnostics: Diagnostic[];
  exportDiagnostics: Diagnostic[];
  /** Findings from the printed pages, if requested for a PDF. */
  checks?: PrintChecks;
  document?: VDTDocument;
  /** Decode the deferred page tree once, even after the worker closes. */
  readDocument?: () => VDTDocument;
}

export type PrintedPdf = PublicationResult;

export interface PublishedBook extends PublicationResult {
  /** Files to place beside an IDML package, with their relative paths. */
  companions?: (Companion & { bytes: Uint8Array })[];
  /** File size, image changes and the delivery estimate, for EPUB. */
  epubReport?: EpubWeightReport;
}

export interface PrintReply extends Omit<PublishedBook, 'document' | 'readDocument'> {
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
function printAssets(request: PublicationInput) {
  const files: Asset[] = [];
  const handles = new Map<string, string>();
  const originals = new Map<string, string>();
  let next = 0;
  const add = (bytes?: Uint8Array, id?: string) => {
    let name = `assets/${next++}`;
    // Keep an intelligible link name inside the delivery. The host ID
    // never chooses a project directory or another resource's key.
    if (request.format === 'idml' && id && !id.startsWith('data:')) {
      const leaf = id.split(/[/\\]/).pop()?.replace(/[^a-zA-Z0-9._-]+/g, '-').slice(-56);
      if (leaf && !/^\.+$/.test(leaf)) name += '/' + leaf;
    }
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
    if (video) return {
      ...resource, video: {
        ...video,
        ...(video.fileId ? { fileId: file(video.fileId) } : {}),
        ...(video.poster?.fileId ? { poster: { ...video.poster, fileId: file(video.poster.fileId) } } : {}),
      },
    };
    return resource;
  };
  const options: ExportOptions = {};
  if (request.format === 'pdf') {
    options.pdf = { ...request.pdf, profileFile: request.outputProfile ? add(request.outputProfile) : undefined };
  } else if (request.format === 'html' || request.format === 'html-flow') {
    options.html = request.html;
  } else if (request.format === 'idml') {
    options.idml = request.idml;
    options.embedFonts = request.embedFonts ?? false;
  } else if (request.format === 'scorm') {
    options.scorm = { ...request.scorm, coverFile: request.cover ? add(request.cover) : undefined };
  } else if (request.format === 'epub' || request.format === 'epub-fixed') {
    options.epub = {
      coverFile: request.cover ? add(request.cover) : undefined,
      coverShowsFirstPage: request.coverShowsFirstPage, kindlePanelView: request.kindlePanelView,
    };
  }
  // Artwork in page furniture can live directly in the settings.
  // Map missing names too, so no reference can read a manifest file.
  const artwork = (v: unknown): unknown => {
    if (!v || typeof v !== 'object') return v;
    if (Array.isArray(v)) return v.map(artwork);
    return Object.fromEntries(Object.entries(v).map(([k, value]) => [
      k, (k === 'fileId' || k === 'printFileId' || k === 'pdfFileId') && typeof value === 'string' && value
        ? file(value) : artwork(value),
    ]));
  };
  const settings = request.format === 'idml' ? artwork(request.config) as PostextConfig | undefined : request.config;
  return { files, originals, prepare, options, settings };
}

/** Return host IDs, never the temporary project names, in findings. */
function findings(items: Diagnostic[], ids: Map<string, string>): Diagnostic[] {
  return items.map(d => {
    const name = d.details?.fileId;
    const fileId = typeof name === 'string' ? ids.get(name) : undefined;
    if (fileId === undefined) return d;
    const message = d.message.replace(/\bassets\/\d+(?:\/[\w.-]+)?/g, key => ids.get(key) ?? key);
    return { ...d, message, details: { ...d.details, fileId } };
  });
}

export interface CoverPreview {
  pages: number;
  document?: PrintReply['document'];
}

export type PublicationJob = AsyncGenerator<CoverPreview, PrintReply | undefined, PublicationCover | undefined>;

export async function* publish(
  layout: NativeLayout, request: PublicationInput, bundled: boolean, cancelled: () => boolean,
  composed: (progress: BuildProgress) => void, prepareCover: boolean,
): PublicationJob {
  const { session } = layout;
  const { config, source } = request;
  const { files, originals, prepare, options, settings } = printAssets(request);
  const chapter = 'content' in source;
  const content = chapter
    ? { ...source.content, resources: source.content.resources?.map(prepare) }
    : { markdown: '', resources: source.resources?.map(prepare) };
  const scores = contentHasScore(content) || (!chapter && source.chapters.some(c => markdownHasScore(c.markdown)));
  const [book] = await Promise.all([
    chapter ? undefined : manuscript({
      chapters: source.chapters, config: settings, resources: content.resources, lang: documentLanguageOf(config), start: source.start,
    }, request.metadata?.title ?? 'Document'),
    scores && initMusicEngine(),
    session.loadWriters(),
  ]);
  if (cancelled()) throw new DOMException('Aborted', 'AbortError');
  const input = book ? book.files() : chapterFiles(content, settings);
  const htmlVersions = request.format === 'html' || request.format === 'html-flow' ? request.versions : undefined;
  session.openProject([...input, ...files], {
    htmlVersions,
    idmlConditions: request.format === 'idml' ? request.conditions : undefined,
    fontMatching: 'css', ...(bundled ? { bundledFallbacks: true, fontFallback: 'requested' } : {}),
    ...(chapter && source.content.metadata ? { metadata: source.content.metadata } : {}),
  });
  const compose = () => {
    const first = session.compose();
    const summary = scores ? engraveScores(session) ?? first : first;
    const { parsedBlocks: blocks, passes } = summary.statistics;
    composed({ pages: summary.pages, pass: passes, blocks, totalBlocks: blocks });
    return summary;
  };
  const summary = compose();
  const epub = request.format === 'epub' || request.format === 'epub-fixed';
  if (epub && !session.capabilities().epubReport) throw new Error('This engine does not support EPUB covers and reports');
  const read = (first: boolean) => {
    // Defer the joined text, needed only to resolve viewer settings.
    if (!chapter) content.markdown = source.chapters.map(c => c.markdown).join('\n\n');
    return {
      tree: first ? session.pageDocument(0) : session.documentTree(), deferred: request.document === 'deferred',
      config: chapter ? documentSettings(session, content, config) : settingsWith(session, content, config),
      ...(resolveDebugConfig(config?.debug).warnings.missingFont ? { faces: layout.composedFaces() } : {}),
      ...(originals.size ? { originals } : {}),
    };
  };
  if (prepareCover) {
    if (!options.epub || options.epub.coverFile) throw new Error('Expected an EPUB without a cover');
    const cover = yield { pages: summary.pages, document: summary.pages ? read(true) : undefined };
    if (cover) {
      options.epub.cover = cover.bytes;
      options.epub.coverShowsFirstPage = cover.showsFirstPage;
    }
  }
  const diagnostics = findings(session.diagnostics(), originals);
  const initial = htmlVersions && request.document ? read(false) : undefined;
  if (htmlVersions) {
    const seen = new Set(diagnostics.map(d => JSON.stringify(d)));
    for (let i = 1; i < htmlVersions.length; i++) {
      if (cancelled()) throw new DOMException('Aborted', 'AbortError');
      if (session.nextHtmlVersion().name !== htmlVersions[i]) throw new Error('Unexpected HTML version');
      compose();
      for (const d of findings(session.diagnostics(), originals)) {
        const key = JSON.stringify(d);
        if (!seen.has(key)) {
          seen.add(key);
          diagnostics.push(d);
        }
      }
    }
  }
  const bytes = session.export(request.format, { metadata: request.metadata, ...options });
  const exportDiagnostics = findings(session.exportDiagnostics(), originals);
  const reply: PrintReply = { bytes, pages: summary.pages, diagnostics, exportDiagnostics };
  if (request.format === 'pdf' && request.checks) {
    const profile = request.checks === 'cmyk' ? options.pdf?.profileFile : undefined;
    const checks = session.printChecks(request.checks, profile);
    for (const issue of checks.issues) {
      if ('fileId' in issue) issue.fileId = originals.get(issue.fileId) ?? issue.fileId;
    }
    reply.checks = checks;
  }
  if (request.format === 'idml') {
    reply.companions = session.companions().map((entry, index) => {
      const bytes = session.companion(index);
      if (bytes.length !== entry.size) throw new Error('IDML companion size does not match the delivery');
      return { ...entry, bytes };
    });
  }
  if (epub) {
    const report = session.epubReport();
    if (!report || report.totalBytes !== bytes.length) throw new Error('Missing or inconsistent EPUB report');
    for (const change of report.images.changes) change.fileId = originals.get(change.fileId) ?? change.fileId;
    reply.epubReport = report;
  }
  if (request.document) reply.document = initial ?? read(false);
  return reply;
}
