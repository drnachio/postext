import { resolvePageConfig, resolvePdfGenerationConfig, resolvePrintConfig, type PdfColorSpace, type PostextConfig } from 'postext';
import type { PrintCheckScope } from 'postext/session';

/** Decide before exporting which checks will read composed pages. The
 *  same decision is used when the user opens Checks. An office printer
 *  needs only the clear margin. PDF/X, CMYK or crop marks need press checks. */
export function preflightScope(config: PostextConfig, cutLines = resolvePageConfig(config.page).cutLines.enabled) {
  const print = resolvePrintConfig(config.print);
  const pdfGen = resolvePdfGenerationConfig(config.pdfGeneration);
  const colorSpace: PdfColorSpace = pdfGen.forceColorSpace ? pdfGen.colorSpace : 'rgb';
  const cmyk = print.standard !== 'none' || colorSpace === 'cmyk';
  const press = cmyk || cutLines;
  const needsPages = print.preflight.enabled && (press || !!print.preflight.minOfficeMargin);
  const checks: PrintCheckScope | undefined = needsPages ? (cmyk ? 'cmyk' : press ? 'press' : 'office') : undefined;
  return { print, colorSpace, cutLines, cmyk, press, needsPages, checks };
}
