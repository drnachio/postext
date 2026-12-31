import { beginOpticalPage, opticalPage, sizedFont } from '../paint/optical.js';
import type { VDTDocument } from '../vdt.js';

// Like the link and math painters, this synchronous renderer can be
// re-entered when the caller provides resources from a second book.
const html = {};

export function beginHtmlOptics(doc: VDTDocument): (() => void) | undefined {
  return beginOpticalPage(html, doc.config.page.dpi, doc.opticalFonts);
}

export function htmlOptics() {
  return opticalPage(html);
}

/** A font shorthand resets the variation settings. Name the measured
 * optical size after each new shorthand while retaining its page size. */
export function htmlFont(font: string): string {
  const size = sizedFont(html, font);
  return size ? `font:${font};font-variation-settings:'opsz' ${size.css};` : `font:${font};`;
}
