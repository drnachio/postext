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
  PdfFormOptions,
  PdfFormFont,
  ResourceBytesProvider,
} from './pdf-backend/index.js';
export { inspectPrintMaster, type PrintMasterReport } from './print/inspectMaster.js';
export { inspectPrintPdf, type PrintPdfReport, type PrintPdfFont, type PrintPdfRgbUse } from './print/inspectPdf.js';
export { decompressWoff2 } from './woff2.js';
export type { HarfBuzzWasmSource } from './harfbuzz.js';
// The HarfBuzz binding, for a host that measures text from the font files
// (the CLI, #1942): shaping advances, ink and coverage of a face.
export { canvasWords } from './canvasWords.js';
export { HarfBuzz, instantiateHarfBuzz, instantiateHarfBuzzSync, loadHarfBuzz, HB_CLASS_INVISIBLE, HB_CLASS_SPACE, type HbFontHandle, type HbRunMeasure, type HbFeatureSet, type HbMeasureOptions } from './harfbuzz.js';
export { svgToVectorDrawing, type VectorDrawing } from './pdf-backend/vector/svgVector.js';
export { sniffBytes, rasterizeSvgWithDom, type SvgRasterizer } from './pdf-backend/blocks/renderResourceBlock.js';
