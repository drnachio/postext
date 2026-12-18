import { startPdfMaths } from './structure/formulaAlt.js';
import { FormFieldRegistry, type PdfFormOptions } from './forms.js';
import { FormFonts } from './formFonts.js';
export type { PdfFormOptions } from './forms.js';
export type { PdfFormFont } from './formFonts.js';
import './text/shapedText.js';
import './text/verticalText.js';
import { PDFDocument, ReadingDirection, PDFName } from 'pdf-lib';
import { type ResourceBytesProvider, type SvgRasterizer, type ResourceImageMap, preloadResourceImages } from './blocks/renderResourceBlock.js';
import fontkit from '@pdf-lib/fontkit';
import { type PdfColorSpace, type PdfConformance, type PdfFormulaMathML, type PrintConfig, type VDTDocument, shapingLanguageOf, readTdm, documentLanguageOf, formNumberStyle, formOptionsOf, type ResolvedPrintConfig, resolvePrintConfig, outputProfileInfo, parseIccProfile, loadOutputProfile, type IccProfile, type CmykPercent, authoredCmykColors, authoredSpotColors, overprintColors, type ResolvedSpotColor } from 'postext';
import { type ColorMode, type PrintColorMode, createPrintColorMode } from '../print/colorMode.js';
import { screenVarnishHexes, spotFinishNotes, withInkFinishes, withScreenVarnish, type SpotFinishNote } from '../print/finishes.js';
import { DieLineWriter } from './page/dieLine.js';
import { runPagePrintPass } from '../print/printPass.js';
import { writePdfX } from '../print/pdfx.js';
import { writeTdmXmp } from '../archive/tdm.js';
import { type PdfFontProvider, type PdfFontAnswer, type PdfFontFile, type PdfFontFileDeclaration, type PdfFontRequest, withBareFiles, FontCache } from '../fontCache.js';
import { codePointNeedsComplexShaping, loadComplexShaper } from '../complexShaping.js';
import type { HarfBuzzWasmSource } from 'postext/shaping';
import { type FontText, collectFontText } from './text/fontHelpers.js';
import type { ResourceRenderContext } from './blocks/blockRender.js';
import { addOutlines } from './structure/outlines.js';
import { addPageLabels } from './page/pageLabels.js';
import { preloadScoreDrawings } from './blocks/scoreRender.js';
import { LinkRegistry } from './structure/links.js';
import { StructTree } from './structure/tagging.js';
import { StructureFlow } from './structure/structureFlow.js';
import { metadataString, documentTitle, languageTag } from './renderToPdf/metadata.js';
import { renderConformance, finishConformance } from './renderToPdf/conformance.js';
import { withFlatTransparency, flatScopeOf, paperOf } from '../archive/flatten.js';
import type { ArchiveSources } from '../archive/attachments.js';
import { placedPdfMessage, type PdfPageRasterizer, type PlacedPdfArchive } from '../archive/placed/index.js';
import { renderPage } from './renderToPdf/paintPage.js';
import { type PdfWarning, fontFallbackWarning, fileIssueWarning, missingGlyphWarning } from './renderToPdf/warnings.js';

export type { PdfConformanceWarning, PdfFormFieldWarning, PdfPrintWarning, PdfComplexShapingWarning, PdfFontFallbackWarning, PdfMissingGlyphWarning, PdfVariableFontWarning, PdfCffEmbeddedWholeWarning, PdfWarning, PdfFontWarning } from './renderToPdf/warnings.js';

/** Options of `renderToPdf`: fonts, image bytes, colour, accessibility, print
 *  production and progress. */
