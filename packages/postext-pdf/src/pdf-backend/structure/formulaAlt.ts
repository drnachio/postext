// A formula's /Alt in a tagged PDF (#1959): its TeX, the formula read aloud
// in the book's language, or nothing, as `math.altText` says. Set for each
// render by renderToPdf, which loads the speech engine when it is asked for.
import { documentLanguageOf, mathAccessOf, mathAltText, prepareMathAccess, type MathAccess, type VDTDocument } from 'postext';

let access: MathAccess | undefined;

/** Take the maths settings of `doc` for the formulas of this render. */
export async function startPdfMaths(doc: VDTDocument | undefined): Promise<void> {
  access = doc?.config ? mathAccessOf(doc.config.math, 'html', documentLanguageOf(doc.config) ?? 'en') : undefined;
  if (access) await prepareMathAccess(access);
}

/** The /Alt of a formula of TeX `tex`. */
export function formulaAlt(tex: string, display: boolean): string {
  return access ? mathAltText(tex, display, access) : tex;
}
