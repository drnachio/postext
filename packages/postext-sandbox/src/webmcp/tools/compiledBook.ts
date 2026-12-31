// `sandbox_export` of a project compiled as its row of the Books panel
// does (#1526): a PDF, an HTML page or an EPUB 3 of a book that need not
// be on screen, in one of its languages, laid out apart from the book on
// screen.

import { htmlVersionLabel, metadataText, type PostextConfig, type VDTDocument } from 'postext';
import { rasterizeSvgWithDom, renderToPdf, type SvgRasterizer } from 'postext-pdf';
import { composeBookMemo } from '../../book/compose.js';
import { withConditionsOutput } from '../../book/conditionsOutput.js';
import { paginateBook } from '../../book/paginate.js';
import { layOutBookPrint } from '../../book/printChain.js';
import { withDefaultResourceTypes } from '../../context/defaultConfig.js';
import { ensureConfigFontsLoaded } from '../../controls/fonts/fontLoader.js';
import { withHyphenationLocale } from '../../controls/language/hyphenation.js';
import { compiledBaseName, type CompiledFormat } from '../../export/compileBook.js';
import { compileBraille } from '../../export/compileBraille.js';
import { compileHtmlPage, htmlVersionOrder, type HtmlCompileVersion } from '../../export/compileHtml.js';
import { isCompileCancelled } from '../../export/compileStore.js';
import { compileBits, compileJats } from '../../export/jats/compileJats.js';
import {
  BITS_VERSIONS, bitsCompileOptions, crossrefProblems, DEFAULT_JATS_CHOICES, jatsCompileOptions, JATS_FIGURES, JATS_MATH, JATS_NO_DOI, JATS_OUTPUTS, JATS_PROFILES,
  JATS_REFERENCES, JATS_TAG_SETS, JATS_VERSIONS, type JatsChoices,
} from '../../export/jats/jatsOptions.js';
import { sameLocaleTag } from '../../presets/locale.js';
import { publishPdf } from '../../viewport/pdf/nativePdf.js';
import { pdfArchiveSources } from '../../viewport/pdf/archiveSources.js';
import { createPdfFontProvider } from '../../viewport/pdf/pdfFontProvider.js';
import { pdfWarnings, pdfWriterSettings } from '../../viewport/pdf/pdfWriterOptions.js';
import { whenSettled, type SandboxToolHost } from '../host.js';
import { engineFallbackAnswer, engineFallbacksOnScreen } from './engineFallbacks.js';
import { ToolError } from '../modelContext.js';

/** Whether `sandbox_export` compiles from the Books panel: an html, a
 *  jats, a bits, a brf or a pef, or a pdf or an epub of a `book`. */
export const compilesFromLibrary = (format: string, args: Record<string, unknown>): format is CompiledFormat =>
  format === 'html' || format === 'jats' || format === 'bits' || format === 'brf' || format === 'pef' || (args.book !== undefined && (format === 'pdf' || format === 'epub'));

/** `sandbox_export`'s `htmlVersions` parameter (#1986). */
export const HTML_EXPORT_PARAMS = {
  htmlVersions: {
    type: 'boolean',
    description: 'html: write one self-contained page carrying every variant of the book\'s conditions.variants with a switcher for the reader.',
  },
} as const;

/** `sandbox_export`'s `jats` parameter (#1964), as the Books panel's
 *  "Export JATS…" dialog asks it. */
export const JATS_EXPORT_PARAMS = {
  jats: {
    type: 'object',
    description: 'jats: how the article is written (each left out: the dialog\'s default). output: xml (the XML, zipped with its figures when it has any), pmc (PubMed Central package with the book\'s PDF), meca (NISO MECA package) or crossref (the Crossref deposit of the article\'s DOI, which needs crossref.depositorName, depositorEmail and registrant). The answer lists the writer\'s and the checks\' warnings.',
    properties: {
      output: { type: 'string', enum: [...JATS_OUTPUTS] },
      tagSet: { type: 'string', enum: [...JATS_TAG_SETS] },
      version: { type: 'string', enum: [...JATS_VERSIONS] },
      profile: { type: 'string', enum: [...JATS_PROFILES] },
      math: { type: 'string', enum: [...JATS_MATH] },
      references: { type: 'string', enum: [...JATS_REFERENCES], description: 'both: structured and as the citation style prints them; element: structured; mixed: as printed.' },
      figures: { type: 'string', enum: [...JATS_FIGURES] },
      crossref: {
        type: 'object',
        properties: {
          depositorName: { type: 'string' },
          depositorEmail: { type: 'string' },
          registrant: { type: 'string' },
          resourceUrl: { type: 'string', description: 'The article\'s landing page (default: its DOI link).' },
        },
        additionalProperties: false,
      },
    },
    additionalProperties: false,
  },
  bits: {
    type: 'object',
    description: 'bits: how the book is written in BITS XML (#2005), as the Books panel\'s "Export BITS…" asks it (each left out: the dialog\'s default). The answer lists the writer\'s and the checks\' warnings.',
    properties: {
      version: { type: 'string', enum: [...BITS_VERSIONS] },
      math: { type: 'string', enum: [...JATS_MATH] },
      references: { type: 'string', enum: [...JATS_REFERENCES], description: 'both: structured and as the citation style prints them; element: structured; mixed: as printed.' },
      figures: { type: 'string', enum: [...JATS_FIGURES] },
    },
    additionalProperties: false,
  },
} as const;

