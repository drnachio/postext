// What the words of a glossary use are (#1988), in the text the parser
// reads. The uses pass (`uses.ts`) writes an abbreviation's short form and a
// term's first use as a link to the entry with a title of its own,
//
//   [PDF/UA](#gls-pdfua (glsuse.abbr.0.PDF%20for%20Universal%20Accessibility))
//
// which the inline parser reads back (`stripNonEmphasisFormatting`) into a
// range of the spans (`InlineLink.gloss`): a live link when the use links
// (`1`), else a range with no target (`0`). The expansion is
// percent-encoded down to letters, digits and `%`, so no pass that reads
// the Markdown before the parser (quotes, marks, escapes) finds anything
// in it.

import type { GlossaryUseMark } from '../types/structure/glossary.js';

const KEY = 'glsuse';
const ANCHOR = '#gls-';
const TITLE_RE = /\s+\(glsuse\.(abbr|dfn|head)\.([01])\.([A-Za-z0-9%]*)\)\s*$/;

/** Every character but a letter or a digit as `%XX` (UTF-8). */
function encode(text: string): string {
  return encodeURIComponent(text).replace(/[^A-Za-z0-9%]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase().padStart(2, '0')}`);
}

/** The title a use's link carries: its role, whether it links, and an
 *  abbreviation's expansion. */
export function glossUseTitle(role: GlossaryUseMark['role'], live: boolean, expansion?: string): string {
  return `(${KEY}.${role}.${live ? 1 : 0}.${expansion ? encode(expansion) : ''})`;
}

/** A use's link destination read back (`#gls-<id> (glsuse.…)`): the
 *  link's target (`''` when the use does not link) and what the words
 *  are, without its number. Undefined for any other destination. */
export function readGlossDestination(destination: string): { href: string; mark: Omit<GlossaryUseMark, 'n'> } | undefined {
  if (!destination.includes(KEY)) return undefined;
  const m = TITLE_RE.exec(destination);
  const href = m ? destination.slice(0, m.index).trim() : '';
  if (!m || !href.startsWith(ANCHOR) || href.length === ANCHOR.length) return undefined;
  let expansion: string | undefined;
  try {
    expansion = m[3] ? decodeURIComponent(m[3]) : undefined;
  } catch {
    expansion = undefined;
  }
  const mark: Omit<GlossaryUseMark, 'n'> = { id: href.slice(ANCHOR.length), role: m[1] as GlossaryUseMark['role'], ...(expansion ? { expansion } : {}) };
  return { href: m[2] === '1' ? href : '', mark };
}
