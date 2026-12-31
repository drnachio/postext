// A book of the Books panel compiled to one file, PDF, HTML or EPUB 3, in
// the language asked for, whether or not it is the book open (#1526).
//
// It runs in a worker of its own (`compile.worker.ts`), never on the page:
// the font loader, the layout service and the stores are modules, and a
// worker has its own instances of them. The registry of custom fonts set
// here is the compiled book's alone, the layout service here starts its
// own layout worker (its own faces, measurements and documents), and the
// PDF's font provider and the EPUB's and HTML's fonts read that registry.
// The open book's registry, its layout worker, its caches and its stored
// layouts are never touched: setting another book's fonts on the page
// would have the provider put the open book's back at its next render
// (`fontsAndGc.ts`) and the open book's viewers lay out again with
// foreign faces.
//
// For PDF, EPUB and HTML the installed worker composes the source book
// in a private Rust session. The checkout comparison can still follow
// stored chapter layouts and supply already composed pages. The EPUB
// cover comes from the print jacket, a separate picture or the first
// page. The host can rasterize it while the book waits.

import { metadataText, htmlVersionLabel, type PostextConfig } from 'postext';
import { renderToEpub, type EpubLayout } from 'postext-epub';
import { renderToPdf, type PdfPageRasterizer, type SvgRasterizer } from 'postext-pdf';
import { composeBookMemo } from '../book/compose.js';
import { paginateBook } from '../book/paginate.js';
import { layOutBookPrint } from '../book/printChain.js';
import { withConditionsOutput } from '../book/conditionsOutput.js';
import { withDefaultResourceTypes } from '../context/defaultConfig.js';
import type { PdfFontCheck } from '../controls/fonts/pdfFontWarnings.js';
import { setCustomFonts } from '../controls/fonts/fontLoader.js';
import { withHyphenationLocale } from '../controls/language/hyphenation.js';
import { epubOwnCover } from '../epub/cover.js';
import { epubFileName } from '../epub/metadata.js';
import { publishEpub } from '../epub/native.js';
import { epubNotices, epubWriterOptions, type EpubNotice } from '../epub/write.js';
import { getChapterLayouts } from '../storage/layouts.js';
import { getProject } from '../storage/projects.js';
import { createPdfFontProvider } from '../viewport/pdf/pdfFontProvider.js';
import { publishPdf } from '../viewport/pdf/nativePdf.js';
import { pdfWarnings, pdfWriterSettings } from '../viewport/pdf/pdfWriterOptions.js';
import { pdfArchiveSources } from '../viewport/pdf/archiveSources.js';
import { adoptLayoutEngine, type LayoutEngineInEffect } from '../worker/layoutEngine.js';
import { createLayoutService } from '../worker/LayoutService.js';
import type { LayoutService } from '../worker/LayoutService.js';
import { compiledBookCover, declareFaces } from './compileCover.js';
import { printedFrontCover } from '../cover/printedCover.js';
import type { EngineNotice } from '../book/engineNotices.js';
import { engineNoticesOf } from './compileEngine.js';
import { compiledEdition } from './edition.js';
import { compileHtmlPage, htmlVersionOrder, publishHtml, type HtmlCompileVersion } from './compileHtml.js';
import type { JatsWarning } from 'postext/jats';
import { compileBits, compileJats } from './jats/compileJats.js';
import { compileBraille } from './compileBraille.js';
import type { BitsCompileOptions, JatsCompileOptions } from './jats/jatsOptions.js';

/** `jats`: a journal article in JATS XML, or a package or deposit of it
 *  (#1964), as `CompileRequest.jats` asks; `bits`: the book in BITS XML
 *  (#2005), as `CompileRequest.bits` asks; `brf` and `pef`: the book in
 *  braille (#1977), as its `braille` settings say. */
export type CompiledFormat = 'pdf' | 'html' | 'epub' | 'jats' | 'bits' | 'brf' | 'pef';

export interface CompileRequest {
  projectId: string;
  format: CompiledFormat;
  /** The edition, by language tag; the one the record opens with when
   *  left out. */
  locale?: string;
  /** The interface language: the resource types and the hyphenation of a
   *  book that names no language follow it, as on screen. */
  uiLocale: string;
  /** The EPUB's rendition. */
  epubLayout: EpubLayout;
  /** Where catalogue output profiles are fetched from (absolute). */
  profileBaseUrl: string;
  /** The engine the page settled (#2805); TypeScript when left out. */
  engine?: LayoutEngineInEffect;
  /** What a `jats` compilation writes. */
  jats?: JatsCompileOptions;
  /** What a `bits` compilation writes. */
  bits?: BitsCompileOptions;
  /** An HTML page with every variant of the book's `conditions.variants`,
   *  each laid out on its own, and a switcher for the reader (#1986). */
  htmlVersions?: boolean;
}

