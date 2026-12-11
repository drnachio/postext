// The maths settings of the HTML being written (#1959): set for one render
// by renderToHtmlIndexed, read where a formula is painted, as the link paint
// is (./linkPaint.ts). Rendering is synchronous, so one value at a time.
import { mathAccessOf, type MathAccess } from '../math/access.js';
import { resolvedLocale } from '../pipeline/config.js';
import type { VDTDocument } from '../vdt.js';

let current: MathAccess | undefined;

/** The maths settings of the render in progress; undefined outside one
 *  (the drawing named by its TeX). */
export const htmlMathAccess = (): MathAccess | undefined => current;

/** Set the maths settings for a render of `doc` as `output`; returns the
 *  previous ones for {@link restoreHtmlMathAccess}. */
export function setHtmlMathAccess(doc: VDTDocument, output: 'html' | 'epub'): MathAccess | undefined {
  const previous = current;
  const config = doc.config;
  current = config ? mathAccessOf(config.math, output, resolvedLocale(config)) : undefined;
  return previous;
}

export function restoreHtmlMathAccess(previous: MathAccess | undefined): void {
  current = previous;
}
