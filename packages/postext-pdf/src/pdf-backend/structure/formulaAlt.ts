// A formula's /Alt in a tagged PDF (#1959): its TeX, the formula read aloud
// in the book's language, or nothing, as `math.altText` says. Set for each
// render by renderToPdf, which loads the speech engine when it is asked for.
import { documentLanguageOf, mathAccessOf, mathAltText, mathMLOf, prepareMathAccess, type MathAccess, type VDTDocument } from 'postext';
import type { StructAttrs, StructTree } from './tagging.js';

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

/** The attributes of a `Formula` element: its /Alt and, in a PDF/UA-2 file
 *  that may carry it (#1995), its MathML as an associated file. */
export function formulaAttrs(tex: string, display: boolean, tree: StructTree): StructAttrs {
  const alt = formulaAlt(tex, display);
  if (!tree.options.mathml || !tex) return { alt };
  const ml = mathMLOf(tex, display);
  return ml && !ml.error ? { alt, mathml: ml.mathml } : { alt };
}