/** Where a compilation stands: the chapters paginated, the chapters laid
 *  out, then the writer's steps as the EPUB tab counts them (the fonts and
 *  pictures gathered, the pages or documents written, the package). */
export interface CompileProgress {
  phase: 'paginate' | 'layout' | 'inputs' | 'documents' | 'resources' | 'package';
  done: number;
  total: number;
}

export interface CompiledBook {
  bytes: Uint8Array;
  fileName: string;
  mime: string;
  pages: number;
  /** The edition compiled. */
  locale: string;
  /** What the PDF or HTML writer could not do as asked, as sentences. */
  warnings: string[];
  /** The EPUB writer's warnings, said in the interface's words by the page
   *  (`noticeText`). */
  epubNotices?: EpubNotice[];
  /** A PDF's font checks (the Checks panel's, for the book open). */
  fontChecks?: PdfFontCheck[];
  /** A JATS or BITS file's warnings: the writer's and its checks' (#1964,
   *  #2005). */
  jatsWarnings?: JatsWarning[];
  /** What the TypeScript engine laid out while the native one was asked
   *  for (#2805). */
  engineFallbacks?: EngineNotice[];
}

/** What the compilation asks of the page. */
export interface CompileHost {
  onProgress: (progress: CompileProgress) => void;
  /** An SVG as a bitmap: one the PDF cannot draw as vectors, or a picture
   *  of the page painted as the EPUB's cover. */
  rasterizeSvg: SvgRasterizer;
  /** A placed PDF as a bitmap, for a PDF/A file that cannot take it as it
   *  is (#1997). */
  rasterizePdf?: PdfPageRasterizer;
  /** The layout service (a test's stub); one of its own by default. */
  layoutService?: () => LayoutService;
}

/** A file name from the book's title. */
export const compiledBaseName = (title: string): string => title.replace(/[^\p{L}\p{N}_-]+/gu, '-').replace(/^-+|-+$/g, '') || 'book';

function pdfNotices(fontChecks: ReturnType<typeof pdfWarnings>['fontChecks']) {
  return fontChecks.map((w) => (w.kind === 'missingImage'
    ? `picture ${w.resourceId ?? w.fileId} could not be read or embedded: the PDF shows a placeholder in its place`
    : w.message.replace(/^postext-pdf: /, '')));
}