export interface RenderToPdfOptions {
  fontProvider: PdfFontProvider;
  /** How form fields (chips with a `field`, #1445) write numbers: the
   *  currency symbol and its side, and the separators (from the document
   *  language when unset), and the face fields show values in (`font`,
   *  the chip's by default, embedded whole). The canvas takes the same
   *  option (`RenderPageOptions.forms`), so its preview matches. Unset
   *  fields come from the first document's `config.pdfGeneration.forms`. */
  forms?: PdfFormOptions;
  pageNegative?: boolean;
  /** Emit a PDF outline tree (bookmarks) so readers can jump between
   *  headings. When omitted, the first document's
   *  `config.pdfGeneration.outlines`, else true. */
  outlines?: boolean;
  /** Force every colour in the rendered output through the given PDF colour
   *  space. When omitted, the first document's `config.pdfGeneration`
   *  (`colorSpace`, while its `forceColorSpace` is on), else `'rgb'`
   *  (pdf-lib's native output). In `'cmyk'`, crop marks are painted in
   *  registration colour (the `/All` separation), so they print on every
   *  plate. */
  colorSpace?: PdfColorSpace;
  /** Resolver for resource binary bytes by `fileId`. The bytes are sniffed:
   *  bitmaps embed as images, SVG markup is emitted as vector paths (or
   *  rasterised in the browser when it uses unsupported features), and a
   *  single-page PDF is embedded verbatim. An SVG with a print master
   *  (`Resource.svg.pdfFileId`) is asked for by the master's id first,
   *  wherever it is drawn (a figure, a table cell, a design image, a box
   *  icon) — its first page is embedded in place of the SVG unless
   *  `diagramStyle.singleInk` is on — and by the SVG's own id when the
   *  master is missing or does not decode. When omitted, resource images
   *  are drawn as placeholders. */
  resourceBytes?: ResourceBytesProvider;
  /** The screen preview of a picture whose `resourceBytes` are a TIFF or
   *  Photoshop original (`Resource.bitmap.printFileId`), by the picture's
   *  own `fileId`: printed when the original does not decode, with a
   *  `pictureOriginalUnreadable` warning. Without it such a picture is a
   *  placeholder. */
  previewBytes?: ResourceBytesProvider;
  /** The standards the file declares (#1962): PDF/A parts and levels and
   *  PDF/UA-1. When omitted, the first document's
   *  `config.pdfGeneration.conformance`. */
  conformance?: PdfConformance[];
  /** Where a PDF/UA-2 file carries the formulas' MathML (#1976). When
   *  omitted, the first document's `config.pdfGeneration.formulaMathML`,
   *  else `'auto'`. */
  formulaMathML?: PdfFormulaMathML;
  /** What PDF/A-3 and 4f copies attach (`pdfGeneration.archive.attach`):
   *  the chapters' Markdown, the config as written, the resources whose
   *  tables go in as CSV. Without them nothing of those kinds is
   *  attached (`pdfaAttachmentMissing`). */
  archiveSources?: ArchiveSources;
  /** Emit an accessible, tagged PDF (PDF/UA-1 oriented): logical structure
   *  tree, alt text on figures, document language and title, decoration
   *  flagged as artifacts. When omitted, the first document's
   *  `config.pdfGeneration.accessible`, else true. */
  accessible?: boolean;
  /** Draw the character grid (`cjk.grid.show`) over the type area, as
   *  the canvas and HTML do on screen. Default false: the grid is a
   *  screen aid and stays out of a file meant for print. */
  characterGrid?: boolean;
  /** Draw the baseline grid (`page.baselineGrid`, while it is on) as the
   *  canvas and HTML do on screen. When omitted, the first document's
   *  `config.pdfGeneration.baselineGrid`, else true. */
  baselineGrid?: boolean;
  /** Called as the render advances: after the fonts and resources are
   *  embedded, after every page, and before the file is written. */
  onProgress?: (progress: RenderProgress) => void;
  /** Rasterises an SVG the vector subset cannot draw. Defaults to the
   *  document's `Image` + canvas; a worker must supply one (its host's). */
  rasterizeSvg?: SvgRasterizer;
  /** Draws the first page of a placed PDF as a PNG, for a PDF/A file whose
   *  placed PDF cannot be fixed in place (fonts not embedded, a colour
   *  space without the output intent, encryption, #1997). postext-pdf has
   *  no PDF rasteriser of its own: without one such a picture is placed
   *  from its preview, else as it is (the `pdfaPlacedPdf` warning says
   *  the file does not conform). An SVG's print master gives way to its
   *  SVG instead. */
  rasterizePdf?: PdfPageRasterizer;
  /** Called for each non-fatal problem met while rendering (see
   *  {@link PdfWarning}): a face the font provider rejected and another cut
   *  of its family embedded instead (`fontFallback`); characters no file of
   *  a face has a glyph for (`missingGlyph`, once per face, after the pages
   *  are drawn); a variable font asked for at a weight other than its
   *  default instance (`variableFontDefaultInstance`); a CFF face over
   *  2 MB embedded whole (`cffEmbeddedWhole`); and an image with no bytes
   *  from `resourceBytes` (or bytes that did not decode), drawn as a
   *  placeholder and reported once per `fileId` as a `missingImage` warning
   *  carrying the page and the index of its document in `input`. Without
   *  it, the font warnings go to `console.warn` with their `message`, and
   *  a `missingImage` is not reported. A document that sets right-to-left
   *  or joining text while HarfBuzz cannot be loaded gets a
   *  `complexShapingUnavailable` warning. */
  onWarning?: (warning: PdfWarning) => void;
  /** Where to load HarfBuzz's `harfbuzz.wasm` from, for a document that
   *  sets right-to-left or joining scripts: its URL (a relative one
   *  resolves against the page's location) or its bytes. When omitted, the copy
   *  beside postext-pdf's module (`dist/harfbuzz.wasm`, which a bundler
   *  emits as an asset), then the same harfbuzzjs release from jsDelivr
   *  and esm.sh. Give it when a host serves the package's files elsewhere
   *  and cannot reach those CDNs. Only the first successful load counts:
   *  HarfBuzz is loaded once per module instance. */
  harfbuzzWasm?: HarfBuzzWasmSource;
  /** Where to load HarfBuzz's subsetter (`harfbuzz-subset.wasm`) from,
   *  which writes the static instances a variable font is embedded as
   *  (#2015): looked for beside postext's `shaping` module, then on
   *  jsDelivr, when not given. Without it a variable font is embedded at
   *  its default instance, with a `variableFontDefaultInstance` warning. */
  harfbuzzSubsetWasm?: HarfBuzzWasmSource;
  /** Print production settings (PDF/X standard, output profile, black,
   *  …). When omitted, the first document's `config.print`, else the
   *  defaults (no PDF/X). A PDF/X standard, or a `'cmyk'` colour space,
   *  separates every colour through the output profile (ICC), converts
   *  RGB pictures, makes 100 % K overprint and large black areas rich
   *  black. */
  print?: PrintConfig;
  /** The output profile's bytes (an `.icc` file): the catalogue profile
   *  `print.outputProfile` names, or the custom one. When omitted, a
   *  catalogue profile is fetched from `profileBaseUrl`. */
  outputProfile?: Uint8Array;
  /** Where catalogue profiles are fetched from (`<base>/<id>.icc`).
   *  Defaults to the npm CDN copy of postext's `icc/` folder. */
  profileBaseUrl?: string;
  /** The file's date (#734): its `/CreationDate` and `/ModDate` and, in a
   *  PDF/X render, the dates of the XMP packet, with the trailer `/ID` and
   *  the XMP `DocumentID` taken from it, the title and the page count.
   *  The same document rendered twice with one `date` gives the same
   *  bytes. When omitted, the file is stamped with the time of the call
   *  (and a PDF/X one gets a random id). The type `mtime` has in
   *  `createBundle`; an invalid date throws. */
  date?: Date | number | string;
}

