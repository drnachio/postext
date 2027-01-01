import { readyLanguageSession } from '../session/language.js';
import { CODE_TABLES } from './codes.js';
import type { BraillePiece, TranslateOptions, TranslateReport } from './translationTypes.js';

export * from './shared.js';
export type { BraillePiece, TranslateOptions, TranslateReport } from './translationTypes.js';
export { brailleNumber } from './cells.js';

// CodeTable is mutable. Send a customized table only for this request,
// even if the caller changed a field of an exported table in place.
const builtins = new Map(Object.values(CODE_TABLES).map(table => [table, JSON.stringify(table)]));
type Translation = { cells: string; events: [keyof TranslateReport, string][] };

/** Normalize print text, including whitespace at the edges of a run. */
export function normalizeForBraille(text: string): string {
  return readyLanguageSession().request<string>('brailleNormalize', { text });
}

/** Translate runs together, preserving words across emphasis boundaries. */
export function translatePieces(pieces: readonly BraillePiece[], opts: TranslateOptions): string {
  const { table, grade, report } = opts;
  const signature = builtins.get(table);
  const result = readyLanguageSession().request<Translation>('brailleText', {
    code: table.id, grade, report: !!report,
    table: signature && signature === JSON.stringify(table) ? undefined : table,
    pieces: pieces.map(p => 'cells' in p ? { cells: p.cells } : { text: p.text, bold: p.bold, italic: p.italic }),
  });
  // Release the request buffer before a callback can translate another run.
  if (report) for (const [kind, ch] of result.events) report[kind]?.(ch);
  return result.cells;
}

/** Plain text as cells. */
export function translateText(text: string, opts: TranslateOptions): string {
  return translatePieces([{ text }], opts);
}

/** Wrap cells at the given width. First and runover columns start at one. */
export function wrapCells(text: string, width: number, first: number, runover: number, hyphen: string): string[] {
  return readyLanguageSession().request<string[]>('brailleWrap', { text, width, first, runover, hyphen });
}