/** Lay the book out and write it as `request.format`. */
export async function compileBook(request: CompileRequest, host: CompileHost): Promise<CompiledBook> {
  if (request.engine) adoptLayoutEngine(request.engine);
  const record = await getProject(request.projectId);
  if (!record) throw new Error('Project not found');
  const edition = compiledEdition(record, request.locale, request.uiLocale);
  if (!edition) throw new Error(`The book has no edition in "${request.locale}"`);
  const { chapters, resources, start } = edition.content;
  // As the book is opened (`applyRecord`): its configuration with the
  // resource types filled in, the hyphenation fallback of the interface.
  const config = withDefaultResourceTypes(edition.content.config, request.uiLocale);
  if (request.format === 'jats') {
    // Written from the Markdown; laid out only for the PMC package's PDF.
    const jats = request.jats ?? { settings: {}, output: 'xml' as const };
    const title = metadataText(composeBookMemo(chapters).metadata.title) || edition.name;
    let pdf: CompiledBook | undefined;
    const out = await compileJats({
      chapters, ...(start ? { start } : {}), config: withConditionsOutput(config, 'html'), resources, locale: edition.locale, options: jats,
      baseName: compiledBaseName(title), rasterizeSvg: host.rasterizeSvg,
      pdf: async () => (pdf = await compileBook({ ...request, format: 'pdf' }, host)).bytes,
      onProgress: (phase, done, total) => host.onProgress({ phase, done, total }),
    });
    return {
      bytes: out.bytes, fileName: out.fileName, mime: out.mime, pages: 0, locale: edition.locale,
      warnings: [], jatsWarnings: out.result.warnings,
      ...(pdf?.engineFallbacks ? { engineFallbacks: pdf.engineFallbacks } : {}),
    };
  }
  if (request.format === 'bits') {
    // Written from the Markdown, no layout.
    const title = metadataText(composeBookMemo(chapters).metadata.title) || edition.name;
    const out = await compileBits({
      chapters, ...(start ? { start } : {}), config: withConditionsOutput(config, 'html'), resources, locale: edition.locale, options: request.bits ?? { settings: {} },
      baseName: compiledBaseName(title), rasterizeSvg: host.rasterizeSvg, title: edition.name,
      onProgress: (phase, done, total) => host.onProgress({ phase, done, total }),
    });
    return { bytes: out.bytes, fileName: out.fileName, mime: out.mime, pages: 0, locale: edition.locale, warnings: [], jatsWarnings: out.warnings };
  }
  if (request.format === 'brf' || request.format === 'pef') {
    // Written from the Markdown on braille pages, no layout.
    const title = metadataText(composeBookMemo(chapters).metadata.title) || edition.name;
    const out = await compileBraille({
      chapters, config: withConditionsOutput(config, 'html'), resources, locale: edition.locale, title: edition.name,
      format: request.format, baseName: compiledBaseName(title),
    });
    return { ...out, locale: edition.locale };
  }
  // A book with conditions is built for the format's output (#1960).
  const effective = withConditionsOutput(withHyphenationLocale(config, request.uiLocale), request.format);
  // This worker's registry, the compiled book's alone (see above).
  setCustomFonts(config.customFonts, { newBook: true });
  const service = host.layoutService?.() ?? createLayoutService();
  try {
    if (request.format === 'pdf' && service.printPdf) {
      host.onProgress({ phase: 'inputs', done: 0, total: 1 });
      const { onWarning, fontChecks } = pdfWarnings();
      const { bytes, pages } = await publishPdf({
        print: service.printPdf, chapters, start, config: effective, authored: edition.content.config, resources,
        profileBaseUrl: request.profileBaseUrl, onWarning,
        onComposed: p => host.onProgress({ phase: 'documents', done: 0, total: p.pages }),
      });
      const title = metadataText(composeBookMemo(chapters).metadata.title) || edition.name;
      host.onProgress({ phase: 'documents', done: pages, total: pages });
      return { pages, locale: edition.locale, bytes, fileName: `${compiledBaseName(title)}.pdf`,
        mime: 'application/pdf', warnings: pdfNotices(fontChecks), fontChecks };
    }
    const variants = request.format === 'html' && request.htmlVersions
      ? htmlVersionOrder(Object.keys(effective.conditions?.variants ?? {}), effective.conditions?.active) : [];
    if (request.format === 'html' && service.publish) {
      if (!chapters.length) throw new Error('No chapters to compile');
      host.onProgress({ phase: 'inputs', done: 0, total: 1 });
      const result = await publishHtml({
        publish: service.publish, chapters, resources, start, config: effective,
        title: edition.name, language: effective.locale ?? edition.locale, variants,
        onVersion: (done, total) => host.onProgress({ phase: 'layout', done, total }),
      });
      const title = metadataText(composeBookMemo(chapters).metadata.title) || edition.name;
      host.onProgress({ phase: 'documents', done: 1, total: 1 });
      return { ...result, locale: edition.locale, fileName: `${compiledBaseName(title)}.html`, mime: 'text/html;charset=utf-8' };
    }
    const build = (content: Parameters<LayoutService['build']>[0]['content'], cfg: PostextConfig, cacheKey: string) =>
      service.build({ clientId: 'compile', priority: 'pdf', content, config: cfg, cacheKey });
    const nativeEpub = request.format === 'epub' ? service.publish : undefined;
    const stored = nativeEpub ? {} : await getChapterLayouts(chapters.map((c) => c.id)).catch(() => ({}));
    const layOutAs = async (cfg: PostextConfig, eff: PostextConfig, layouts: typeof stored) => {
      const { plan } = await paginateBook({
        chapters, config: cfg, effective: eff, resources, ...(start ? { start } : {}), layouts, build,
        onChapter: (done, total) => host.onProgress({ phase: 'paginate', done, total }),
      });
      return layOutBookPrint({
        plan, chapters, resources, config: eff,
        build: (content, c, opts) => build(content, c, opts.cacheKey),
        onChapter: (done, total) => host.onProgress({ phase: 'layout', done, total }),
      });
    };
    // Every version on one HTML page (#1986): each variant laid out on its
    // own (the stored records are the version on screen's), the one the
    // book is set to first.
    const engine = engineNoticesOf(chapters);
    const versions: HtmlCompileVersion[] = [];
    for (const name of variants) {
      const as = (c: PostextConfig): PostextConfig => ({ ...c, conditions: { ...c.conditions, active: name } });
      versions.push({ name, label: htmlVersionLabel(effective.conditions, name), docs: await layOutAs(as(config), as(effective), {}) });
      engine.gather();
    }
    const docs = nativeEpub ? [] : versions[0]?.docs ?? await layOutAs(config, effective, stored);
    if (!(nativeEpub ? chapters : docs).length) throw new Error('No chapters to compile');
    const pages = docs.reduce((n, d) => n + d.pages.length, 0);
    const metadata = composeBookMemo(chapters).metadata;
    const title = metadataText(metadata.title) || edition.name;
    const base = { pages, locale: edition.locale };
    host.onProgress({ phase: 'inputs', done: 0, total: 1 });

    if (request.format === 'pdf') {
      const { resourceBytes, previewBytes, ...settings } = await pdfWriterSettings(effective, resources, { profileBaseUrl: request.profileBaseUrl });
      // As the PDF tab routes them: the font checks are kept (the Checks
      // panel's, and the notice's), the rest goes to the console.
      const { onWarning, fontChecks } = pdfWarnings();
      // A PDF/A-3 or 4f copy's attachments (#1962): the config as stored.
      const archiveSources = pdfArchiveSources(chapters, edition.content.config, resources);
      const bytes = await renderToPdf(docs, {
        ...settings,
        ...(archiveSources ? { archiveSources } : {}),
        resourceBytes: (id) => resourceBytes.get(id),
        ...(previewBytes ? { previewBytes: (id: string) => previewBytes.get(id) } : {}),
        fontProvider: createPdfFontProvider(),
        rasterizeSvg: host.rasterizeSvg,
        ...(host.rasterizePdf ? { rasterizePdf: host.rasterizePdf } : {}),
        onWarning,
        onProgress: (p) => { if (p.phase === 'pages') host.onProgress({ phase: 'documents', done: p.pages, total: p.totalPages }); },
      });
      const warnings = pdfNotices(fontChecks);
      return { ...base, bytes, fileName: `${compiledBaseName(title)}.pdf`, mime: 'application/pdf', warnings, fontChecks, ...engine.result() };
    }

    if (request.format === 'epub') {
      const { note, notices } = epubNotices();
      const { options, metadata: meta, registered, provideCover } = await epubWriterOptions({
        docs: nativeEpub ? undefined : docs, chapters, config: effective, layout: request.epubLayout,
        identity: { kind: 'project', id: record.id, name: edition.name },
        locale: request.uiLocale,
        // The front of the print cover first (#1669), laid out on this
        // worker's service and painted here with the book's faces.
        cover: async (coverTitle, pages, first) => (await printedFrontCover(
          { config: effective, chapters, resources, coverMarkdown: edition.content.coverMarkdown, bookPages: {}, pages },
          coverTitle,
          {
            build: (content, cfg) => service.build({ clientId: 'compile', priority: 'pdf', content, config: cfg }),
            fonts: async (cfg, md, doc) => { if (doc) await declareFaces(doc, cfg, md); },
            rasterize: host.rasterizeSvg,
          },
        ))
          ?? (await epubOwnCover(coverTitle, record.thumbnail ? { projectThumbnail: record.thumbnail } : {}))
          ?? compiledBookCover(first(), { config: effective, resources, markdown: chapters[0]?.markdown ?? '' }, coverTitle, host.rasterizeSvg),
        note,
      });
      options.onProgress = p => host.onProgress({ phase: p.phase, done: p.done, total: p.total });
      const result = nativeEpub
        ? await publishEpub({ publish: nativeEpub, chapters, resources, start, config: effective, options, registered, provideCover })
        : { bytes: await renderToEpub(docs, options), pages };
      return { ...base, pages: result.pages, bytes: result.bytes, fileName: epubFileName(meta.title), mime: 'application/epub+zip', warnings: [], epubNotices: notices, ...engine.result() };
    }

    // HTML: one self-contained page, the pictures and fonts inside.
    host.onProgress({ phase: 'documents', done: 0, total: 1 });
    const page = await compileHtmlPage({
      versions: versions.length > 0 ? versions : [{ name: '', label: '', docs }],
      config: effective, markdowns: chapters.map((c) => c.markdown), resources, title: edition.name, lang: effective.locale ?? edition.locale,
    });
    const bytes = new TextEncoder().encode(page.html);
    return { ...base, bytes, fileName: `${compiledBaseName(title)}.html`, mime: 'text/html;charset=utf-8', warnings: page.warnings, ...engine.result() };
  } finally {
    service.dispose();
  }
}
