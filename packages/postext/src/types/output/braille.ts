/** How the braille edition is written (#1977): `renderToBrf` in
 *  `postext/braille` reads it, after its own options. Layout ignores it. */
export interface BrailleConfig {
  /** The literary code the text is written in: `ueb` (Unified English
   *  Braille), `es` (Spanish, ONCE), `fr` (French, the 2008 unified code),
   *  or `auto`, which takes the book's language (`es` and `fr` books their
   *  own code, every other language UEB). Defaults to `auto`. */
  code?: BrailleCode;
  /** `1` uncontracted, or `2` contracted. Grade 2 is written for UEB only,
   *  with the whole-word contractions (wordsigns and the strong
   *  contractions standing alone), not the groupsigns inside a word;
   *  another code writes grade 1. Defaults to 1. */
  grade?: BrailleGrade;
  /** Cells on a braille line, 10–100. Defaults to 40. */
  cellsPerLine?: number;
  /** Lines on a braille page, the page number's line included, 5–100.
   *  Defaults to 25. */
  linesPerPage?: number;
  /** How formulas are written: `nemeth` (the Nemeth Code, from the speech
   *  engine's braille modality, set between the Nemeth switch indicators
   *  in UEB text), or `latex` (the formula's TeX, written in the text's
   *  code). Defaults to `nemeth` for UEB and `latex` for the other codes. */
  mathCode?: BrailleMathCode;
}

export type BrailleCode = 'auto' | 'ueb' | 'es' | 'fr';
export type BrailleGrade = 1 | 2;
export type BrailleMathCode = 'nemeth' | 'latex';

/** {@link BrailleConfig} with every value set and `code: 'auto'` read. */
export interface ResolvedBrailleConfig {
  code: Exclude<BrailleCode, 'auto'>;
  grade: BrailleGrade;
  cellsPerLine: number;
  linesPerPage: number;
  mathCode: BrailleMathCode;
}
