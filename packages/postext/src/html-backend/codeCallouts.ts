// Code callout markers in the HTML (#2010): the glyph a listing's line
// ends with, kept out of a selection and of the accessibility tree (the
// list item it links to reads its number), as the line numbers are.
import type { VDTLineSegment } from '../vdt.js';
import { anchorElementId } from './segmentText.js';
import { esc } from './textRuns.js';

/** `glyph` (a chip's HTML) as the marker of `seg`: in a link to its list
 *  item when the listing has an id. */
export function codeCalloutHtml(seg: VDTLineSegment, glyph: string): string {
  const co = seg.codeCallout!;
  const attrs = `class="pt-conum" data-value="${co.number}" aria-hidden="true" style="user-select:none;-webkit-user-select:none;"`;
  if (co.href?.startsWith('#')) {
    const id = encodeURIComponent(anchorElementId(co.href.slice(1)));
    return `<a ${attrs} href="#${esc(id)}" tabindex="-1">${glyph}</a>`;
  }
  return `<span ${attrs}>${glyph}</span>`;
}