/** `RenderToPdfOptions.date` as a date, or a throw that names the option. */
function checkedDate(date: Date | number | string): Date {
  const out = new Date(date);
  if (Number.isNaN(out.getTime())) {
    throw new Error(`postext-pdf: renderToPdf's \`date\` is not a valid date (got ${String(date)})`);
  }
  return out;
}

/** How far `renderToPdf` has gone, passed to `onProgress`. */
export interface RenderProgress {
  phase: 'prepare' | 'pages' | 'save';
  /** Pages rendered so far, and how many there are. */
  pages: number;
  totalPages: number;
}

export type { PdfFontAnswer, PdfFontFile, PdfFontFileDeclaration, PdfFontProvider, PdfFontRequest };
export { declaredFontFile } from '../fontCache.js';
export type { ResourceBytesProvider } from './blocks/renderResourceBlock.js';

/** The output settings of a render: each one from `options` when given,
 *  else from the document's `config.pdfGeneration` (a colour space only
 *  while its `forceColorSpace` is on), else the default — RGB, bookmarks
 *  and tagging on. */
function pdfSettings(
  options: Pick<RenderToPdfOptions, 'outlines' | 'accessible' | 'colorSpace' | 'baselineGrid'>,
  doc: VDTDocument | undefined,
): { outlines: boolean; accessible: boolean; colorSpace: PdfColorSpace; baselineGrid: boolean } {
  const gen = doc?.config.pdfGeneration;
  return {
    outlines: options.outlines ?? gen?.outlines ?? true,
    accessible: options.accessible ?? gen?.accessible ?? true,
    colorSpace: options.colorSpace ?? (gen?.forceColorSpace ? gen.colorSpace : undefined) ?? 'rgb',
    baselineGrid: options.baselineGrid ?? gen?.baselineGrid ?? true,
  };
}

