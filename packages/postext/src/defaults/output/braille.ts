// The braille edition's settings (#1977): code, grade, page size in cells
// and lines, and the code formulas are written in.

import type { BrailleCode, BrailleConfig, BrailleGrade, BrailleMathCode, ResolvedBrailleConfig } from '../../types.js';

export const BRAILLE_CODES: readonly BrailleCode[] = ['auto', 'ueb', 'es', 'fr'];
export const BRAILLE_GRADES: readonly BrailleGrade[] = [1, 2];
export const BRAILLE_MATH_CODES: readonly BrailleMathCode[] = ['nemeth', 'latex'];

/** The defaults as written: the code taken from the book's language (the
 *  math code is UEB's; the other codes default to `latex`). */
export const DEFAULT_BRAILLE_CONFIG: Required<BrailleConfig> = {
  code: 'auto',
  grade: 1,
  cellsPerLine: 40,
  linesPerPage: 25,
  mathCode: 'nemeth',
};

const whole = (v: unknown, lo: number, hi: number, d: number): number =>
  typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, Math.round(v))) : d;

/** The code `auto` gives a book in `locale`: Spanish and French books
 *  their own, every other language UEB. */
export function brailleCodeFor(locale: string | undefined): ResolvedBrailleConfig['code'] {
  const base = (locale ?? 'en').toLowerCase().split(/[-_]/)[0];
  return base === 'es' ? 'es' : base === 'fr' ? 'fr' : 'ueb';
}

/** `braille` with every value set, for a book in `locale`. */
export function resolveBrailleConfig(partial?: BrailleConfig, locale?: string): ResolvedBrailleConfig {
  const d = DEFAULT_BRAILLE_CONFIG;
  const asked = partial?.code && BRAILLE_CODES.includes(partial.code) ? partial.code : d.code;
  const code = asked === 'auto' ? brailleCodeFor(locale) : asked;
  const grade: BrailleGrade = partial?.grade === 2 ? 2 : 1;
  const mathCode: BrailleMathCode = partial?.mathCode && BRAILLE_MATH_CODES.includes(partial.mathCode)
    ? partial.mathCode
    : code === 'ueb' ? 'nemeth' : 'latex';
  return {
    code,
    grade,
    cellsPerLine: whole(partial?.cellsPerLine, 10, 100, d.cellsPerLine),
    linesPerPage: whole(partial?.linesPerPage, 5, 100, d.linesPerPage),
    mathCode,
  };
}

/** `braille` without the values that restate a default; undefined when
 *  nothing is left. */
export function stripBrailleDefaults(config?: BrailleConfig): BrailleConfig | undefined {
  if (!config) return undefined;
  const d = DEFAULT_BRAILLE_CONFIG;
  const out: BrailleConfig = {};
  if (config.code !== undefined && config.code !== d.code) out.code = config.code;
  if (config.grade !== undefined && config.grade !== d.grade) out.grade = config.grade;
  if (config.cellsPerLine !== undefined && config.cellsPerLine !== d.cellsPerLine) out.cellsPerLine = config.cellsPerLine;
  if (config.linesPerPage !== undefined && config.linesPerPage !== d.linesPerPage) out.linesPerPage = config.linesPerPage;
  // The math code's default follows the text's code: kept as written.
  if (config.mathCode !== undefined) out.mathCode = config.mathCode;
  return Object.keys(out).length > 0 ? out : undefined;
}
