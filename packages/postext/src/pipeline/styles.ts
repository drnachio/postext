import type { CjkWordBreak, Dimension, EmphasisStyle, ParagraphDropCap, ResolvedHeadingLevelConfig, ResolvedParagraphStyleConfig, TabStop, TextAlign } from '../types.js';
import { dimensionToPx } from '../units.js';
import type { ResolvedConfig } from '../vdt.js';
import { buildFontString } from '../measure/index.js';
import { computeBaselineGrid } from './config.js';
import { DEFAULT_BLOCKQUOTE_CONFIG } from '../defaults/text/bodyText.js';

export interface BlockStyle {
  fontString: string;
  boldFontString?: string;
  italicFontString?: string;
  boldItalicFontString?: string;
  fontSizePx: number;
  lineHeightPx: number;
  color: string;
  boldColor?: string;
  italicColor?: string;
  /** Colour for inline `:ref` reference labels. */
  referenceColor?: string;
  /** Whether reference labels render in the bold font. */
  referenceBold?: boolean;
  /** Whether reference labels render italic. */
  referenceItalic?: boolean;
  textAlign: TextAlign;
  hyphenate: boolean;
  /** Hyphenation zone (px) of a ragged block that hyphenates
   *  (`bodyText.hyphenation.ragged`); unset for justified text and for
   *  blocks that do not hyphenate. */
  hyphenationZonePx?: number;
  marginTopPx: number;
  marginBottomPx: number;
  firstLineIndentPx: number;
  hangingIndent: boolean;
  /** The indent of every line but the first (px) when the style pairs a
   *  first-line indent with a hanging one (#620): `firstLineIndentPx` is
   *  then the first line's own and `hangingIndent` is on. Unset: with
   *  `hangingIndent`, `firstLineIndentPx` is the hang and the first line
   *  is not indented. */
  hangingIndentPx?: number;
  /** Indent of every line (px) from the left edge of the column or box —
   *  a paragraph style's `indent`; the first-line and hanging indents are
   *  measured from it. Unset: none. */
  indentPx?: number;
  /** Indent of every line (px) from the side lines end on — a paragraph
   *  style's `endIndent` (地からN字上げ): the measure narrows by it, the
   *  lines keep their start. Unset: none. */
  endIndentPx?: number;
  /** A heading level's `lineSpan` (行取り, #424): the heading takes this
   *  many body grid lines, its text centred in them, in place of its
   *  margins (see `headingLineSpanBand`). Unset: the margins apply. */
  lineSpan?: number;
  /** A heading level's `jidori` (字取り, #424): a one-line heading
   *  narrower than this many of its own ems is spaced out evenly to that
   *  width. Unset: no spacing. */
  jidori?: number;
  /** Set the text in small capitals (a paragraph style's or a callout
   *  body's `smallCaps`): every span is measured and painted so. */
  smallCaps?: boolean;
  /** Set the text in capitals (a paragraph style's `textTransform:
   *  'uppercase'`): the block's text is upper-cased, length for length,
   *  before it is measured. */
  uppercase?: boolean;
  /** Tracking the style itself sets (px after every glyph; negative
   *  tightens) — a heading level's or a paragraph style's `letterSpacing`. Measured on the rich
   *  path and stamped on the block (`VDTBlock.letterSpacing`). Unset: none. */
  letterSpacingPx?: number;
  /** Extra space added to ordinary word spaces (px, #2290). */
  wordSpacingPx?: number;
  /** Per-style justification word-spacing bounds overriding `bodyText` (#2290). */
  minWordSpacing?: number;
  maxWordSpacing?: number;
  /** How the style sets `*…*` when not in italics (`bodyText.emphasis`,
   *  #376): its italic faces are then upright (`'color'`, `'overline'`)
   *  or bold (`'bold'`), and `'overline'` draws a rule over the runs.
   *  Unset: in italics. */
  emphasis?: Exclude<EmphasisStyle, 'italic'>;
  /** Where the block's CJK lines break between characters (a paragraph
   *  style's `wordBreak`). Unset: the document's `cjk.wordBreak`. */
  cjkWordBreak?: CjkWordBreak;
  /** The block's tab stops and default interval (#622): a paragraph
   *  style's, a callout body's or the body's (`bodyText.tabStops`), as
   *  written; `measureContentBlock` resolves them. Unset: none. */
  tabStops?: TabStop[];
  tabInterval?: Dimension;
  /** A paragraph style's drop cap (#623), as written: the first paragraph
   *  of a group in the style opens with it (every one with `each`).
   *  `measureContentBlock` reads it. Unset: none. */
  dropCap?: ParagraphDropCap;
}

