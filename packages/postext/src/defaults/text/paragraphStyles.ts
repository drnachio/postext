import type {
  Dimension,
  ParagraphBodyField,
  ParagraphStyleConfig,
  ResolvedParagraphStyleConfig,
  ResolvedBodyTextConfig,
} from '../../types.js';
import { dimensionsEqual, startEndAsLeftRight } from '../shared.js';
import { isDropCap } from './dropCap.js';
import { withFigureStyle } from '../../fonts/figureStyle.js';

/** No paragraph styles ship by default — a document declares its own. */
export const DEFAULT_PARAGRAPH_STYLES: ParagraphStyleConfig[] = [];

const ZERO: Dimension = { value: 0, unit: 'em' };

/** The type fields a style takes from the body text when unset (#1119). */
const BODY_FIELDS: readonly ParagraphBodyField[] = ['fontFamily', 'fontSize', 'lineHeight', 'fontWeight', 'boldFontWeight', 'color'];

/** Resolve one paragraph style against the resolved body text: every unset
 *  typographic field inherits the body value, so a style with just an `id`
 *  renders exactly like running text. */
function resolveParagraphStyleConfig(
  partial: ParagraphStyleConfig,
  bodyText: ResolvedBodyTextConfig,
): ResolvedParagraphStyleConfig {
  return {
    id: partial.id,
    name: partial.name ?? partial.id,
    fontFamily: withFigureStyle(partial.fontFamily ?? bodyText.fontFamily, partial.figureStyle),
    fontSize: partial.fontSize ?? bodyText.fontSize,
    lineHeight: partial.lineHeight ?? bodyText.lineHeight,
    color: partial.color ?? bodyText.color,
    textAlign: startEndAsLeftRight(partial.textAlign ?? bodyText.textAlign),
    ...(partial.boldColor ? { boldColor: partial.boldColor } : {}),
    ...(partial.italicColor ? { italicColor: partial.italicColor } : {}),
    fontWeight: partial.fontWeight ?? bodyText.fontWeight,
    boldFontWeight: partial.boldFontWeight ?? bodyText.boldFontWeight,
    italic: partial.italic ?? false,
    smallCaps: partial.smallCaps ?? false,
    hyphenation: partial.hyphenation ?? bodyText.hyphenation.enabled,
    ...(partial.hyphenation === true ? { ownHyphenation: true as const } : {}),
    indent: partial.indent ?? ZERO,
    // Absent unless set, so styles without it resolve as before (#424).
    ...(partial.endIndent && partial.endIndent.value > 0 ? { endIndent: partial.endIndent } : {}),
    firstLineIndent: partial.firstLineIndent ?? bodyText.firstLineIndent,
    // Set or inherited: a first-line indent pairs with a hanging one only
    // when the style sets it (#620).
    ...(partial.firstLineIndent !== undefined ? { ownFirstLineIndent: true as const } : {}),
    // The type fields left to the body, which a box sets in its own (#1119).
    ...inheritsBodyOf(partial),
    hangingIndent: partial.hangingIndent ?? ZERO,
    spaceBetween: partial.spaceBetween ?? ZERO,
    marginTop: partial.marginTop ?? ZERO,
    marginBottom: partial.marginBottom ?? ZERO,
    snapToGrid: partial.snapToGrid ?? true,
    // Absent unless on, so styles without it resolve as before.
    ...(partial.snapTopToGrid === true ? { snapTopToGrid: true as const } : {}),
    // Kept as written; absent, the containers follow the document (#715).
    ...(partial.containerSpacing === 'collapse' || partial.containerSpacing === 'add' ? { containerSpacing: partial.containerSpacing } : {}),
    textTransform: partial.textTransform === 'uppercase' ? 'uppercase' : 'none',
    // Absent unless set: untracked styles resolve as before (#907).
    ...(partial.letterSpacing && partial.letterSpacing.value !== 0 && Number.isFinite(partial.letterSpacing.value) ? { letterSpacing: partial.letterSpacing } : {}),
    ...(partial.wordSpacing && partial.wordSpacing.value !== 0 && Number.isFinite(partial.wordSpacing.value) ? { wordSpacing: partial.wordSpacing } : {}),
    ...(typeof partial.minWordSpacing === 'number' && Number.isFinite(partial.minWordSpacing) && partial.minWordSpacing > 0 ? { minWordSpacing: partial.minWordSpacing } : {}),
    ...(typeof partial.maxWordSpacing === 'number' && Number.isFinite(partial.maxWordSpacing) && partial.maxWordSpacing > 0 ? { maxWordSpacing: partial.maxWordSpacing } : {}),
    // Absent unless set: line numbers follow `lineNumbers.count` (#621).
    ...(typeof partial.lineNumbers === 'boolean' ? { lineNumbers: partial.lineNumbers } : {}),
    // Absent unless set: the paragraphs follow `cjk.wordBreak`.
    ...(partial.wordBreak === 'normal' || partial.wordBreak === 'keep-all' ? { wordBreak: partial.wordBreak } : {}),
    // Absent unless set: the paragraphs take the body's tab stops (#622).
    ...(Array.isArray(partial.tabStops) ? { tabStops: partial.tabStops } : {}),
    ...(partial.tabInterval ? { tabInterval: partial.tabInterval } : {}),
    // Absent unless set: no drop cap (#623).
    ...(isDropCap(partial.dropCap) ? { dropCap: partial.dropCap } : {}),
  };
}

