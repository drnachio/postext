import type { CodeTable } from './codes.js';

/** A run of text with its emphasis, or cells already written (a formula). */
export type BraillePiece = { text: string; italic?: boolean; bold?: boolean } | { cells: string };

/** What the translator could not write as the code asks, by kind. */
export interface TranslateReport {
  /** A character no table has: left out. */
  untranslated(ch: string): void;
  /** A sign the code lacks, written with its UEB sign. */
  borrowed?(ch: string): void;
  /** An accent the code has no letter for: the bare letter written. */
  accent?(ch: string): void;
}

export interface TranslateOptions {
  table: CodeTable;
  grade: 1 | 2;
  report?: TranslateReport;
}