/** The tab stop fields of a style (#622), absent when unset. */
function tabFields(stops: TabStop[] | undefined, interval: Dimension | undefined): Pick<BlockStyle, 'tabStops' | 'tabInterval'> {
  return { ...(stops ? { tabStops: stops } : {}), ...(interval ? { tabInterval: interval } : {}) };
}

/** The four faces of a text style: `italic` sets the regular text in
 *  italics and flips `*…*` runs back to upright (the blockquote rule).
 *  `emphasis` (`bodyText.emphasis` other than italics) gives the faces
 *  `*…*` runs are set in instead of the flipped ones: the bold faces
 *  (`'bold'`), or the regular ones (`'color'`, `'overline'`, which mark
 *  the run otherwise), in the style's own slant. */
function textFaces(
  family: string,
  sizePx: number,
  weight: number,
  boldWeight: number,
  italic: boolean,
  emphasis?: Exclude<EmphasisStyle, 'italic'>,
): Pick<BlockStyle, 'fontString' | 'boldFontString' | 'italicFontString' | 'boldItalicFontString'> {
  const base = italic ? 'italic' : 'normal';
  const flip = italic ? 'normal' : 'italic';
  const fontString = buildFontString(family, sizePx, weight.toString(), base);
  const boldFontString = buildFontString(family, sizePx, boldWeight.toString(), base);
  if (emphasis) {
    return {
      fontString,
      boldFontString,
      italicFontString: emphasis === 'bold' ? boldFontString : fontString,
      boldItalicFontString: boldFontString,
    };
  }
  return {
    fontString,
    boldFontString,
    italicFontString: buildFontString(family, sizePx, weight.toString(), flip),
    boldItalicFontString: buildFontString(family, sizePx, boldWeight.toString(), flip),
  };
}

/** What `emphasis` adds to a style beside its faces: the mode itself
 *  (for the overline pass and the renderers), and, set in bold, the bold
 *  colour for the runs, as `**…**` takes it. */
function emphasisFields(
  emphasis: Exclude<EmphasisStyle, 'italic'> | undefined,
  colors: { boldColor?: string; italicColor?: string },
): Pick<BlockStyle, 'emphasis' | 'italicColor'> {
  if (!emphasis) return { italicColor: colors.italicColor };
  return { emphasis, italicColor: emphasis === 'bold' ? colors.boldColor : colors.italicColor };
}

/** Whether a block with this alignment hyphenates, and its hyphenation zone
 *  when it is ragged: justified text hyphenates when `enabled`; ragged text
 *  only when `bodyText.hyphenation.ragged` is on too, within the zone. */
export function hyphenationFor(
  enabled: boolean,
  textAlign: TextAlign,
  resolved: ResolvedConfig,
  fontSizePx: number,
): Pick<BlockStyle, 'hyphenate' | 'hyphenationZonePx'> {
  if (!enabled) return { hyphenate: false };
  if (textAlign === 'justify') return { hyphenate: true };
  const h = resolved.bodyText.hyphenation;
  if (!h.ragged) return { hyphenate: false };
  return { hyphenate: true, hyphenationZonePx: Math.max(0, dimensionToPx(h.zone, resolved.page.dpi, fontSizePx)) };
}

/** The space under a paragraph that `paragraphSpacing` asks for (#1115):
 *  `true` is one line (`lineHeightPx`, the baseline grid in the flow, the
 *  box's leading in a box), `false` none, a length that length (`em` of
 *  the text's size). A negative or unreadable length gives none. */