function inheritsBodyOf(partial: ParagraphStyleConfig): { inheritsBody?: ParagraphBodyField[] } {
  const inherited = BODY_FIELDS.filter((f) => partial[f] === undefined);
  return inherited.length > 0 ? { inheritsBody: inherited } : {};
}

export function resolveParagraphStylesConfig(
  partial: ParagraphStyleConfig[] | undefined,
  bodyText: ResolvedBodyTextConfig,
): ResolvedParagraphStyleConfig[] {
  return (partial ?? DEFAULT_PARAGRAPH_STYLES).map((s) => resolveParagraphStyleConfig(s, bodyText));
}

/** Drop fields equal to their static default (zero dimensions, `name` equal
 *  to `id`, `italic` / `smallCaps` off, `snapToGrid` on, no `textTransform`, no `letterSpacing`). Inherited typographic fields
 *  (weights included) are kept whenever explicitly set,
 *  since their effective default depends on the body text. Returns
 *  `undefined` when no styles remain. */
export function stripParagraphStylesDefaults(
  styles: ParagraphStyleConfig[] | undefined,
): ParagraphStyleConfig[] | undefined {
  if (!styles || styles.length === 0) return undefined;
  return styles.map((s) => {
    const r: ParagraphStyleConfig = { id: s.id };
    if (s.name !== undefined && s.name !== s.id) r.name = s.name;
    if (s.fontFamily !== undefined) r.fontFamily = s.fontFamily;
    if (s.figureStyle !== undefined) r.figureStyle = s.figureStyle;
    if (s.fontSize !== undefined) r.fontSize = s.fontSize;
    if (s.lineHeight !== undefined) r.lineHeight = s.lineHeight;
    if (s.color !== undefined) r.color = s.color;
    if (s.textAlign !== undefined) r.textAlign = s.textAlign;
    if (s.boldColor !== undefined) r.boldColor = s.boldColor;
    if (s.italicColor !== undefined) r.italicColor = s.italicColor;
    if (s.fontWeight !== undefined) r.fontWeight = s.fontWeight;
    if (s.boldFontWeight !== undefined) r.boldFontWeight = s.boldFontWeight;
    if (s.italic) r.italic = true;
    if (s.smallCaps) r.smallCaps = true;
    if (s.hyphenation !== undefined) r.hyphenation = s.hyphenation;
    if (s.indent !== undefined && !isZero(s.indent)) r.indent = s.indent;
    if (s.endIndent !== undefined && !isZero(s.endIndent)) r.endIndent = s.endIndent;
    if (s.firstLineIndent !== undefined) r.firstLineIndent = s.firstLineIndent;
    if (s.hangingIndent !== undefined && !isZero(s.hangingIndent)) r.hangingIndent = s.hangingIndent;
    if (s.spaceBetween !== undefined && !isZero(s.spaceBetween)) r.spaceBetween = s.spaceBetween;
    if (s.marginTop !== undefined && !isZero(s.marginTop)) r.marginTop = s.marginTop;
    if (s.marginBottom !== undefined && !isZero(s.marginBottom)) r.marginBottom = s.marginBottom;
    if (s.snapToGrid === false) r.snapToGrid = false;
    if (s.snapTopToGrid === true) r.snapTopToGrid = true;
    // Kept even when it equals the document's value, which can change (#715).
    if (s.containerSpacing === 'collapse' || s.containerSpacing === 'add') r.containerSpacing = s.containerSpacing;
    if (s.textTransform !== undefined && s.textTransform !== 'none') r.textTransform = s.textTransform;
    if (s.letterSpacing !== undefined && !isZero(s.letterSpacing)) r.letterSpacing = s.letterSpacing;
    if (s.wordSpacing !== undefined && !isZero(s.wordSpacing)) r.wordSpacing = s.wordSpacing;
    if (s.minWordSpacing !== undefined) r.minWordSpacing = s.minWordSpacing;
    if (s.maxWordSpacing !== undefined) r.maxWordSpacing = s.maxWordSpacing;
    if (s.wordBreak !== undefined) r.wordBreak = s.wordBreak;
    if (s.lineNumbers !== undefined) r.lineNumbers = s.lineNumbers;
    if (Array.isArray(s.tabStops)) r.tabStops = s.tabStops;
    if (s.tabInterval !== undefined) r.tabInterval = s.tabInterval;
    if (isDropCap(s.dropCap)) r.dropCap = s.dropCap;
    return r;
  });
}

function isZero(d: Dimension): boolean {
  return d.value === 0 || dimensionsEqual(d, ZERO);
}
