import type { InlineSpan } from '../../parse/index.js';
import type { MeasuredBlock, MeasureBlockOptions } from '../types.js';
import { isBlankBody, isBlankText } from '../spaces.js';
import { measure } from '../../pipeline/nativeParagraph.js';

/** Measure styled spans before they have a page or a source address. */
export function measureRichBlock(
  spans: InlineSpan[], normalFont: string, boldFont: string, italicFont: string, boldItalicFont: string,
  maxWidthPx: number, lineHeightPx: number, options?: MeasureBlockOptions,
): MeasuredBlock {
  if (spans.every(s => isBlankBody(s.text))) return { lines: [], totalHeight: 0 };
  return measure({ spans }, [normalFont, boldFont, italicFont, boldItalicFont], maxWidthPx, lineHeightPx, options);
}

/** A snippet in a caption or table cell may consist entirely of NBSP. */
export function measureRichSnippet(
  spans: InlineSpan[], normalFont: string, boldFont: string, italicFont: string, boldItalicFont: string,
  maxWidthPx: number, lineHeightPx: number, options?: MeasureBlockOptions,
): MeasuredBlock {
  if (spans.every(s => isBlankText(s.text))) return { lines: [], totalHeight: 0 };
  return measure({ spans }, [normalFont, boldFont, italicFont, boldItalicFont], maxWidthPx, lineHeightPx, options);
}
