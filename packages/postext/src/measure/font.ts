import { clearPlainCache } from './plain/prepare.js';
import type { LocaleTag } from '../types.js';
import { setHyphenationLocale, setHyphenationRules, type HyphenationRules } from '../hyphenation/hyphenate.js';
import { clearTextWidthCache, evictTextWidths, measurementGeneration } from './canvas.js';
import type { MeasurementCache } from './types.js';

/**
 * Build a CSS font shorthand string for canvas / pretext.
 * Example: "75px EB Garamond"
 */
export function buildFontString(
  fontFamily: string,
  fontSizePx: number,
  weight: string = 'normal',
  style: string = 'normal',
): string {
  const parts: string[] = [];
  if (style !== 'normal') parts.push(style);
  if (weight !== 'normal') parts.push(weight);
  parts.push(`${fontSizePx}px`);
  const family = quoteFamily(fontFamily);
  parts.push(symbolFamily && symbolFamily !== family ? `${family}, ${symbolFamily}` : family);
  return parts.join(' ');
}

/** The family every font string lists after its own
 *  (`symbolFont`), quoted; undefined when there is none. */
let symbolFamily: string | undefined;

/**
 * Set (or clear) the family the text's fonts fall back to for the
 * characters they lack (`symbolFont`): every font string built
 * after the call lists it after its own family, so canvas measures and
 * paints those characters in it, and the PDF, HTML and EPUB read it from
 * the string. Each build sets it, as it sets the hyphenator.
 */
export function setSymbolFont(family: string | undefined): void {
  const f = family?.trim();
  symbolFamily = f ? quoteFamily(f) : undefined;
}

/** The family {@link setSymbolFont} set, unquoted; undefined when none. */
export function symbolFont(): string | undefined {
  return symbolFamily?.replace(/^"(.*)"$/, '$1').replace(/\\(["\\])/g, '$1');
}

/**
 * `make()` run with `family` as the symbol font, the one in force before
 * put back after it, also when it throws (#1460). For font strings made
 * outside a build that must match the build's own: a host measuring a
 * column for the layout it is about to run, say.
 */
export function withSymbolFont<T>(family: string | undefined, make: () => T): T {
  const before = symbolFont();
  setSymbolFont(family);
  try {
    return make();
  } finally {
    setSymbolFont(before);
  }
}

/** The families of a CSS font stack, split at the commas outside quotes,
 *  trimmed and unquoted, empty entries dropped — or `undefined` when the
 *  value has no comma outside quotes (it names one family). */
function stackFamilies(fontFamily: string): string[] | undefined {
  const out: string[] = [];
  let quote: string | undefined;
  let start = 0;
  let split = false;
  const push = (end: number) => {
    let f = fontFamily.slice(start, end).trim();
    if (f.length >= 2 && /^["']/.test(f) && f.endsWith(f[0]!)) f = f.slice(1, -1).trim();
    if (f.length > 0) out.push(f);
  };
  for (let i = 0; i < fontFamily.length; i++) {
    const c = fontFamily[i]!;
    if (quote) {
      if (c === quote) quote = undefined;
    } else if (c === '"' || c === "'") {
      quote = c;
    } else if (c === ',') {
      push(i);
      start = i + 1;
      split = true;
    }
  }
  if (!split) return undefined;
  push(fontFamily.length);
  return out;
}

/** Whether a `fontFamily` value is a CSS font stack (`'EB Garamond',
 *  Georgia, serif`) rather than one family: it has a comma outside quotes. */
export function isFontStack(fontFamily: string): boolean {
  return fontFamily.includes(',') && (stackFamilies(fontFamily)?.length ?? 0) > 0;
}

/**
 * The one family a `fontFamily` value sets text in. A `fontFamily` names a
 * single family: canvas, HTML and PDF must measure and paint the same face,
 * and the PDF embeds a font per family, with no fallback chain. A CSS font
 * stack is therefore cut to its first family (`'EB Garamond', serif` →
 * `EB Garamond`) instead of being read as one family whose name has a
 * comma in it — which matched no face and measured with a fallback font.
 * Any other value comes back unchanged (a comma inside quotes is part of
 * the name).
 */
export function primaryFontFamily(fontFamily: string): string {
  if (!fontFamily.includes(',')) return fontFamily;
  return stackFamilies(fontFamily)?.[0] ?? fontFamily;
}

/**
 * A family name the CSS font shorthand would not take bare — a word that
 * starts with a digit ("Optima 105", "DIN Pro 120"), a character outside
 * letters, digits, spaces, hyphens and underscores — goes in double quotes;
 * canvas silently ignores the whole shorthand otherwise. Plain names stay
 * bare (the existing font-string cache keys), and a name already quoted is
 * left alone. A font stack sets in its first family (see
 * {@link primaryFontFamily}).
 */
export function quoteFamily(fontFamily: string): string {
  const f = primaryFontFamily(fontFamily).trim();
  if (/^["'].*["']$/.test(f)) return f;
  // A CSS string: a backslash escapes, so it is escaped first.
  if (/(^|\s)\d/.test(f) || /[^\w\s-]/.test(f)) return `"${f.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`;
  return f;
}

/**
 * Initializes the hyphenator for a given locale (any BCP 47 tag; see
 * `matchHyphenationLocale`). Must be called before measureBlock is used with
 * hyphenation.
 */
export function initHyphenator(locale: LocaleTag, rules?: HyphenationRules): void {
  setHyphenationLocale(locale);
  // A build with no rules clears the ones of the build before (#699).
  setHyphenationRules(rules);
}

/**
 * Clear pretext's internal measurement caches and the engine's own
 * text-width cache. Call this after fonts finish loading (or are removed)
 * to ensure accurate measurements.
 */
export function clearMeasurementCache(): void {
  clearPlainCache();
  clearTextWidthCache();
}

/**
 * Drop what was measured in `families` (#629): the engine's widths of
 * those families and, at the next lookup, the blocks of every
 * `MeasurementCache` that set text in them. Pretext's own cache holds no
 * family index and is cleared whole. Called when faces of these families
 * arrive or leave; {@link clearMeasurementCache} drops every family.
 */
export function evictFontFamilies(families: Iterable<string>): void {
  clearPlainCache();
  evictTextWidths(families);
}

/** A new, empty measurement cache, to share between the builds of one
 *  document. */
export function createMeasurementCache(): MeasurementCache {
  return { _blocks: new Map(), _generation: measurementGeneration() };
}
