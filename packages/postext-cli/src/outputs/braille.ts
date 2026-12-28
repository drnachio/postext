// The braille edition (`postext/braille`, #1977): the book's text and
// formulas as a BRF file (North American Braille ASCII) or as PEF.

import { extname } from 'node:path';
import { setCitationEngineLoader } from 'postext';
import { renderToBrf, brailleToPef, BRAILLE_CODES, BRAILLE_MATH_CODES, type BrailleConfig } from 'postext/braille';
import { UsageError, type Options } from '../args';
import type { Book, BookChapter } from '../input';
import { byteLength, writeOut } from '../io';
import type { Reporter } from '../log';

// The citations and the list of works as the book's citation style prints
// them: loaded when a book cites.
setCitationEngineLoader(() => import('postext-citeproc/register'));

export const BRAILLE_FORMATS = ['brf', 'pef'] as const;
export type BrailleFormat = (typeof BRAILLE_FORMATS)[number];

/** The `braille` settings the options change; `prefix` is `braille-` in
 *  `postext build`. */
export function brailleOptions(opts: Options, prefix = ''): BrailleConfig {
  const s: BrailleConfig = {};
  const code = opts.choice(`${prefix}code`, BRAILLE_CODES);
  if (code) s.code = code;
  const grade = opts.string(`${prefix}grade`);
  if (grade !== undefined) {
    if (grade !== '1' && grade !== '2') throw new UsageError(`--${prefix}grade takes 1 or 2, not "${grade}"`);
    s.grade = grade === '2' ? 2 : 1;
  }
  const cells = opts.number(`${prefix}cells`);
  if (cells !== undefined) s.cellsPerLine = cells;
  const lines = opts.number(`${prefix}lines`);
  if (lines !== undefined) s.linesPerPage = lines;
  const math = opts.choice(prefix ? `${prefix}math` : 'math-code', BRAILLE_MATH_CODES);
  if (math) s.mathCode = math;
  return s;
}

/** BRF unless the file ends in .pef (or `--format pef` says so). */
export function brailleFormatOf(out: string, asked?: BrailleFormat): BrailleFormat {
  return asked ?? (extname(out).toLowerCase() === '.pef' ? 'pef' : 'brf');
}

export async function writeBraille(book: Book, chapters: readonly BookChapter[], settings: BrailleConfig, format: BrailleFormat, reporter: Reporter, out: string): Promise<void> {
  const result = await reporter.time('braille', () => renderToBrf({
    chapters: chapters.map((c, i) => ({ id: c.file ?? `chapter-${i + 1}`, markdown: c.markdown })),
    config: book.config,
    resources: book.resources,
    braille: settings,
    lang: book.config.locale ?? book.locale,
    title: book.name,
  }));
  for (const w of result.warnings) reporter.warn({ kind: `braille.${w.code}`, severity: 'warning', message: w.message });
  const data = format === 'pef' ? brailleToPef(result, { date: new Date().toISOString().slice(0, 10) }) : result.brf;
  await writeOut(out, data);
  reporter.output({ kind: format, path: out, bytes: byteLength(data), pages: result.pages.length });
  const s = result.settings;
  reporter.info(`${book.name}: ${result.pages.length} braille pages (${s.code}, grade ${s.grade}, ${s.cellsPerLine}×${s.linesPerPage}, formulas ${s.mathCode})`);
}
