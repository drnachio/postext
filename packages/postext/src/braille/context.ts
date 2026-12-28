// What the braille walk reads as it writes (#1977).

import type { ContentBlock, InlineSpan } from '../parse/types.js';
import type { Resource, ResolvedBrailleConfig } from '../types.js';
import type { FormNumberStyle } from '../parse/formFields.js';
import type { ResolvedConfig } from '../vdt.js';
import type { BookNumbers } from '../word/semantic/engineNumbers.js';
import type { CodeTable } from './codes.js';
import type { BraillePager } from './pager.js';
import type { PlacedResources } from './placed.js';
import type { TranslateOptions } from './translate.js';
import type { BrailleWarning } from './types.js';

export interface BrailleChapterState {
  index: number;
  /** Heading number prefixes, by block index. */
  headingNumbers: (string | undefined)[];
  /** Footnote numbers, by id, in order of first reference. */
  notes: Map<string, number>;
  /** Footnote definitions, by id. */
  defs: Map<string, ContentBlock>;
}

export interface BrailleContext {
  settings: ResolvedBrailleConfig;
  table: CodeTable;
  translate: TranslateOptions;
  pager: BraillePager;
  /** Formula cells, by `formulaKey`. */
  math: Map<string, string>;
  numbers: BookNumbers;
  resolved: ResolvedConfig;
  /** The front matter of the book. */
  metadata: Record<string, unknown>;
  /** The resources, with the words that the figures of the chapter give
   *  them. */
  resources: Map<string, Resource>;
  /** What the print places in another way than block by block. */
  placed: PlacedResources;
  resourceList: Resource[];
  /** The captions that cite a work, their citations written out. */
  citedCaptions: ReadonlyMap<string, InlineSpan[]>;
  /** The same for the notes under figures and tables. */
  citedNotes: ReadonlyMap<string, InlineSpan[]>;
  /** How the value of a number field is shown. */
  fieldNumbers: FormNumberStyle;
  /** A heading's title, by its `{#id}`, for references to it. */
  headingTitles: Map<string, string>;
  chapter: BrailleChapterState;
  warn(code: BrailleWarning['code'], message: string): void;
}