/**
 * Render one document — or a book, as the documents of its chapters in
 * order, each laid out with the continuation of the ones before it — into
 * one PDF. The chapters share fonts, embedded resources and the structure
 * tree; page indices in contents links are book-absolute already, so they
 * resolve across chapters.
 */
/** `/ViewerPreferences << /Direction /R2L >>` and `/PageLayout
 *  /TwoPageRight` (page 1 alone, then pairs), for a right-bound book. */
export function setRightToLeft(pdfDoc: PDFDocument): void {
  pdfDoc.catalog.getOrCreateViewerPreferences().setReadingDirection(ReadingDirection.R2L);
  pdfDoc.catalog.set(PDFName.of('PageLayout'), PDFName.of('TwoPageRight'));
}

/** Whether any face sets a character HarfBuzz shapes. */
function setsComplexScript(fontText: FontText): boolean {
  for (const cps of fontText.values()) for (const cp of cps) if (codePointNeedsComplexShaping(cp)) return true;
  return false;
}

/** Render a laid-out document, or the chapters of a book, to the bytes of a
 *  PDF. */
export async function renderToPdf(
  input: VDTDocument | VDTDocument[],
  options: RenderToPdfOptions,
): Promise<Uint8Array> {
  const docs = Array.isArray(input) ? input : [input];
  const first = docs[0];
  if (!first) throw new Error('postext-pdf: nothing to render');
  const totalPages = docs.reduce((n, d) => n + d.pages.length, 0);
  const date = options.date !== undefined ? checkedDate(options.date) : undefined;
  const pdfDoc = await PDFDocument.create();
  pdfDoc.registerFontkit(fontkit);
  // pdf-lib stamps a new file with the time of the call.
  if (date) {
    pdfDoc.setCreationDate(date);
    pdfDoc.setModificationDate(date);
  }

  // The title the front matter gives (a PDF/UA-2 file also tags the
  // heading that reads it as `Title`).
  const metaTitle = metadataString(first.metadata?.title);
  const metaAuthor = metadataString(first.metadata?.author);
  if (metaTitle) pdfDoc.setTitle(metaTitle);
  if (metaAuthor) pdfDoc.setAuthor(metaAuthor);
  pdfDoc.setCreator('postext');
  pdfDoc.setProducer('postext-pdf');

  const warn = options.onWarning ?? ((w: PdfWarning) => { if ('message' in w) console.warn(w.message); });
  // What a provider says of its files (their ranges, the order they are
  // declared in: `PdfFontFile`, #770) is for the documents shaped in their
  // own language. With none in the render it is dropped here, so every
  // face is asked, embedded and read as before.
  const fontProvider = docs.some((doc) => shapingLanguageOf(doc.config) !== undefined) ? options.fontProvider : withBareFiles(options.fontProvider);
  const fontCache = new FontCache(pdfDoc, fontProvider, {
    onFallback: (f) => warn(fontFallbackWarning(f)),
    onFileIssue: (issue) => warn(fileIssueWarning(issue)),
    opticalScale: 96 / (first.config.page.dpi || 96),
    ...(options.harfbuzzSubsetWasm !== undefined ? { harfbuzzSubsetWasm: options.harfbuzzSubsetWasm } : {}),
  });
  // The faces of every chapter at once, each with the characters set in
  // it: a provider serving a family as slices is asked once per face.
  const fontText: FontText = new Map();
  for (const doc of docs) collectFontText(doc, fontText);
  await fontCache.preloadFontStrings(fontText);
  await startPdfMaths(docs[0]); // the formulas' /Alt (#1959)
  // HarfBuzz (WebAssembly) is fetched only for a document that sets
  // right-to-left or joining scripts; the pages are then shaped with it
  // synchronously. Without it the PDF still builds, its Arabic marks
  // misplaced: said loudly, since nothing else in the file shows it.
  // Colour fonts (#2015) are painted with HarfBuzz's paint API too.
  if (setsComplexScript(fontText) || fontCache.hasColorFaces()) {
    await loadComplexShaper(options.harfbuzzWasm, ({ reason }) => warn({
      kind: 'complexShapingUnavailable',
      reason,
      message: `postext-pdf: HarfBuzz did not load, so right-to-left, joining and Indic text is shaped with fontkit: its marks are misplaced, and Indic conjuncts and vowel signs may be wrong (${reason})`,
    }));
  }

  const missing = fontCache.missing();
  if (missing.length > 0) {
    throw new Error(
      `postext-pdf: failed to load font(s): ${missing.join(', ')}`,
    );
  }

  // Each setting: the option when given, else the first document's
  // `pdfGeneration`, else the default.
  const settings = pdfSettings(options, first);
  const printConfig: ResolvedPrintConfig = options.print ? resolvePrintConfig(options.print) : first.config.print ?? resolvePrintConfig();
  // PDF/A and PDF/UA (#1962): a level `a` or PDF/UA tags the file.
  const conformance = renderConformance(options, first, printConfig, warn);
  // PDF/A-1 (#1994) is PDF 1.4: no transparency, no optional content.
  // Flattened unless `archive.onConflict` is `'error'`, where the finished
  // file is checked and the render refused.
  const part1 = conformance.targets.pdfa?.part === 1;
  const flatten = part1 && conformance.onConflict === 'fix';
  const printMode = await printColorMode(printConfig, settings.colorSpace, options, warn, docs, flatten);
  const colorSpace: ColorMode = printMode ?? settings.colorSpace;
  const pdfx = printMode && printMode.standard !== 'none' ? printMode.standard : undefined;
  let pageNegative = options.pageNegative ?? false;
  if (pageNegative && (pdfx === 'pdfx1a' || part1)) {
    pageNegative = false;
    warn({ kind: 'pageNegativeIgnored', message: `postext-pdf: ${part1 ? 'PDF/A-1' : 'PDF/X-1a'} has no blend modes, so the page negative was left out` });
  }

  // A screen render paints no varnish (#1563): its colours are set fully
  // transparent.
  const varnish = printMode ? undefined : screenVarnishHexes(docs.flatMap((d) => [d.config, d.printColors]), printConfig.inks);

  // Accessible output: the structure tree the pages tag their content into.
  const tree = settings.accessible || conformance.tagged
    ? new StructTree(pdfDoc, {
        title: documentTitle(docs),
        author: metaAuthor,
        lang: languageTag(first.config),
        producer: 'postext-pdf',
        creatorTool: 'postext',
        // PDF/UA-2 (#1995): PDF 2.0 tagging; the formulas' MathML as
        // `pdfGeneration.formulaMathML` says (#1976).
        // PDF/A-4f lists the MathML files in the EmbeddedFiles tree it needs.
        ...(conformance.targets.pdfua2 ? {
          pdf2: true,
          ...(conformance.mathml !== 'none' ? { mathml: conformance.mathml } : {}),
          ...(conformance.targets.pdfa?.id === 'pdfa-4f' ? { listMathMLFiles: true } : {}),
        } : {}),
        // Vertical text: the document's layout reads top to bottom, lines
        // right to left (`WritingMode /TbRl`, inherited by every element).
        ...(first.config.layout.writingMode === 'vertical-rl' ? { writingMode: 'TbRl' as const } : {}),
      })
    : undefined;

  // Resource images are embedded up front (async) so page rendering stays
  // sync; one map for every document, so a figure reused across chapters
  // is embedded once.
  const resourceImages: ResourceImageMap = new Map();
  // Placed PDFs are checked against a PDF/A target (#1997).
  const pdfa = conformance.targets.pdfa;
  const placedArchive: PlacedPdfArchive | undefined = pdfa
    ? { part: pdfa.part, intent: printMode ? 'cmyk' : 'rgb', label: `PDF/A-${pdfa.part}${pdfa.level}`, fix: conformance.onConflict === 'fix', ...(options.rasterizePdf ? { rasterizePdf: options.rasterizePdf } : {}), entries: [] }
    : undefined;
  for (const doc of docs) {
    await preloadResourceImages(pdfDoc, doc, options.resourceBytes, fontCache, fontProvider, resourceImages, options.rasterizeSvg, printMode, printMode ? undefined : settings.colorSpace, { previewBytes: options.previewBytes, warn }, placedArchive);
    // Music scores (#1172): each system a vector drawing, its words' faces
    // embedded.
    await preloadScoreDrawings(doc, fontCache);
  }
  const placedMessage = placedArchive && placedPdfMessage(placedArchive);
  if (placedArchive && placedMessage) {
    warn({ kind: 'pdfaPlacedPdf', value: placedArchive.entries.map((e) => e.resourceId).join(', '), count: placedArchive.entries.length, pictures: placedArchive.entries, message: placedMessage });
  }
  options.onProgress?.({ phase: 'prepare', pages: 0, totalPages });

  // Contents links carry book-absolute page indices; the registry maps them
  // onto the PDF's pages from the first document's offset.
  const linkRegistry = new LinkRegistry(first.pageIndexOffset ?? 0);
  if (tree) linkRegistry.tree = tree;
  // Form fields (#1445): interactive in a screen PDF; a print standard
  // allows none, there the values are painted as text.
  const forms = pdfx ? undefined : new FormFieldRegistry();
  // How their numbers are written, in the document's language as the
  // canvas preview writes them.
  const formOptions = formOptionsOf<PdfFormOptions>(options.forms, first.config.pdfGeneration?.forms);
  const fieldNumbers = formNumberStyle(formOptions, documentLanguageOf(first.config));
  // The die line (#1566), on its own plate after each page's crop marks.
  const dieLines = new DieLineWriter(pdfDoc, printConfig.dieLine, { optionalContent: pdfx !== 'pdfx1a' && !part1, tagged: !!tree });
  // The translucent colours PDF/A-1 set over the paper (#1994).
  const flattened = new Set<string>();
  let rendered = 0;
  // Placeholders are reported once per image for the whole file.
  const onWarning = options.onWarning;
  const reportedImages = new Set<string>();
  for (const [documentIndex, doc] of docs.entries()) {
    // Block ids restart per document: each gets its own structure flow
    // (paragraph fragments, lists and callouts never span chapters).
    const resourceCtx: ResourceRenderContext = {
      images: resourceImages,
      linkRegistry,
      ...(forms ? { forms } : {}),
      fieldNumbers,
      structure: tree ? new StructureFlow(tree, { documentIndex, ...(tree.pdf2 ? { endnotes: doc.config.footnotes?.placement === 'chapterEnd', ...(metaTitle?.trim() ? { title: metaTitle } : {}) } : {}) }) : undefined,
    };
    linkRegistry.documentIndex = documentIndex;
    for (const page of doc.pages) {
      const onMissingImage = onWarning
        ? (fileId: string, resourceId?: string) => {
            if (reportedImages.has(fileId)) return;
            reportedImages.add(fileId);
            onWarning({ kind: 'missingImage', fileId, ...(resourceId !== undefined ? { resourceId } : {}), pageIndex: page.index, documentIndex });
          }
        : undefined;
      withFlatTransparency(flatten && !printMode ? flatScopeOf(page, doc, flattened) : undefined, () =>
        withScreenVarnish(varnish, () => renderPage(pdfDoc, page, doc, fontCache, pageNegative, colorSpace, resourceCtx, tree, onMissingImage, options.characterGrid ?? false, settings.baselineGrid)));
      const pdfPage = pdfDoc.getPage(pdfDoc.getPageCount() - 1);
      // Black handling over the page's operators (overprint, rich black).
      if (printMode) runPagePrintPass(pdfPage, printMode);
      // After the pass, which leaves it alone: it sets its own plate and
      // overprint.
      dieLines.draw(pdfPage, page, doc);
      rendered++;
      options.onProgress?.({ phase: 'pages', pages: rendered, totalPages });
    }
  }

  // Attach inline-ref link annotations now that every destination is known.
  // A PDF/X file carries none: it is for the press, and annotations inside
  // the bleed box are not allowed.
  if (!pdfx) linkRegistry.finalize(pdfDoc, tree);
  if (forms) {
    await forms.finalize(pdfDoc, fieldNumbers, new FormFonts(pdfDoc, fontCache, formOptions?.font, (message) => forms.warnings.push(message)), tree);
    for (const message of forms.warnings) warn({ kind: 'formField', message: `postext-pdf: ${message}` });
  }

  if (settings.outlines) {
    addOutlines(pdfDoc, docs, tree);
  }

  addPageLabels(pdfDoc, docs);

  tree?.finalize();
  // A right-bound book (`VDTDocument.binding`) tells viewers to lay its
  // spreads out right to left, page 1 alone (Acrobat and Foxit follow it;
  // Chrome's viewer does not).
  if (first.binding === 'right') setRightToLeft(pdfDoc);
  // Untagged output declares its language too (the tagged one did above).
  if (!tree) {
    const lang = languageTag(first.config);
    if (lang) pdfDoc.setLanguage(lang);
  }

  // Characters drawn with no glyph, once per face.
  for (const m of fontCache.missingGlyphs()) warn(missingGlyphWarning(m));
  // This render's spot inks: tints that found no code printed in
  // process, and plates written under another name.
  if (printMode) {
    for (const [ink, n] of printMode.inkRegistry.exhausted()) {
      warn({ kind: 'spotTintsExhausted', message: `postext-pdf: too many distinct spot tints in this render; ${n} tint(s) of "${ink}" printed in process, off the ink's plate` });
    }
    const knockedOut = printMode.inkRegistry.overprintsExhausted();
    if (knockedOut > 0) {
      warn({ kind: 'overprintsExhausted', message: `postext-pdf: too many distinct colours in this render; ${knockedOut} colour(s) set to overprint were knocked out` });
    }
    const approximated = printMode.inkRegistry.approximated();
    if (approximated > 0) {
      warn({ kind: 'plateMixesApproximated', message: `postext-pdf: too many distinct colours in this render; ${approximated} colour(s) were set as the nearest mix already on the job's plates` });
    }
    for (const [kind, n] of printMode.inkRegistry.offPlateArtwork()) {
      const what = kind === 'pdf' ? 'placed PDF page(s)' : 'picture(s) that could not be decoded';
      warn({ kind: 'artworkOffPlates', message: `postext-pdf: ${n} ${what} kept their own inks in a job on a few plates (print.plates)` });
    }
    for (const [ink, n] of printMode.inkRegistry.droppedOffPlates()) {
      warn({ kind: 'finishInkDropped', message: `postext-pdf: "${ink}" is a white ink or a varnish the job does not print (print.plates), so ${n} paint(s) of it were left out rather than set on the colour plates` });
    }
    for (const [ink, written] of printMode.inkRegistry.renamed()) {
      warn({ kind: 'spotInkRenamed', message: `postext-pdf: a plate cannot be named "${ink}"; it is written as "${written}"` });
    }
  }

  // A face asked for but never drawn with is not written.
  fontCache.dropUnusedFonts();

  if (printMode && pdfx) {
    writePdfX(pdfDoc, printMode, {
      title: documentTitle(docs),
      ...(metaAuthor ? { author: metaAuthor } : {}),
      ...(languageTag(first.config) ? { lang: languageTag(first.config)! } : {}),
      producer: 'postext-pdf',
      creatorTool: 'postext',
      pdfua: !!tree,
      ...(date ? { date, pages: totalPages } : {}),
    }, !printMode.convertImages);
  }

  // PDF/A-1's last pass reads the pictures and fonts as written.
  if (part1) await pdfDoc.flush();
  const header = finishConformance(pdfDoc, conformance, { docs, tagged: !!tree, flattened: flattened.size, paper: paperOf(first.config.page.backgroundColor.hex), ...(date ? { date } : {}), pages: totalPages, ...(printMode ? { printMode } : {}), ...(pdfx ? { pdfx } : {}), ...(options.archiveSources ? { archiveSources: options.archiveSources } : {}), warn });
  // W3C TDMRep (#2413): a PDF/A packet carries it already.
  const tdm = conformance.targets.pdfa ? undefined : readTdm(first.metadata);
  if (tdm) writeTdmXmp(pdfDoc, { tdm, title: documentTitle(docs), ...(languageTag(first.config) ? { lang: languageTag(first.config)! } : {}), ...(date ? { date } : {}) });

  options.onProgress?.({ phase: 'save', pages: rendered, totalPages });
  // PDF/X-1a and PDF/A-1 are PDF 1.4: no object or cross-reference
  // streams. A PDF/X-4 file keeps its 1.6 header (PDF/A-1 asks only for
  // what 1.4 has).
  const bytes = await pdfDoc.save(pdfx === 'pdfx1a' || part1 ? { useObjectStreams: false } : {});
  if (pdfx) setHeaderVersion(bytes, pdfx === 'pdfx1a' ? '1.4' : '1.6');
  else if (header) setHeaderVersion(bytes, header);
  return bytes;
}

