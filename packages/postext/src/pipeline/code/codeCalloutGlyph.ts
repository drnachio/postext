/**
 * The glyph of a code callout (#2010): its number in a circle, a square,
 * brackets or bare, drawn as a chip box so every output paints it alike
 * and any number fits (no Unicode ①–⑳ ceiling). Set at the end of a code
 * line, in front of an item of the explanation list, and in the text
 * (`:conum[n]`).
 */

import type { CodeCalloutGlyph, ResolvedCodeCalloutsConfig } from '../../types.js';
import type { ChipBox } from '../../parse/index.js';
import { CONUM_CHIP_STYLE } from '../../parse/inlineFormatting.js';
import type { VDTChip, VDTLineSegment } from '../../vdt.js';
import { buildFontString, measureTextWidth } from '../../measure/index.js';
import { dimensionToPx } from '../../units.js';

const BOXED: ReadonlySet<CodeCalloutGlyph> = new Set(['circled', 'circledFilled', 'square', 'squareFilled']);
const FILLED: ReadonlySet<CodeCalloutGlyph> = new Set(['circledFilled', 'squareFilled']);

/** The characters a glyph prints. */
export function conumText(glyph: CodeCalloutGlyph, n: number): string {
  return glyph === 'parenthesised' ? `(${n})` : glyph === 'bracketed' ? `[${n}]` : String(n);
}

/** The number's colour: the style's, else white in a filled shape and
 *  `background` in any other (the outline's colour, or the bare number's,
 *  as the docs say); `fallback` only without a background. */
function inkOf(cfg: ResolvedCodeCalloutsConfig, glyph: CodeCalloutGlyph, fallback: string): string {
  if (cfg.color) return cfg.color.hex;
  if (FILLED.has(glyph)) return '#ffffff';
  return cfg.background?.hex ?? fallback;
}

/** What a glyph is drawn with at a text size. */
interface GlyphLook {
  font: string;
  sizePx: number;
  family: string;
}

function lookAt(cfg: ResolvedCodeCalloutsConfig, family: string, textSizePx: number, dpi: number): GlyphLook {
  const sizePx = Math.max(1, dimensionToPx(cfg.fontSize, dpi, textSizePx));
  const fam = cfg.fontFamily ?? family;
  return { font: buildFontString(fam, sizePx, String(cfg.fontWeight), 'normal'), sizePx, family: fam };
}

/** The chip box of a glyph in text of `textSizePx` (for `:conum[n]`, set
 *  by the rich-text measurer like any chip). */
export function conumChipBox(cfg: ResolvedCodeCalloutsConfig, glyph: CodeCalloutGlyph, family: string, textSizePx: number, dpi: number, fallbackInk: string): ChipBox {
  const look = lookAt(cfg, family, textSizePx, dpi);
  const boxed = BOXED.has(glyph);
  const filled = FILLED.has(glyph);
  const pad = boxed ? look.sizePx * 0.12 : 0;
  const border = boxed && !filled ? Math.max(0.6, look.sizePx * 0.09) : 0;
  const height = look.sizePx * 1.05 + 2 * (pad + border);
  return {
    styleId: CONUM_CHIP_STYLE,
    fontFamily: look.family,
    fontSizePx: look.sizePx,
    bold: cfg.fontWeight >= 600,
    italic: false,
    color: inkOf(cfg, glyph, fallbackInk),
    ...(filled ? { background: cfg.background.hex } : {}),
    ...(border > 0 ? { borderColor: cfg.background.hex } : {}),
    borderWidthPx: border,
    borderRadiusPx: glyph.startsWith('circled') ? height : look.sizePx * 0.18,
    paddingXPx: boxed ? look.sizePx * 0.22 : 0,
    paddingYPx: pad,
    gapPx: 0,
    // A circle is never narrower than it is tall.
    ...(boxed ? { minWidthPx: height } : {}),
    direction: 'ltr',
  };
}

/**
 * The glyph of number `n` as a line segment: a chip box drawn from the
 * segment's left edge, its number centred in it, on the line's baseline.
 */
export function conumSegment(
  cfg: ResolvedCodeCalloutsConfig,
  glyph: CodeCalloutGlyph,
  n: number,
  family: string,
  textSizePx: number,
  dpi: number,
  fallbackInk: string,
  href?: string,
): VDTLineSegment {
  const box = conumChipBox(cfg, glyph, family, textSizePx, dpi, fallbackInk);
  const look = lookAt(cfg, family, textSizePx, dpi);
  const text = conumText(glyph, n);
  const textWidth = measureTextWidth(text, look.font);
  const border = box.borderWidthPx;
  const ownPad = box.paddingXPx;
  const minInner = Math.max(0, (box.minWidthPx ?? 0) - 2 * (ownPad + border));
  const inner = Math.max(textWidth, minInner);
  const paddingX = ownPad + (inner - textWidth) / 2;
  const boxWidth = textWidth + 2 * (paddingX + border);
  // The box centred on the digits' height (about 0.72 em above the
  // baseline): as far above their top as below their foot.
  const half = (look.sizePx * 1.05) / 2 + box.paddingYPx + border;
  const middle = look.sizePx * 0.36;
  const ascent = middle + half;
  const descent = half - middle;
  const chip: VDTChip = {
    styleId: CONUM_CHIP_STYLE,
    runs: [{ text, fontString: look.font, width: textWidth, ...(box.bold ? { bold: true } : {}) }],
    marginLeft: 0,
    marginRight: 0,
    boxWidth,
    ascent,
    descent,
    paddingX,
    borderWidth: border,
    borderRadius: Math.min(box.borderRadiusPx, (ascent + descent) / 2, boxWidth / 2),
    ...(box.background ? { background: box.background } : {}),
    ...(box.borderColor ? { borderColor: box.borderColor } : {}),
    ...(box.color ? { color: box.color } : {}),
  };
  return {
    kind: 'text',
    text: '',
    width: boxWidth,
    chip,
    inserted: true,
    codeCallout: { number: n, label: String(n), ...(href ? { href } : {}) },
  };
}

/** The room between glyphs of one line: a quarter of the glyph size. */
export function conumSpacing(cfg: ResolvedCodeCalloutsConfig, textSizePx: number, dpi: number): number {
  return Math.max(1, dimensionToPx(cfg.fontSize, dpi, textSizePx)) * 0.25;
}
