// What the JATS writer carries from part to part (#1964): the settings, the
// book's numbers and targets, the identifiers given, the notes cited and
// the warnings.

import type { ArticleMetadata } from '../article/types.js';
import type { ContentBlock } from '../parse/types.js';
import type { CountedTarget } from '../pipeline/text/statementNumbering.js';
import type { PostextConfig, Resource } from '../types.js';
import type { ResolvedConfig } from '../vdt.js';
import type { BookNumbers } from '../word/semantic/engineNumbers.js';
import type { JatsCitations } from './back/citations.js';
import type { FigureFiles } from './body/assets.js';
import type { JatsResult, JatsWarning, JatsWarningCode } from './types.js';
import type { IdRegistry } from './xml.js';

/** A heading a reference can point to. */
export interface HeadingTarget {
  xmlId: string;
  /** Its number as printed ("2.1"), or undefined. */
  number?: string;
  title: string;
}

/** A footnote: its id, its number and its text once written. */
export interface JatsNote {
  xmlId: string;
  label: string;
  block: ContentBlock;
  chapter: number;
  xml?: string;
}

export interface JatsContext {
  settings: JatsResult['settings'];
  config: PostextConfig;
  resolved: ResolvedConfig;
  lang: string;
  article: ArticleMetadata | null;
  ids: IdRegistry;
  warn(code: JatsWarningCode, message: string, path?: string): void;
  warnings: JatsWarning[];
  resources: Map<string, Resource>;
  numbers: BookNumbers;
  /** Numbered equations and statements by their source id. */
  targets: Map<string, CountedTarget>;
  /** Every heading of the article: its section's id and number. */
  sections: Map<ContentBlock, HeadingTarget>;
  /** Headings with an id (`{#id}`), by that id. */
  headings: Map<string, HeadingTarget>;
  /** Inline anchors (`{#id}`), by id: the XML id of their `target`. */
  anchors: Map<string, string>;
  /** Display formulas by the source ids their `\label`s give: the XML id
   *  of the `disp-formula`. */
  formulas: Map<string, string>;
  /** Footnotes in the order they are first cited. */
  notes: JatsNote[];
  /** Footnote definitions by chapter, by id. */
  noteDefs: Map<string, ContentBlock>[];
  citations?: JatsCitations;
  files: FigureFiles;
  /** Resources written as `fig` or `table-wrap`, by resource id: the XML id. */
  placed: Map<string, string>;
  /** Resources an `xref` points to. */
  referenced: Set<string>;
  /** Resources shown by a `::resource` block somewhere in the article. */
  blockResources: Set<string>;
  /** The chapter being written. */
  chapter: number;
  mathCount: number;
  /** BITS (#2005): the `target` a block with index marks opens with. */
  indexTargets?: Map<ContentBlock, string>;
  /** BITS: the notes before the book part being written; its notes are
   *  numbered from 1 after them. */
  noteBase?: number;
}

/** A warning, once per code and message. */
export function warner(list: JatsWarning[]): JatsContext['warn'] {
  const seen = new Set<string>();
  return (code, message, path) => {
    const key = `${code}\u0000${message}\u0000${path ?? ''}`;
    if (seen.has(key)) return;
    seen.add(key);
    list.push({ code, message, ...(path ? { path } : {}) });
  };
}

/** The XML id a resource gets. */
export const resourceXmlId = (ctx: JatsContext, id: string): string => ctx.ids.for('res', id);
