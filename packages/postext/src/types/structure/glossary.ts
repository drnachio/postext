// Glossaries, abbreviations and symbols (#1961). The entries are content:
// they are written in the Markdown, in `:::terms` blocks, and cited in the
// text with `:gls{id}`. The config only says how first uses read, which
// lists exist and how an entry is set.

import type { Dimension } from '../page.js';

/** What an entry names: a word or phrase, an abbreviation, or a symbol. */
export type GlossaryEntryKind = 'term' | 'acronym' | 'symbol';

/** One entry of a `:::terms` block, keyed by `id`. */
export interface GlossaryEntry {
  id: string;
  /** Default: `acronym` when `short` is set, `symbol` when `symbol` is,
   *  else `term`. */
  kind?: GlossaryEntryKind;
  /** The word or phrase (a term). Default: the id. */
  term?: string;
  /** Its plural. Default: `term` + `s`. */
  plural?: string;
  /** An abbreviation's short form (`PDF/UA`). */
  short?: string;
  shortPlural?: string;
  /** An abbreviation's long form (`PDF for Universal Accessibility`). */
  long?: string;
  longPlural?: string;
  /** A symbol as written in the text (inline Markdown, `$\lambda$`). */
  symbol?: string;
  /** A symbol's unit (`nm`). */
  unit?: string;
  /** The definition, in inline Markdown. */
  description?: string;
  /** The key the list sorts the entry by. Default: its headword. */
  sort?: string;
  /** Other entries the reader is sent to, by id. */
  see?: string[];
  seeAlso?: string[];
  /** The list the entry prints in. Default: `abbreviations` for an
   *  acronym, `symbols` for a symbol, `main` for a term. */
  list?: string;
  /** `false` leaves the entry out of the check for its words written out
   *  in plain text (`glossary.checks.unmarkedUse`, #1991). Default true. */
  check?: boolean;
}

/** How a first use of an abbreviation reads. */
export type GlossaryFirstUseForm = 'long-short' | 'short-long' | 'long' | 'short';

export interface GlossaryFirstUseConfig {
  /** Where first uses are counted: across the book, from each chapter
   *  (each document and each level-1 heading), or never (every use reads as
   *  a later one). Default `book`. */
  scope?: 'book' | 'chapter' | 'none';
  /** An abbreviation's first use. Default `long-short`. */
  form?: GlossaryFirstUseForm;
  /** A term's first use in italics, as a defining use is set. Default
   *  false. */
  italic?: boolean;
}

/** One list `:::glossary{list=…}` prints. */
export interface GlossaryListConfig {
  /** `alphabetical` (the index's collation in the document's language) or
   *  `definition` (the order the `:::terms` blocks give). Default
   *  `alphabetical`, `definition` for `symbols`. */
  sort?: 'alphabetical' | 'definition';
  /** The pages each entry is used on, after it. Default true. */
  pages?: boolean;
}

/** Which uses of an entry set its definition in the margin (#1989):
 *  `first`, the entry's first use in the book (the chapters before count
 *  when `firstUse.scope` is `book`); `firstPerChapter`, its first use in
 *  each chapter (each document and each level-1 heading); `every`, each
 *  use. */
export type GlossaryMarginUse = 'first' | 'firstPerChapter' | 'every';

/** The margin a definition stands in: `outer` and `inner` follow the
 *  page's side (the outer margin is the right one of a recto), `left` and
 *  `right` are fixed. A layout with a side column for floats
 *  (`layout.sideColumnRole: 'floats'`) sets the definitions in that column
 *  whatever the side says. */
export type GlossaryMarginSide = 'outer' | 'inner' | 'left' | 'right';

/** What becomes of a definition the margin has no room for: `footnote`,
 *  it is set as a footnote of the use; `none`, it is left out. Either way
 *  the build warns (`glossaryMarginUnplaced`). */
export type GlossaryMarginFallback = 'footnote' | 'none';

/** Definitions in the margin beside the line of a use (#1989), as
 *  textbooks set a key term's meaning where it is first used. The note
 *  stays on the page of its use, its first line level with the use's
 *  line; notes on close lines stack downward. */
