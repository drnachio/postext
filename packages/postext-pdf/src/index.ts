export { renderToPdf, declaredFontFile } from './pdf-backend/index.js';
export type {
  RenderToPdfOptions,
  RenderProgress,
  PdfFontProvider,
  PdfFontAnswer,
  PdfFontFile,
  PdfFontFileDeclaration,
  PdfFontRequest,
  PdfWarning,
  PdfFontWarning,
  PdfFontFallbackWarning,
  PdfMissingGlyphWarning,
  PdfVariableFontWarning,
  PdfCffEmbeddedWholeWarning,
  PdfComplexShapingWarning,
  PdfPrintWarning,
  PdfFormFieldWarning,
  PdfConformanceWarning,
  PdfFormOptions,
  PdfFormFont,
  ResourceBytesProvider,
} from './pdf-backend/index.js';
export { archiveAttachments, tableCsv, type ArchiveSources } from './archive/attachments.js';
export type { PdfAttachment } from './archive/pdfa.js';
export { buildXmp, type XmpMeta } from './archive/xmp.js';
export { readArchiveReport, type PdfArchiveReport, type PdfArchiveAttachment } from './archive/report.js';
export { inspectPrintMaster, type PrintMasterReport } from './print/inspectMaster.js';
export { inspectPlacedPdf, type PdfPageRasterizer, type PlacedPdfEntry, type PlacedPdfAction, type PlacedPdfFinding, type PlacedPdfProblem, type PlacedPdfRules } from './archive/placed/index.js';
export { inspectPrintPdf, type PrintPdfReport, type PrintPdfFont, type PrintPdfRgbUse } from './print/inspectPdf.js';
export { decompressWoff2 } from 'postext/shaping';
export type { HarfBuzzWasmSource } from 'postext/shaping';
// The HarfBuzz binding, for a host that measures text from the font files
// (the CLI, #1942): shaping advances, ink and coverage of a face.
export { canvasWords } from 'postext/shaping';
export { HarfBuzz, instantiateHarfBuzz, instantiateHarfBuzzSync, loadHarfBuzz, HB_CLASS_INVISIBLE, HB_CLASS_SPACE, type HbFontHandle, type HbRunMeasure, type HbFeatureSet, type HbMeasureOptions } from 'postext/shaping';
export { svgToVectorDrawing, type VectorDrawing } from './pdf-backend/vector/svgVector.js';
export { sniffBytes, rasterizeSvgWithDom, type SvgRasterizer } from './pdf-backend/blocks/renderResourceBlock.js';
