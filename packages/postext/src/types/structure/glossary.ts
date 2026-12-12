// Glossaries, abbreviations and symbols (#1961). The entries are content:
// they are written in the Markdown, in `:::terms` blocks, and cited in the
// text with `:gls{id}`. The config only says how first uses read, which
// lists exist and how an entry is set.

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

export interface GlossaryConfig {
  firstUse?: GlossaryFirstUseConfig;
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
}

/** What one chapter hands the next: the book's entries and the entries
 *  whose first use has been read (scope `book`). */
export interface GlossaryCarry {
  entries?: GlossaryEntry[];
  used?: string[];
}