export function paragraphSpacingPx(
  spacing: boolean | Dimension | undefined,
  lineHeightPx: number,
  dpi: number,
  fontSizePx: number,
): number {
  if (spacing === true) return lineHeightPx;
  if (!spacing || typeof spacing !== 'object') return 0;
  const px = dimensionToPx(spacing, dpi, fontSizePx);
  return Number.isFinite(px) && px > 0 ? px : 0;
}

export function resolveBodyStyle(resolved: ResolvedConfig): BlockStyle {
  const dpi = resolved.page.dpi;
  const fontSizePx = dimensionToPx(resolved.bodyText.fontSize, dpi);
  const lineHeightPx = computeBaselineGrid(resolved);
  const body = resolved.bodyText;
  // `italic` / `smallCaps` are set only in a callout's derived config.
  const faces = textFaces(body.fontFamily, fontSizePx, body.fontWeight, body.boldFontWeight, !!body.italic, body.emphasis);
  const textAlign = body.textAlign;
  const hyphenation = hyphenationFor(body.hyphenation.enabled, textAlign, resolved, fontSizePx);
  // A box whose `body.hangingIndent` is a length (#1451) hangs as a
  // paragraph style does: the turnovers at the length, the first line at
  // the box's own first-line indent (paired, #620) or at the edge.
  const hang = lengthHang(body.hangingIndentLength ? dimensionToPx(body.hangingIndentLength, dpi, fontSizePx) : 0, body.ownFirstLineIndent, () => dimensionToPx(body.firstLineIndent, dpi, fontSizePx));
  const firstLineIndentPx = hang.firstLineIndentPx;
  const hangingIndent = hang.hangs || body.hangingIndent;
  const marginBottomPx = paragraphSpacingPx(body.paragraphSpacing, lineHeightPx, dpi, fontSizePx);
  // Tracking (#974): only a callout's derived config carries one.
  const trackingPx = body.letterSpacing ? dimensionToPx(body.letterSpacing, dpi, fontSizePx) : 0;
  const wordSpacePx = body.wordSpacing ? dimensionToPx(body.wordSpacing, dpi, fontSizePx) : 0;
  return { ...faces, fontSizePx, lineHeightPx, color: body.color.hex, boldColor: body.boldColor?.hex, italicColor: body.italicColor?.hex, ...(body.emphasis ? emphasisFields(body.emphasis, { boldColor: body.boldColor?.hex, italicColor: body.italicColor?.hex }) : {}), referenceColor: body.referenceColor.hex, referenceBold: body.referenceBold, referenceItalic: body.referenceItalic, textAlign, ...hyphenation, marginTopPx: 0, marginBottomPx, firstLineIndentPx, hangingIndent, ...hang.paired, ...(body.smallCaps ? { smallCaps: true } : {}), ...(Number.isFinite(trackingPx) && trackingPx !== 0 ? { letterSpacingPx: trackingPx } : {}), ...(Number.isFinite(wordSpacePx) && wordSpacePx !== 0 ? { wordSpacingPx: wordSpacePx } : {}), ...tabFields(body.tabStops, body.tabInterval) };
}

