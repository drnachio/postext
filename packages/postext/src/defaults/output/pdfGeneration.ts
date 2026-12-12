import type {
  PdfArchiveConfig,
  PdfFormsConfig,
  PdfGenerationConfig,
  ResolvedPdfGenerationConfig,
} from '../../types.js';

export const DEFAULT_PDF_GENERATION_CONFIG: ResolvedPdfGenerationConfig = {
  outlines: true,
  forceColorSpace: false,
  colorSpace: 'cmyk',
  accessible: true,
  baselineGrid: true,
  conformance: [],
  archive: { onConflict: 'fix', attach: [] },
  formulaMathML: 'auto',
};

/** `pdfGeneration.archive` with its defaults filled in. */
export function resolvePdfArchiveConfig(partial?: PdfArchiveConfig): ResolvedPdfGenerationConfig['archive'] {
  return {
    onConflict: partial?.onConflict === 'error' ? 'error' : 'fix',
    attach: [...new Set(partial?.attach ?? [])],
  };
}

export function resolvePdfGenerationConfig(
  partial?: PdfGenerationConfig,
): ResolvedPdfGenerationConfig {
  if (!partial) return { ...DEFAULT_PDF_GENERATION_CONFIG, conformance: [], archive: resolvePdfArchiveConfig() };
  return {
    outlines: partial.outlines ?? DEFAULT_PDF_GENERATION_CONFIG.outlines,
    forceColorSpace:
      partial.forceColorSpace ?? DEFAULT_PDF_GENERATION_CONFIG.forceColorSpace,
    colorSpace: partial.colorSpace ?? DEFAULT_PDF_GENERATION_CONFIG.colorSpace,
    accessible: partial.accessible ?? DEFAULT_PDF_GENERATION_CONFIG.accessible,
    baselineGrid: partial.baselineGrid ?? DEFAULT_PDF_GENERATION_CONFIG.baselineGrid,
    ...(partial.forms && Object.keys(partial.forms).length > 0 ? { forms: { ...partial.forms } } : {}),
    conformance: [...new Set(partial.conformance ?? [])],
    archive: resolvePdfArchiveConfig(partial.archive),
    formulaMathML: partial.formulaMathML ?? DEFAULT_PDF_GENERATION_CONFIG.formulaMathML,
  };
}

/** The form-field settings that differ from what the PDF writes unasked
 *  (`€` before the number, the chip's face); the separator style has no
 *  fixed default (it follows the document language), so it is kept. */
export function stripPdfFormsDefaults(forms?: PdfFormsConfig): PdfFormsConfig | undefined {
  if (!forms) return undefined;
  const out: PdfFormsConfig = {};
  if (forms.currency !== undefined && forms.currency !== '€') out.currency = forms.currency;
  if (forms.currencyBefore !== undefined && forms.currencyBefore !== true) out.currencyBefore = forms.currencyBefore;
  if (forms.separatorStyle !== undefined) out.separatorStyle = forms.separatorStyle;
  if (forms.font !== undefined && forms.font !== 'chip') out.font = forms.font;
  return Object.keys(out).length > 0 ? out : undefined;
}

export function stripPdfGenerationDefaults(
  cfg?: PdfGenerationConfig,
): PdfGenerationConfig | undefined {
  if (!cfg) return undefined;
  const result: PdfGenerationConfig = {};
  let hasOverride = false;
  if (
    cfg.outlines !== undefined &&
    cfg.outlines !== DEFAULT_PDF_GENERATION_CONFIG.outlines
  ) {
    result.outlines = cfg.outlines;
    hasOverride = true;
  }
  if (
    cfg.forceColorSpace !== undefined &&
    cfg.forceColorSpace !== DEFAULT_PDF_GENERATION_CONFIG.forceColorSpace
  ) {
    result.forceColorSpace = cfg.forceColorSpace;
    hasOverride = true;
  }
  if (
    cfg.colorSpace !== undefined &&
    cfg.colorSpace !== DEFAULT_PDF_GENERATION_CONFIG.colorSpace
  ) {
    result.colorSpace = cfg.colorSpace;
    hasOverride = true;
  }
  if (
    cfg.accessible !== undefined &&
    cfg.accessible !== DEFAULT_PDF_GENERATION_CONFIG.accessible
  ) {
    result.accessible = cfg.accessible;
    hasOverride = true;
  }
  if (
    cfg.baselineGrid !== undefined &&
    cfg.baselineGrid !== DEFAULT_PDF_GENERATION_CONFIG.baselineGrid
  ) {
    result.baselineGrid = cfg.baselineGrid;
    hasOverride = true;
  }
  if (cfg.conformance && cfg.conformance.length > 0) {
    result.conformance = [...cfg.conformance];
    hasOverride = true;
  }
  const archive: PdfArchiveConfig = {};
  if (cfg.archive?.onConflict === 'error') archive.onConflict = 'error';
  if (cfg.archive?.attach && cfg.archive.attach.length > 0) archive.attach = [...cfg.archive.attach];
  if (Object.keys(archive).length > 0) {
    result.archive = archive;
    hasOverride = true;
  }
  if (cfg.formulaMathML !== undefined && cfg.formulaMathML !== DEFAULT_PDF_GENERATION_CONFIG.formulaMathML) {
    result.formulaMathML = cfg.formulaMathML;
    hasOverride = true;
  }
  const forms = stripPdfFormsDefaults(cfg.forms);
  if (forms) {
    result.forms = forms;
    hasOverride = true;
  }
  return hasOverride ? result : undefined;
}
