// Accessible maths (#1959): what a formula is named by, and how its MathML
// travels with its drawing in HTML and EPUB.
import type { ResolvedMathConfig, MathOutputMode } from '../types/text/math.js';
import { mathMLOf } from './mathml.js';
import { initMathSpeech, isMathSpeechReady, mathSpeech, mathSpeechLocale } from './speech.js';

/** The maths settings an output reads. */
export interface MathAccess {
  /** How formulas are written: drawing and MathML, MathML, or drawing. */
  mode: MathOutputMode;
  /** What names a formula: speech, its TeX, or nothing. */
  altText: ResolvedMathConfig['altText'];
  /** The language formulas are read in. */
  locale: string;
  style: ResolvedMathConfig['speech']['style'];
}

/** The maths settings of `math` for an output (`'html'` or `'epub'`), in a
 *  book written in `locale`. */
export function mathAccessOf(math: ResolvedMathConfig | undefined, output: 'html' | 'epub', locale: string): MathAccess {
  return {
    mode: math?.output?.[output] ?? 'mathml+svg',
    altText: math?.altText ?? 'tex',
    locale: math?.speech?.locale ?? locale,
    style: math?.speech?.style ?? 'clearspeak',
  };
}

/** Whether `access` asks for speech the engine can give in its language. */
export const speechWanted = (access: MathAccess): boolean => access.altText === 'speech' && mathSpeechLocale(access.locale) !== null;

/** Load what `access` needs to name formulas: the speech engine, when the
 *  book asks for spoken alt text in a language it speaks. Resolves false
 *  when it cannot (the names fall back to the TeX). */
export async function prepareMathAccess(access: MathAccess): Promise<boolean> {
  if (access.altText !== 'speech') return true;
  try {
    return await initMathSpeech(access.locale, access.style);
  } catch {
    return false;
  }
}

/** The text a formula's drawing is named by: spoken (when the speech engine
 *  is ready), else its TeX, or '' with `altText: 'none'`. */
export function mathAltText(tex: string, display: boolean, access: Pick<MathAccess, 'altText' | 'locale' | 'style'>): string {
  if (access.altText === 'none') return '';
  if (access.altText === 'speech' && isMathSpeechReady(access.locale, access.style)) {
    const s = mathSpeech(tex, display, access.locale, access.style);
    if (s) return s;
  }
  return tex;
}

const attr = (s: string): string => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

/** Visually hidden, still read: the MathML beside a drawing. */
export const HIDDEN_MATH_STYLE = 'position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);clip-path:inset(50%);white-space:nowrap;border:0';

/**
 * The markup that stands for one formula: `svg` (its drawing) hidden from
 * assistive technology beside its MathML, the MathML alone, or the drawing
 * named by its alt text, per `access.mode`. `hiddenMathStyle` hides the
 * MathML for sight (inline style or a class attribute's value, written as
 * given). Without the maths engine, the drawing named by its TeX.
 */
export function mathMarkup(
  tex: string,
  display: boolean,
  svg: string,
  access: MathAccess,
  hidden: { style?: string; className?: string } = { style: HIDDEN_MATH_STYLE },
): { html: string; mathml: boolean } {
  const alt = mathAltText(tex, display, access);
  const named = (s: string): string => (alt ? `<span role="math" aria-label="${attr(alt)}">${hideSvg(s)}</span>` : hideSvg(s, false));
  if (access.mode === 'svg') return { html: named(svg), mathml: false };
  const ml = mathMLOf(tex, display);
  if (!ml || ml.error) return { html: named(svg), mathml: false };
  const mathml = alt && alt !== tex ? ml.mathml.replace(/ alttext="[^"]*"/, ` alttext="${attr(alt)}"`) : ml.mathml;
  if (access.mode === 'mathml') return { html: mathml, mathml: true };
  const wrap = hidden.className ? ` class="${hidden.className}"` : ` style="${hidden.style ?? HIDDEN_MATH_STYLE}"`;
  return { html: `${hideSvg(svg)}<span${wrap}>${mathml}</span>`, mathml: true };
}

/** `svg` hidden from assistive technology (its reading is the MathML or the
 *  label around it); with `hide` false, left as it is. */
function hideSvg(svg: string, hide = true): string {
  if (!hide || / aria-hidden=/.test(svg.slice(0, svg.indexOf('>')))) return svg;
  return svg.replace(/<svg\b/, '<svg aria-hidden="true" focusable="false"');
}