export function resolveHeadingStyle(
  level: number,
  resolved: ResolvedConfig,
  /** The level config to use — a heading style's merged level (see
   *  `headingLevelFor`) — instead of the plain level lookup. */
  levelConfig?: ResolvedHeadingLevelConfig,
  /** Whether the heading carries a bold run (`**…**`, EF-122): its bold
   *  faces then take the body's bold weight, or the level's own when it is
   *  heavier. Without one they stay the level's face, so a heading with no
   *  bold run keeps the font strings it always had. */
  hasBold = false,
): BlockStyle {
  const dpi = resolved.page.dpi;
  const headingConfig: ResolvedHeadingLevelConfig = levelConfig
    ?? resolved.headings.levels.find((l) => l.level === level) ?? resolved.headings.levels[0]!;

  const fontSizePx = dimensionToPx(headingConfig.fontSize, dpi);
  const lineHeightDim = headingConfig.lineHeight;
  let lineHeightPx: number;
  if (lineHeightDim.unit === 'em' || lineHeightDim.unit === 'rem') {
    lineHeightPx = fontSizePx * lineHeightDim.value;
  } else {
    lineHeightPx = dimensionToPx(lineHeightDim, dpi, fontSizePx);
  }

  const weight = headingConfig.fontWeight.toString();
  const baseItalic = headingConfig.italic ? 'italic' : 'normal';
  const flipItalic = headingConfig.italic ? 'normal' : 'italic';
  const fontString = buildFontString(headingConfig.fontFamily, fontSizePx, weight, baseItalic);
  // `bodyText.emphasis` (#376): `*…*` in a heading is set as in the text,
  // its bold a weight above the level's own.
  const emphasis = resolved.bodyText.emphasis;
  const boldWeight = hasBold || emphasis === 'bold' ? Math.max(headingConfig.fontWeight, resolved.bodyText.boldFontWeight) : headingConfig.fontWeight;
  const boldFontString = boldWeight === headingConfig.fontWeight
    ? fontString
    : buildFontString(headingConfig.fontFamily, fontSizePx, boldWeight.toString(), baseItalic);
  const italicFontString = emphasis === 'bold' ? boldFontString
    : emphasis ? fontString
      : buildFontString(headingConfig.fontFamily, fontSizePx, weight, flipItalic);
  const boldItalicFontString = emphasis ? boldFontString
    : boldWeight === headingConfig.fontWeight
      ? italicFontString
      : buildFontString(headingConfig.fontFamily, fontSizePx, boldWeight.toString(), flipItalic);
  const textAlign = resolved.headings.textAlign;
  const marginTopPx = dimensionToPx(headingConfig.marginTop, dpi, fontSizePx);
  const marginBottomPx = dimensionToPx(headingConfig.marginBottom, dpi, fontSizePx);
  // Tracking (EF-83): left unset at zero so untracked headings measure (and
  // cache) exactly as before.
  const trackingPx = headingConfig.letterSpacing ? dimensionToPx(headingConfig.letterSpacing, dpi, fontSizePx) : 0;
  // 字下げ (#424): counted in body characters, as the body grid is; the
  // first-line indent (#636) too, measured from it, its turnover lines back
  // at `indent` (GB/T 9704's heads two cells in).
  const bodyEmPx = dimensionToPx(resolved.bodyText.fontSize, dpi);
  const indentPx = headingConfig.indent ? dimensionToPx(headingConfig.indent, dpi, bodyEmPx) : 0;
  const firstLinePx = headingConfig.firstLineIndent ? dimensionToPx(headingConfig.firstLineIndent, dpi, bodyEmPx) : 0;
  const firstLineIndentPx = Number.isFinite(firstLinePx) && firstLinePx > 0 ? firstLinePx : 0;
  const letterSpacingPx = Number.isFinite(trackingPx) && trackingPx !== 0 ? trackingPx : undefined;
  const headingWordSpacePx = headingConfig.wordSpacing ? dimensionToPx(headingConfig.wordSpacing, dpi, fontSizePx) : 0;
  const wordSpacingPx = Number.isFinite(headingWordSpacePx) && headingWordSpacePx !== 0 ? headingWordSpacePx : undefined;
  return { fontString, boldFontString, italicFontString, boldItalicFontString, fontSizePx, lineHeightPx, color: headingConfig.color.hex, textAlign, hyphenate: false, marginTopPx, marginBottomPx, firstLineIndentPx, hangingIndent: false, ...(letterSpacingPx !== undefined ? { letterSpacingPx } : {}), ...(wordSpacingPx !== undefined ? { wordSpacingPx } : {}), ...(emphasis ? { emphasis } : {}), ...(Number.isFinite(indentPx) && indentPx > 0 ? { indentPx } : {}), ...(headingConfig.lineSpan !== undefined ? { lineSpan: headingConfig.lineSpan } : {}), ...(headingConfig.jidori !== undefined ? { jidori: headingConfig.jidori } : {}) };
}