/** The profile `print.imageColor.assignedRgbProfile` names, from the
 *  resource bytes; a warning, and the pictures' own profiles, when it is
 *  missing or not an RGB profile. */
function assignedRgbProfile(config: ResolvedPrintConfig, options: Pick<RenderToPdfOptions, 'resourceBytes'>, warn: (w: PdfWarning) => void): IccProfile | undefined {
  const assigned = config.imageColor.assignedRgbProfile;
  if (!assigned) return undefined;
  try {
    const bytes = options.resourceBytes?.(assigned.fileId);
    if (!bytes) throw new Error('its file was not given (resourceBytes)');
    const profile = parseIccProfile(bytes);
    if (profile.colorSpace !== 'RGB') throw new Error('it is not an RGB profile');
    return profile;
  } catch (err) {
    warn({ kind: 'imageProfileUnavailable', message: `postext-pdf: the picture profile "${assigned.name}" is unavailable (${(err as Error).message}); pictures are read through their own profiles` });
    return undefined;
  }
}

/** pdf-lib always writes `%PDF-1.7`; PDF/X-1a:2003 is PDF 1.4, PDF/X-4
 *  PDF 1.6 and PDF/A-4 PDF 2.0. The version has the same length, so no offset moves. */
function setHeaderVersion(bytes: Uint8Array, version: '1.4' | '1.6' | '2.0'): void {
  if (String.fromCharCode(...bytes.subarray(0, 8)) !== '%PDF-1.7') return;
  bytes[5] = version.charCodeAt(0);
  bytes[7] = version.charCodeAt(2);
}

