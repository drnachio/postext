// Language-aware preparation for plain paragraphs (#764, #770, #1614).
//
// Plain paragraphs are prepared by the engine's internal measurer
// (`measure/plain/prepare.ts`), which measures every segment directly through
// `measure/canvas.ts`. As a result, plain text automatically shares the
// engine's active shaping language (`setMeasureLanguage`), per-language width
// caches, narrow/wide context separation (#770), and font eviction.

import { getMeasureLanguage } from './canvas.js';
import { prepareWithSegments } from './plain/prepare.js';
import type { PrepareOptions, PreparedTextWithSegments } from './plain/types.js';

const SEGMENT_WIDTHS_ONLY: PrepareOptions = { segmentWidthsOnly: true };

/** Whether a language-specific preparation has been requested. */
let followed = false;

/**
 * Prepare `text` in `font` measured in the engine's active shaping language
 * (`setMeasureLanguage`).
 *
 * `segmentWidthsOnly`: the caller breaks the lines itself (Knuth–Plass) and
 * reads the segments, their kinds and their widths, nothing else (#1614).
 * Overflow grapheme fits and soft-hyphen joined narrowing are skipped. The
 * result must not go to `layoutNextLine`: prepare the text again without the
 * option for that.
 */
export function prepareInLanguage(text: string, font: string, segmentWidthsOnly = false): PreparedTextWithSegments {
  if (getMeasureLanguage() !== undefined) followed = true;
  return prepareWithSegments(text, font, segmentWidthsOnly ? SEGMENT_WIDTHS_ONLY : undefined);
}

/** Whether plain-text preparation follows the engine's language (for tests
 *  and diagnostics). */
export function pretextLanguageState(): 'unasked' | 'followed' | 'unreachable' {
  return followed ? 'followed' : 'unasked';
}