export function resolveMathDisplayStyle(resolved: ResolvedConfig): BlockStyle {
  const dpi = resolved.page.dpi;
  const fontSizePx = dimensionToPx(resolved.bodyText.fontSize, dpi) * resolved.math.fontSizeScale;
  const lineHeightPx = computeBaselineGrid(resolved);
  const weight = resolved.bodyText.fontWeight.toString();
  const fontString = buildFontString(resolved.bodyText.fontFamily, fontSizePx, weight);
  const marginTopPx = dimensionToPx(resolved.math.marginTop, dpi, fontSizePx);
  const marginBottomPx = dimensionToPx(resolved.math.marginBottom, dpi, fontSizePx);
  const color = resolved.math.color?.hex ?? resolved.bodyText.color.hex;
  return {
    fontString,
    fontSizePx,
    lineHeightPx,
    color,
    textAlign: 'center',
    hyphenate: false,
    marginTopPx,
    marginBottomPx,
    firstLineIndentPx: 0,
    hangingIndent: false,
  };
}

/** Block style for Markdown blockquotes (`> …`), from
 *  `bodyText.blockquote` over the body's face, size, leading, alignment and
 *  hyphenation: its colour (1.4's grey by default), italics (a `*…*` run
 *  inside flips back to upright), the side indent every line takes
 *  (`indentPx`) and the first-line indent measured from it (the body's
 *  unless the blockquote names one). The body's bold, italic and
 *  reference colours do not apply, as in postext 1.4. */
export function resolveBlockquoteStyle(resolved: ResolvedConfig): BlockStyle {
  const dpi = resolved.page.dpi;
  const body = resolved.bodyText;
  // A resolved configuration built by hand may lack it.
  const quote = body.blockquote ?? DEFAULT_BLOCKQUOTE_CONFIG;
  const fontSizePx = dimensionToPx(body.fontSize, dpi);
  const lineHeightPx = computeBaselineGrid(resolved);
  const faces = textFaces(body.fontFamily, fontSizePx, body.fontWeight, body.boldFontWeight, quote.italic, body.emphasis);
  const textAlign = body.textAlign;
  const hyphenation = hyphenationFor(body.hyphenation.enabled, textAlign, resolved, fontSizePx);
  const firstLineIndentPx = dimensionToPx(quote.firstLineIndent ?? body.firstLineIndent, dpi, fontSizePx);
  const hangingIndent = body.hangingIndent;
  const indentPx = dimensionToPx(quote.indent, dpi, fontSizePx);
  return {
    ...faces,
    fontSizePx,
    lineHeightPx,
    color: quote.color.hex,
    textAlign,
    ...hyphenation,
    marginTopPx: 0,
    marginBottomPx: 0,
    firstLineIndentPx,
    hangingIndent,
    ...(Number.isFinite(indentPx) && indentPx > 0 ? { indentPx } : {}),
    ...(body.smallCaps ? { smallCaps: true } : {}),
    ...(body.emphasis ? { emphasis: body.emphasis } : {}),
    ...tabFields(body.tabStops, body.tabInterval),
  };
}

/** A hanging length's measurer fields, shared by paragraph styles and box
 *  bodies (#620, #1451): the turnovers at `hangPx`; the first line at the
 *  edge (`firstLineIndentPx` is then the hang), or at its own indent when
 *  the style sets one itself (`ownFirstLineIndent`), which pairs with the
 *  hang. An inherited first-line indent gives way to it. */
function lengthHang(hangPx: number, ownFirstLineIndent: boolean | undefined, firstLinePx: () => number): { hangs: boolean; firstLineIndentPx: number; paired: { hangingIndentPx?: number } } {
  const hangs = Number.isFinite(hangPx) && hangPx > 0;
  const paired = hangs && ownFirstLineIndent === true;
  return { hangs, firstLineIndentPx: hangs && !paired ? hangPx : firstLinePx(), paired: paired ? { hangingIndentPx: hangPx } : {} };
}

/** Block style for paragraphs inside a `:::paragraphs{style="…"}` container.
 *  Mirrors {@link resolveBodyStyle} (reference colours come from the body
 *  text; the bold and italic colours too, unless the style sets its own)
 *  with the style's own face, weights, slant, size, leading, alignment,
 *  indents and small caps. A non-zero `hangingIndent`
 *  turns into the measurer's hanging mode (lines 2+ indented; the first
 *  line keeps a first-line indent the style sets itself, #620), and `indent`
 *  shifts every line (`indentPx`); `spaceBetween` lands in
 *  `marginBottomPx`, the same slot body `paragraphSpacing` uses, so the gap
 *  flows through pending spacing and the grid snap like any other margin. */
