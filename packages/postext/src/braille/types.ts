// The braille writer's options and result (#1977).

import type { BrailleConfig, PostextConfig, Resource, ResolvedBrailleConfig } from '../types.js';

export interface BrailleChapter {
  id: string;
  markdown: string;
}

export interface BrailleDocumentOptions {
  chapters: readonly BrailleChapter[];
  config?: PostextConfig;
  resources?: readonly Resource[];
  /** Over the config's `braille`, field by field. */
  braille?: BrailleConfig;
  /** The book's language (for `code: 'auto'`); the config's `locale`
   *  otherwise. */
  lang?: string;
  /** The title page's title, when the first chapter's front matter gives
   *  none. */
  title?: string;
}

export interface BrailleWarning {
  code:
    /** Characters no table writes, left out. */
    | 'untranslated'
    /** Signs the code lacks, written with their UEB sign. */
    | 'borrowedSign'
    /** Accented letters the code has no cell for, written bare. */
    | 'accentDropped'
    /** Formulas written as TeX: the speech engine could not write them. */
    | 'mathFallback'
    /** Grade 2 asked for a code that has only grade 1 here. */
    | 'gradeUnavailable'
    /** Content with no braille form here (a music score, a comic page, a
     *  contents list), left out. */
    | 'skipped';
  message: string;
}

export interface BrailleResult {
  /** The book as a BRF file: North American Braille ASCII, lines ending
   *  in CR LF, each page ending with a form feed. */
  brf: string;
  /** The pages, each line as Unicode braille cells, the page number's
   *  line last. */
  pages: string[][];
  settings: ResolvedBrailleConfig;
  warnings: BrailleWarning[];
  /** The title and language the PEF head names. */
  title: string;
  lang: string;
}

/** A finished PEF publication. The XML already holds the Unicode rows. */
export interface BraillePefResult extends Omit<BrailleResult, 'pages' | 'brf'> {
  pef: string;
  pageCount: number;
}
