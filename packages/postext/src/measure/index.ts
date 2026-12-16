import type { InlineSpan } from '../parse/index.js';
import type { MeasuredBlock, MeasurementCache, MeasureBlockOptions } from './types.js';
import { measureBlock } from './plain.js';
import { measureRichBlock, measureRichSnippet } from './rich.js';
import { cachedMeasureBlock as cachedPlainBlock, cachedMeasureRichBlock as cachedRichBlock, cachedMeasureRichSnippet as cachedRichSnippet } from './cache.js';
import { hasCompound } from './breakRules.js';
import { perfTimed } from '../util/perfTap.js';

export type { BreakTrace, LineInsetStep, LineWidthStep, MeasuredBlock, MeasurementCache, MeasureBlockOptions } from './types.js';
export { lineIndentAt, maxLineIndent } from './types.js';
export { buildFontString, setSymbolFont, symbolFont, withSymbolFont, initHyphenator, clearMeasurementCache, createMeasurementCache, evictFontFamilies } from './font.js';
export { measurementGeneration } from './canvas.js';
export { parseFontString, fontStringFamily } from './fontString.js';
export type { FontFaceRequest } from './fontString.js';
export { measureGlyphWidth, measureTextWidth } from './canvas.js';
export { measureBlock } from './plain.js';
export { lineBreakHash, parseGivenBreaks, formatGivenBreaks, stampGivenBreakHashes, type GivenLineBreak } from './breaks/givenBreaks.js';
export { measureRichBlock } from './rich.js';
export { setCjkLineBreak, getCjkLineBreak } from './cjk/cjkClasses.js';
export { setCjkComposition, getCjkComposition, cjkCompositionOf, cjkCompositionKey, punctuationAdvance, punctuationSide, PLAIN_CJK_COMPOSITION } from './cjk/cjkPunctuation.js';
export type { CjkComposition, PunctuationSide } from './cjk/cjkPunctuation.js';

/** The caches that hold measurements made with the line-breaking options
 *  added after postext 1.4 (`breakAfterDashes`, `optimalRagged`,
 *  `breakAfterHyphens`, `hyphenateCompounds: false`, `repeatHyphen`), per
 *  cache and per combination of them. `measure/cache.ts` keys a block on
 *  the options it knew; a block measured with one of these goes to a cache
 *  of its own, so each combination keeps its own lines and the keys of the
 *  others are unchanged. A worker that drops its cache for a fresh one
 *  drops these with it. */
const optionVariants = new WeakMap<MeasurementCache, Map<string, MeasurementCache>>();

const DASH_RE = /[\u2013\u2014]/;

/** The cache for a measurement of `text` with `options`. An option that
 *  cannot change these lines (no dash or compound in the text, justified or
 *  first-fit text, hyphenation off) leaves it in the shared one. */
function cacheFor(cache: MeasurementCache, options: MeasureBlockOptions | undefined, text: string): MeasurementCache {
  const dashes = options?.breakAfterDashes === true && DASH_RE.test(text);
  const ragged = options?.optimalRagged === true && options.optimal === true && (options.textAlign ?? 'left') !== 'justify';
  const compound = (options?.breakAfterHyphens === true || options?.repeatHyphen === true
    || (options?.hyphenateCompounds === false && options.hyphenate === true)) && hasCompound(text);
  const hyphens = compound && options?.breakAfterHyphens === true;
  const whole = compound && options?.hyphenateCompounds === false && options.hyphenate === true;
  const repeat = compound && options?.repeatHyphen === true;
  const variant = `${dashes ? 'd' : ''}${ragged ? 'r' : ''}${hyphens ? 'h' : ''}${whole ? 'w' : ''}${repeat ? 'p' : ''}`;
  if (variant === '') return cache;
  let byVariant = optionVariants.get(cache);
  if (!byVariant) {
    byVariant = new Map();
    optionVariants.set(cache, byVariant);
  }
  let own = byVariant.get(variant);
  if (!own) {
    own = { _blocks: new Map() };
    byVariant.set(variant, own);
  }
  return own;
}

/** {@link measureBlock} through `cache`: the same text, font, width,
 *  leading and options measured before come back from it (a copy). A
 *  measurement with `options.keepBreaks` is never cached, since its lines
 *  follow the breaks it keeps: it is measured afresh and leaves the cache
 *  as it was. The measures it changes to (`options.restWidths`) and the
 *  lines it sets short (`options.lineInsets`) are part of its key. One
 *  with `breakAfterDashes`, `optimalRagged`, `breakAfterHyphens`,
 *  `hyphenateCompounds: false` or `repeatHyphen` is kept apart from the
 *  others, one set per combination of them. */
export function cachedMeasureBlock(
  text: string,
  font: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  cache: MeasurementCache,
): MeasuredBlock {
  return options?.keepBreaks || options?.breakAt !== undefined || (options?.givenBreaks && options.givenBreaks.length > 0)
    ? perfTimed('measure.uncached', () => measureBlock(text, font, maxWidthPx, lineHeightPx, options))
    : cachedPlainBlock(text, font, maxWidthPx, lineHeightPx, options, cacheFor(cache, options, text));
}

/** {@link measureRichBlock} through `cache`, as {@link cachedMeasureBlock}
 *  does it: a measurement with `options.keepBreaks` is never cached. */
export function cachedMeasureRichBlock(
  spans: InlineSpan[],
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  cache: MeasurementCache,
): MeasuredBlock {
  return options?.keepBreaks || options?.breakAt !== undefined || (options?.givenBreaks && options.givenBreaks.length > 0)
    ? perfTimed('measure.uncached', () => measureRichBlock(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options))
    : cachedRichBlock(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options, cacheFor(cache, options, spans.map((s) => s.text).join('')));
}

/** {@link measureRichSnippet} (a table cell's paragraph, a piece of a
 *  caption or a note) through `cache`, as {@link cachedMeasureRichBlock}
 *  does it (#781): a table is laid out on every pass of every build, and
 *  its cells measured afresh each time were a third of a warm relayout. */
export function cachedMeasureRichSnippet(
  spans: InlineSpan[],
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  cache: MeasurementCache,
): MeasuredBlock {
  return options?.keepBreaks || options?.breakAt !== undefined || (options?.givenBreaks && options.givenBreaks.length > 0)
    ? perfTimed('measure.uncached', () => measureRichSnippet(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options))
    : cachedRichSnippet(spans, normalFont, boldFont, italicFont, boldItalicFont, maxWidthPx, lineHeightPx, options, cacheFor(cache, options, spans.map((s) => s.text).join('')));
}