export function resolveParagraphStyle(
  style: ResolvedParagraphStyleConfig,
  resolved: ResolvedConfig,
): BlockStyle {
  const dpi = resolved.page.dpi;
  const body = resolved.bodyText;
  const fontSizePx = dimensionToPx(style.fontSize, dpi);
  const lh = style.lineHeight;
  const lineHeightPx = lh.unit === 'em' || lh.unit === 'rem'
    ? fontSizePx * lh.value
    : dimensionToPx(lh, dpi, fontSizePx);
  const faces = textFaces(style.fontFamily, fontSizePx, style.fontWeight, style.boldFontWeight, style.italic, body.emphasis);
  const textAlign = style.textAlign;
  const hyphenation = hyphenationFor(style.hyphenation, textAlign, resolved, fontSizePx);
  const hang = lengthHang(dimensionToPx(style.hangingIndent, dpi, fontSizePx), style.ownFirstLineIndent, () => dimensionToPx(style.firstLineIndent, dpi, fontSizePx));
  const { firstLineIndentPx, hangs: hangingIndent } = hang;
  const marginBottomPx = dimensionToPx(style.spaceBetween, dpi, fontSizePx);
  const indentPx = style.indent ? dimensionToPx(style.indent, dpi, fontSizePx) : 0;
  const endIndentPx = style.endIndent ? dimensionToPx(style.endIndent, dpi, fontSizePx) : 0;
  // Tracking (#907): left unset at zero so untracked styles measure (and
  // cache) exactly as before.
  const trackingPx = style.letterSpacing ? dimensionToPx(style.letterSpacing, dpi, fontSizePx) : 0;
  return {
    ...faces,
    fontSizePx,
    lineHeightPx,
    color: style.color.hex,
    boldColor: style.boldColor?.hex ?? body.boldColor?.hex,
    italicColor: style.italicColor?.hex ?? body.italicColor?.hex,
    ...(body.emphasis ? emphasisFields(body.emphasis, { boldColor: style.boldColor?.hex ?? body.boldColor?.hex, italicColor: style.italicColor?.hex ?? body.italicColor?.hex }) : {}),
    referenceColor: body.referenceColor.hex,
    referenceBold: body.referenceBold,
    referenceItalic: body.referenceItalic,
    textAlign,
    ...hyphenation,
    marginTopPx: 0,
    marginBottomPx,
    firstLineIndentPx,
    hangingIndent,
    ...hang.paired,
    ...(Number.isFinite(indentPx) && indentPx > 0 ? { indentPx } : {}),
    ...(Number.isFinite(endIndentPx) && endIndentPx > 0 ? { endIndentPx } : {}),
    ...(style.smallCaps ? { smallCaps: true } : {}),
    ...(style.textTransform === 'uppercase' ? { uppercase: true } : {}),
    ...(Number.isFinite(trackingPx) && trackingPx !== 0 ? { letterSpacingPx: trackingPx } : {}),
    ...(style.wordSpacing && Number.isFinite(dimensionToPx(style.wordSpacing, dpi, fontSizePx)) && dimensionToPx(style.wordSpacing, dpi, fontSizePx) !== 0
      ? { wordSpacingPx: dimensionToPx(style.wordSpacing, dpi, fontSizePx) }
      : body.wordSpacing && Number.isFinite(dimensionToPx(body.wordSpacing, dpi, fontSizePx)) && dimensionToPx(body.wordSpacing, dpi, fontSizePx) !== 0
        ? { wordSpacingPx: dimensionToPx(body.wordSpacing, dpi, fontSizePx) }
        : {}),
    ...(style.minWordSpacing !== undefined ? { minWordSpacing: style.minWordSpacing } : {}),
    ...(style.maxWordSpacing !== undefined ? { maxWordSpacing: style.maxWordSpacing } : {}),
    ...(style.wordBreak ? { cjkWordBreak: style.wordBreak } : {}),
    ...tabFields(style.tabStops ?? body.tabStops, style.tabInterval ?? body.tabInterval),
    ...(style.dropCap ? { dropCap: style.dropCap } : {}),
  };
}
