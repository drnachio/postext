// Formulas in the reflowable book (#1959): the drawing for sight and the
// MathML for screen readers and braille, or either alone, as
// `math.output.epub` says; named by speech or TeX as `math.altText` says.
import { mathAccessOf, mathMarkup, prepareMathAccess, type MathAccess, type VDTDocument } from 'postext';
import { xmlAttr, xmlText } from './inline.js';

let access: MathAccess | undefined;
/** Whether a content document carries MathML: the package declares it. */
let wroteMathML = false;
/** Whether a formula was named by speech, not its TeX. */
let spoke = false;

/** Set the maths settings of a book in `language` from its first document,
 *  loading the speech engine when they ask for it. */
export async function startEpubMaths(first: VDTDocument | undefined, language: string): Promise<void> {
  access = mathAccessOf(first?.config?.math, 'epub', language);
  wroteMathML = false;
  spoke = false;
  await prepareMathAccess(access);
}

/** What the book's formulas came out as, for its accessibility metadata. */
export const epubMathsWritten = (): { mathml: boolean; speech: boolean } => ({ mathml: wroteMathML, speech: spoke });

function markup(tex: string, display: boolean, svg: string): string {
  if (!access) return `<span role="math" aria-label="${xmlAttr(tex)}">${svg}</span>`;
  const m = mathMarkup(tex, display, svg, access, { className: 'pt-sr' });
  if (m.mathml) wroteMathML = true;
  if (access.altText === 'speech' && !m.html.includes(`aria-label="${xmlAttr(tex)}"`) && !m.html.includes(`alttext="${xmlAttr(tex)}"`)) spoke = true;
  return m.html;
}

/** An inline formula: its drawing (`svg`, from mathSvg) and its MathML.
 *  A trailing Word Joiner (U+2060) glues attached punctuation (`,`, `.`, `)`)
 *  to the formula so browsers never strand a lone mark on a new line (#2366). */
export function inlineMathXhtml(tex: string, svg: string): string {
  return `<span class="pt-math">${markup(tex, false, svg)}</span>&#x2060;`;
}

/** A display formula, after `pre` (the page markers before it); `unique`
 *  renames the ids inside its drawing. Its TeX as code when not drawn. */
export function displayMathXhtml(tex: string, svg: string, pre: string, unique: (s: string) => string): string {
  if (!svg) return `${pre ? `<div>${pre}</div>\n` : ''}<p class="pt-math-display"><code>${xmlText(tex)}</code></p>`;
  return `<div class="pt-math-display">${pre}${markup(tex, true, unique(svg))}</div>`;
}