/** The dialog's choices from the tool's `jats` argument. */
export function jatsChoicesOf(arg: unknown): JatsChoices {
  const a = (arg && typeof arg === 'object' ? arg : {}) as Partial<Omit<JatsChoices, 'crossref'>> & { crossref?: Partial<JatsChoices['crossref']> };
  const choices: JatsChoices = { ...DEFAULT_JATS_CHOICES, ...a, crossref: { ...DEFAULT_JATS_CHOICES.crossref, ...a.crossref } };
  if (choices.output === 'crossref') {
    const bad = crossrefProblems(choices.crossref);
    if (bad.length > 0) throw new ToolError(`A Crossref deposit needs jats.crossref.depositorName, a valid depositorEmail and registrant (and resourceUrl, if given, as an http(s) address): check ${bad.join(', ')}.`);
  }
  return choices;
}

/** The dialog's choices from the tool's `bits` argument. */
export function bitsChoicesOf(arg: unknown): JatsChoices {
  const a = (arg && typeof arg === 'object' ? arg : {}) as { version?: JatsChoices['bitsVersion'] } & Partial<Pick<JatsChoices, 'math' | 'references' | 'figures'>>;
  const { version, ...rest } = a;
  return { ...DEFAULT_JATS_CHOICES, ...rest, ...(version ? { bitsVersion: version } : {}) };
}

type SampleFormat = 'html' | 'jats' | 'bits' | 'brf' | 'pef';

const isSampleFormat = (format: CompiledFormat): format is SampleFormat =>
  format === 'html' || format === 'jats' || format === 'bits' || format === 'brf' || format === 'pef';

let sampleBuilds = 0;

const safeRasterizeSvg: SvgRasterizer = async (svgText, widthPx, heightPx) => {
  try {
    return await rasterizeSvgWithDom(svgText, widthPx, heightPx);
  } catch {
    return null;
  }
};

