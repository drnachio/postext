// What the measuring code reads of the module state besides its
// arguments, as one key (moved out of `composedPages/measureMemo.ts`, which
// re-exports it, for the measures kept between passes, #1824).
import { getMeasureArabicNumbers, getMeasureDirection } from '../../../measure/rtl/bidiLines.js';
import { measureLanguageKey } from '../../../measure/canvas.js';
import { getMeasureRegion, getMeasureUprightDigits, getMeasureWritingMode } from '../../../measure/vertical.js';

/** Writing mode, region, upright digits, direction, Arabic numerals and
 *  language. */
export const measureStateKey = (): string =>
  `${getMeasureWritingMode()}${getMeasureRegion()}${getMeasureUprightDigits()}${getMeasureDirection()}${getMeasureArabicNumbers() ? 'a' : ''}${measureLanguageKey()}`;