/** The ICC print mode of a render, when it writes CMYK: a PDF/X standard
 *  always does, and so does a `'cmyk'` colour space. Undefined for RGB and
 *  grayscale output, and for plain CMYK when no profile could be loaded
 *  (then the naive conversion runs, with a warning). */
async function printColorMode(
  config: ResolvedPrintConfig,
  colorSpace: PdfColorSpace,
  options: Pick<RenderToPdfOptions, 'outputProfile' | 'profileBaseUrl' | 'resourceBytes'>,
  warn: (w: PdfWarning) => void,
  docs: readonly VDTDocument[],
  flatten: boolean,
): Promise<PrintColorMode | undefined> {
  const pdfx = config.standard !== 'none';
  if (!pdfx && colorSpace !== 'cmyk') return undefined;
  const custom = config.outputProfile === 'custom' ? config.customProfile : undefined;
  const info = custom ? undefined : outputProfileInfo(config.outputProfile);
  try {
    const profile = options.outputProfile
      ? parseIccProfile(options.outputProfile)
      : custom
        ? (() => { throw new Error(`the custom output profile "${custom.name}" was not given (outputProfile)`); })()
        : await loadOutputProfile(config.outputProfile, options.profileBaseUrl);
    if (profile.colorSpace !== 'CMYK') throw new Error(`the output profile "${profile.description}" is not a CMYK profile`);
    const condition = custom
      ? { registryName: custom.registryName ?? 'Custom', condition: custom.name, name: profile.description || custom.name }
      : { registryName: info!.registryName, condition: info!.condition, name: info!.name };
    const authored = new Map<string, CmykPercent>();
    const spots = new Map<string, ResolvedSpotColor>();
    const overprints = new Set<string>();
    const finishes = new Map<string, SpotFinishNote>();
    for (const doc of docs) {
      authoredCmykColors([doc.config, doc.printColors], authored);
      authoredSpotColors([doc.config, doc.printColors], spots);
      overprintColors([doc.config, doc.printColors], overprints);
      spotFinishNotes([doc.config, doc.printColors], finishes);
    }
    // Special inks (#1563): a white ink and a varnish overprint unless
    // told otherwise.
    return createPrintColorMode(profile, config, condition, authored, withInkFinishes(spots, finishes, config.inks), overprints, assignedRgbProfile(config, options, warn), flatten);
  } catch (err) {
    const reason = (err as Error).message;
    if (pdfx) throw new Error(`postext-pdf: cannot write PDF/X without its output profile (${reason})`);
    warn({ kind: 'outputProfileUnavailable', message: `postext-pdf: output profile unavailable (${reason}); CMYK converted with the naive formula` });
    return undefined;
  }
}