/** Compile the sample book currently on screen in-memory (no project record). */
async function compileOpenSample(
  host: SandboxToolHost,
  args: Record<string, unknown>,
  format: SampleFormat,
  signal?: AbortSignal,
): Promise<{ file: { name: string; bytes: Uint8Array; mime: string }; about: Record<string, unknown> }> {
  const s = host.store.getSnapshot();
  const preset = s.presetSummaries.find((p) => p.id === s.activePresetId);
  const sampleName = preset?.name ?? s.activePresetId;
  const openLocale = s.presetApplied?.presetId === s.activePresetId ? s.presetApplied.locale : undefined;
  const editionLocale = s.config.locale ?? openLocale ?? s.locale;
  const { chapters, resources } = s;
  const config = withDefaultResourceTypes(s.config, s.locale);
  const title = metadataText(composeBookMemo(chapters).metadata.title) || sampleName;
  const baseName = compiledBaseName(title);
  const book = { kind: 'sample' as const, id: s.activePresetId, language: editionLocale };

  const clientId = `webmcp:sample:${format}:${++sampleBuilds}`;
  const cancel = () => host.layout.cancel(clientId);
  signal?.addEventListener('abort', cancel, { once: true });
  const build = (content: Parameters<SandboxToolHost['layout']['build']>[0]['content'], cfg: PostextConfig, opts: { cacheKey: string }) =>
    host.layout.build({ clientId, priority: 'pdf', content, config: cfg, cacheKey: opts.cacheKey });

  try {
    if (format === 'jats') {
      const jats = jatsCompileOptions(jatsChoicesOf(args.jats));
      const out = await compileJats({
        chapters,
        ...(s.bookStart ? { start: s.bookStart } : {}),
        config: withConditionsOutput(config, 'html'),
        resources,
        locale: editionLocale,
        options: jats,
        baseName,
        rasterizeSvg: safeRasterizeSvg,
        ...(jats.output === 'pmc' ? {
          pdf: async () => {
            await whenSettled(host, { signal });
            const effective = withConditionsOutput(withHyphenationLocale(config, s.locale), 'pdf');
            if (host.layout.printPdf) {
              const out = await publishPdf({
                print: host.layout.printPdf, chapters, resources, config: effective, authored: s.config,
                start: host.store.getPlan(s).chapters[0]?.continuation, signal, onWarning: pdfWarnings().onWarning,
              });
              return out.bytes;
            }
            await ensureConfigFontsLoaded(effective, chapters.map((c) => c.markdown)).catch(() => undefined);
            const docs = await layOutBookPrint({ plan: host.store.getPlan(s), chapters, resources, config: effective, build });
            const { resourceBytes, previewBytes, ...settings } = await pdfWriterSettings(effective, resources);
            const { onWarning } = pdfWarnings();
            const archiveSources = pdfArchiveSources(chapters, s.config, resources);
            return renderToPdf(docs, {
              ...settings,
              ...(archiveSources ? { archiveSources } : {}),
              resourceBytes: (id) => resourceBytes.get(id),
              ...(previewBytes ? { previewBytes: (id: string) => previewBytes.get(id) } : {}),
              fontProvider: createPdfFontProvider(),
              rasterizeSvg: safeRasterizeSvg,
              onWarning,
            });
          },
        } : {}),
        onProgress: () => undefined,
      });
      return {
        file: { name: out.fileName, bytes: out.bytes, mime: out.mime },
        about: { book, jatsWarnings: out.result.warnings, ...(jats.output === 'pmc' ? engineFallbacksOnScreen(host) : {}) },
      };
    }

    if (format === 'bits') {
      const out = await compileBits({
        chapters,
        ...(s.bookStart ? { start: s.bookStart } : {}),
        config: withConditionsOutput(config, 'html'),
        resources,
        locale: editionLocale,
        options: bitsCompileOptions(bitsChoicesOf(args.bits)),
        baseName,
        rasterizeSvg: safeRasterizeSvg,
        title: sampleName,
        onProgress: () => undefined,
      });
      return {
        file: { name: out.fileName, bytes: out.bytes, mime: out.mime },
        about: { book, jatsWarnings: out.warnings },
      };
    }

    if (format === 'brf' || format === 'pef') {
      const out = await compileBraille({
        chapters,
        config: withConditionsOutput(config, 'html'),
        resources,
        locale: editionLocale,
        title: sampleName,
        format,
        baseName,
      });
      return {
        file: { name: out.fileName, bytes: out.bytes, mime: out.mime },
        about: { book, pages: out.pages, ...(out.warnings.length > 0 ? { warnings: out.warnings } : {}) },
      };
    }

    // format === 'html'
    await whenSettled(host, { signal });
    const effective = withConditionsOutput(withHyphenationLocale(config, s.locale), 'html');
    await ensureConfigFontsLoaded(effective, chapters.map((c) => c.markdown)).catch(() => undefined);
    const variantNames = args.htmlVersions === true ? Object.keys(effective.conditions?.variants ?? {}) : [];
    const versions: HtmlCompileVersion[] = [];
    for (const name of htmlVersionOrder(variantNames, effective.conditions?.active)) {
      const as = (c: PostextConfig): PostextConfig => ({ ...c, conditions: { ...c.conditions, active: name } });
      const { plan } = await paginateBook({
        chapters,
        config: as(config),
        effective: as(effective),
        resources,
        ...(s.bookStart ? { start: s.bookStart } : {}),
        layouts: {},
        build: (content, c, cacheKey) => build(content, c, { cacheKey }),
      });
      const vDocs = await layOutBookPrint({ plan, chapters, resources, config: as(effective), build });
      versions.push({ name, label: htmlVersionLabel(effective.conditions, name), docs: vDocs });
    }
    const docs: VDTDocument[] = versions[0]?.docs ?? await layOutBookPrint({
      plan: host.store.getPlan(s),
      chapters,
      resources,
      config: effective,
      build,
    });
    if (docs.length === 0) throw new Error('No chapters to compile');
    const pages = docs.reduce((n, d) => n + d.pages.length, 0);
    const page = await compileHtmlPage({
      versions: versions.length > 0 ? versions : [{ name: '', label: '', docs }],
      config: effective,
      markdowns: chapters.map((c) => c.markdown),
      resources,
      title: sampleName,
      lang: effective.locale ?? editionLocale,
    });
    const bytes = new TextEncoder().encode(page.html);
    return {
      file: { name: `${baseName}.html`, bytes, mime: 'text/html;charset=utf-8' },
      about: { book, pages, ...engineFallbacksOnScreen(host), ...(page.warnings.length > 0 ? { warnings: page.warnings } : {}) },
    };
  } catch (err) {
    if (err instanceof ToolError || (err instanceof DOMException && err.name === 'AbortError')) throw err;
    if (err instanceof Error && err.message === JATS_NO_DOI) throw new ToolError('A Crossref deposit needs the article\'s DOI: set article.doi in the first chapter\'s front matter.');
    throw new ToolError(`The ${format} could not be written: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    signal?.removeEventListener('abort', cancel);
  }
}

/** Compile the project `args.book` names (or the book on screen for html,
 *  jats, bits, brf or pef without it): the file and what the answer says of it. */
export async function compileFromLibrary(
  host: SandboxToolHost,
  args: Record<string, unknown>,
  format: CompiledFormat,
  signal?: AbortSignal,
): Promise<{ file: { name: string; bytes: Uint8Array; mime: string }; about: Record<string, unknown> }> {
  const s = host.store.getSnapshot();
  const other = args.book as { kind: 'sample' | 'project'; id: string; language?: string } | undefined;
  if (args.scope !== undefined) throw new ToolError('"scope" goes with the pdf of the book on screen: a book compiled from the Books panel is written whole.');
  const openSample = s.activeProjectId === null && isSampleFormat(format)
    && (other === undefined || (other.kind === 'sample' && other.id === s.activePresetId));
  if (openSample) {
    const openLocale = s.presetApplied?.presetId === s.activePresetId ? s.presetApplied.locale : undefined;
    if (other?.language && openLocale && !sameLocaleTag(other.language, openLocale)) {
      throw new ToolError(`The sample ${JSON.stringify(s.activePresetId)} is open in ${openLocale}, not ${other.language}. Open the ${other.language} edition first (sandbox_open_book), or copy it into a project.`);
    }
    return compileOpenSample(host, args, format, signal);
  }
  if (other?.kind === 'sample') throw new ToolError(`A ${format} is written of one of the reader's projects. Open the sample (sandbox_open_book) to write it from its tab, or copy it into a project first.`);
  const id = other?.id ?? s.activeProjectId;
  if (!id) throw new ToolError(`A${format === 'html' ? 'n' : ''} ${format} is written of one of the reader's projects: give "book", or open a project first.`);
  if (!s.projects.some((p) => p.id === id)) throw new ToolError(`No project with id ${JSON.stringify(id)}. The projects: ${s.projects.map((p) => `${p.id} (${p.name})`).join(', ') || 'none'}.`);
  try {
    const book = await host.store.projectActions.compile(id, format, {
      ...(other?.language ? { locale: other.language } : {}),
      ...(args.epubLayout ? { epubLayout: args.epubLayout as 'fixed' | 'reflowable' } : {}),
      ...(format === 'jats' ? { jats: jatsCompileOptions(jatsChoicesOf(args.jats)) } : {}),
      ...(format === 'bits' ? { bits: bitsCompileOptions(bitsChoicesOf(args.bits)) } : {}),
      ...(format === 'html' && args.htmlVersions === true ? { htmlVersions: true } : {}),
    });
    return {
      file: { name: book.fileName, bytes: book.bytes, mime: book.mime },
      about: {
        book: { kind: 'project', id, language: book.locale },
        ...(format === 'jats' || format === 'bits' ? {} : { pages: book.pages }), // braille pages for a brf or a pef
        ...(book.warnings.length > 0 ? { warnings: book.warnings } : {}),
        ...(book.epubNotices && book.epubNotices.length > 0 ? { epubWarnings: book.epubNotices } : {}),
        ...(book.jatsWarnings ? { jatsWarnings: book.jatsWarnings } : {}),
        ...engineFallbackAnswer(book.engineFallbacks),
      },
    };
  } catch (err) {
    if (err instanceof Error && err.message === JATS_NO_DOI) throw new ToolError('A Crossref deposit needs the article\'s DOI: set article.doi in the first chapter\'s front matter.');
    if (isCompileCancelled(err)) throw new ToolError(`The ${format} was cancelled before it was written (the reader stopped it, or the book was deleted).`);
    throw new ToolError(`The ${format} could not be written: ${err instanceof Error ? err.message : String(err)}`);
  }
}
