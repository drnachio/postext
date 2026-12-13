// Shaping from the font files (#1944): HarfBuzz compiled to WebAssembly,
// the WOFF2 decoder and the words a canvas shapes apart. The engine's
// layout worker measures with them, postext-pdf paints with them and the
// CLI does both; they lived in postext-pdf until the engine needed them.
export * from './harfbuzz.js';
export * from './harfbuzzLoad.js';
export * from './canvasWords.js';
export * from './woff2.js';
export * from './textRuns.js';
export * from './fontTables.js';
export { DEFAULT_STATE, setMeasureDpi, fontFileMeasureInstalled, setFontFileMeasureEnabled, forgetMeasuredFaces, hasMeasuredFaces, installFontFileMeasure, measureFromFontFile, noteMeasuredFace, useHarfBuzz, whyNotMeasured, type ContextState, type MeasuredFaceOptions } from './fontFileMeasure.js';
export { measureWithFontFiles, type MeasureWithFontFilesOptions, type MeasuringCanvasKind } from './measuringCanvas.js';
export { legacyPairKerning, type PairKerning } from './legacyKern.js';
export { FontInstancer, loadFontInstancer } from './fontInstance.js';
export { GlyphPainter, glyphPainter, type GlyphPathCommand, type PaintColor, type PaintStop, type PaintExtend, type PaintOp } from './harfbuzzPaint.js';
