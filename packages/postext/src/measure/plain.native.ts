import type { MeasuredBlock, MeasureBlockOptions } from './types.js';
import { isBlankBody } from './spaces.js';
import { measure } from '../pipeline/nativeParagraph.js';

/** Measure literal text using the same Rust paragraph worker as the editor. */
export function measureBlock(
  text: string, font: string, maxWidthPx: number, lineHeightPx: number, options?: MeasureBlockOptions,
): MeasuredBlock {
  if (isBlankBody(text)) return { lines: [], totalHeight: 0 };
  return measure({ text }, [font], maxWidthPx, lineHeightPx, options);
}