export interface GlossaryMarginConfig {
  /** Default false. */
  enabled?: boolean;
  /** Default `first`. */
  use?: GlossaryMarginUse;
  /** Default `outer`. */
  side?: GlossaryMarginSide;
  /** The paragraph style of the notes (an id of `paragraphStyles`).
   *  Unset: the body face at 80 % of its size and leading, ragged. */
  paragraphStyle?: string;
  /** The note opens with the entry's headword, in bold. Default true. */
  headword?: boolean;
  /** Between the text block and the note. Default `4mm`. */
  gap?: Dimension;
  /** The note's width. Unset: the margin less the gap, and less the gap
   *  again at the trim edge. */
  width?: Dimension;
  /** Between two notes stacked one under the other. Default `0.5em` of
   *  the note's size. */
  spacing?: Dimension;
  /** A definition longer than this many lines is not set in the margin.
   *  Default 8. */
  maxLines?: number;
  /** Default `footnote`. */
  fallback?: GlossaryMarginFallback;
}

export interface ResolvedGlossaryMarginConfig {
  enabled: boolean;
  use: GlossaryMarginUse;
  side: GlossaryMarginSide;
  paragraphStyle?: string;
  headword: boolean;
  gap: Dimension;
  width?: Dimension;
  spacing: Dimension;
  maxLines: number;
  fallback: GlossaryMarginFallback;
}

/** Checks of the text against its glossary (#1991), read from the source
 *  alone. Layout ignores them. */
export interface GlossaryChecksConfig {
  /** Report each place the text writes an entry's words out in plain text
   *  (an abbreviation's short form, a term) where a `:gls` use may have
   *  been meant: the `glossaryUnmarkedUse` warning. An entry with
   *  `check: false` is left out. Default false. */
  unmarkedUse?: boolean;
}

export interface ResolvedGlossaryChecksConfig {
  unmarkedUse: boolean;
}

export interface GlossaryConfig {
  firstUse?: GlossaryFirstUseConfig;
  /** Checks of the text against the entries (#1991). */
  checks?: GlossaryChecksConfig;
  /** Definitions in the margin at the uses (#1989). */
  margin?: GlossaryMarginConfig;
  /** Which uses link to their entry in the list: `first` (the first use in
   *  each scope), `all` or `none`. Default `first`. */
  link?: 'first' | 'all' | 'none';
  /** A list prints the entries the text uses only. Default true. */
  onlyUsed?: boolean;
  /** Between an entry's headword and its definition. Default an en space. */
  separator?: string;
  /** Before the pages of an entry. Default `, `. */
  pagesSeparator?: string;
  /** The paragraph style of a list's entries (an id of `paragraphStyles`).
   *  Unset: a built-in hanging style in the body face. */
  paragraphStyle?: string;
  /** The headword's weight: bold unless false. */
  boldHeadword?: boolean;
  /** Per list name (`main`, `abbreviations`, `symbols`, or one an entry's
   *  `list` names). */
  lists?: Record<string, GlossaryListConfig>;
}

export interface ResolvedGlossaryConfig {
  firstUse: Required<GlossaryFirstUseConfig>;
  link: 'first' | 'all' | 'none';
  onlyUsed: boolean;
  separator: string;
  pagesSeparator: string;
  paragraphStyle?: string;
  boldHeadword: boolean;
  lists: Record<string, GlossaryListConfig>;
  /** Present only when the config sets `margin`. */
  margin?: ResolvedGlossaryMarginConfig;
  /** Present only when the config sets `checks`. */
  checks?: ResolvedGlossaryChecksConfig;
}

/** What the words of a glossary use are (#1988), carried from the text to
 *  the outputs: on the link range of the use (`InlineLink.gloss`) and on
 *  its laid-out words (`VDTLineSegment.gloss`). The tagged PDF gives an
 *  abbreviation's short form its expansion (`/E`) and an entry's headword
 *  the list item's label; the HTML and EPUB outputs write `<abbr title>`
 *  and `<dfn>`. Uses that are neither (a later use of a term, a symbol)
 *  carry none. */
export interface GlossaryUseMark {
  /** The entry's id: its anchor in the list is `gls-<id>`. */
  id: string;
  /** `abbr`: an abbreviation's short form, standing for `expansion`;
   *  `dfn`: a term's first (defining) use; `head`: an entry's headword in
   *  a printed list. */
  role: 'abbr' | 'dfn' | 'head';
  /** What an `abbr` stands for: the abbreviation's long form, as plain
   *  text. */
  expansion?: string;
  /** The use's number in its text: two uses side by side stay apart. */
  n: number;
}

/** What one chapter hands the next: the book's entries and the entries
 *  whose first use has been read (scope `book`). */
export interface GlossaryCarry {
  entries?: GlossaryEntry[];
  used?: string[];
  /** The uses whose margin definition found no room (#1989), as
   *  `<id>#<n>` (the entry's n-th use in the text, from 1): set by the
   *  build, which lays the text out again with each as a footnote of the
   *  use. Hosts leave it out. */
  marginFootnotes?: string[];
}
