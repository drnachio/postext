// How the Markdown of a document is read (#1950): GitHub-flavoured Markdown
// turned into the structures Postext already has.

/**
 * Which Markdown the engine reads besides its own (#1950):
 * - `'gfm'` (the default): GitHub-flavoured Markdown, as LLMs, READMEs,
 *   static-site generators, headless CMSs and Pandoc write it. A pipe
 *   table becomes a table resource set where it stands; an image alone on
 *   its line (`![alt](src "title")`) becomes a picture resource made from
 *   the resource whose file it names; a thematic break (`---`, `***`,
 *   `___`) becomes a section break (`bodyText.sectionBreak`); reference
 *   links (`[text][id]` with an `[id]: url` line) and autolinks
 *   (`<https://…>`) become ordinary links. Each conversion is listed in
 *   the content warnings (`gfmConverted`).
 * - `'none'`: Postext Markdown only, as up to postext 1.118: pipe tables,
 *   thematic breaks, reference links and autolinks print as text, and an
 *   image is left out. Books stored before 1.119 whose text holds any of
 *   them are pinned to it when they are read.
 */
export type MarkdownCompat = 'gfm' | 'none';

/** How the document's Markdown is read (#1950). */
export interface MarkdownConfig {
  /** Default `'gfm'` (see {@link MarkdownCompat}). */
  compat?: MarkdownCompat;
  /** Read MathML written in the text (#2105). Default `true`: a `<math>`
   *  element (also `mml:math`) outside code is the formula it draws, as if
   *  written in TeX — inline as `$…$`, a `display="block"` element alone
   *  on its lines as a display formula, its `id` the formula's `\label`.
   *  Its TeX annotation is used when it has one. `false` prints the markup
   *  as text, as up to postext 1.136; books stored before then whose text
   *  holds `<math` are pinned to it when they are read. */
  mathml?: boolean;
  /** Under `compat: 'gfm'`: two or more spaces at the end of a line of a
   *  paragraph or a quotation end the line there (#2431), as a backslash
   *  does (CommonMark's hard line break). Default `true`. `false` joins
   *  the next line with a space, as up to postext 1.148; books stored
   *  before then whose text has such a line are pinned to it when they
   *  are read. `bodyText.hardLineBreaks: false` turns these breaks off
   *  with the backslash ones. */
  trailingSpaceBreaks?: boolean;
  /** Where an image alone on its line without a title, and a diagram fence
   *  without a caption, are set (#2431). Both make an unnumbered picture
   *  with no caption (an image with a title, a fence with a `caption`, is
   *  a numbered figure and floats as figures do):
   *  - `'here'` (the default): where it stands in the text, as up to
   *    postext 1.148; when it does not fit under the text before it, it
   *    starts the next column and leaves the rest of this one empty;
   *  - `'auto'`: floated as a figure is, to the first place it fits, with
   *    the text going on around it;
   *  - `'top'` / `'bottom'`: floated to the top or the foot of a column.
   *  A fence's own `placement` attribute wins. */
  figurePlacement?: MarkdownFigurePlacement;
}

/** Where an untitled image or uncaptioned diagram is set
 *  (`markdown.figurePlacement`, #2431). */
export type MarkdownFigurePlacement = 'here' | 'auto' | 'top' | 'bottom';

/** What a thematic break (`---`, `***`, `___` alone on a line) prints
 *  when GitHub-flavoured Markdown is read (`markdown.compat: 'gfm'`):
 *  - `'space'` (the default): blank lines, as `:::space` leaves them
 *    (`lines` of them). Like `:::space`, none is left at the head of a
 *    column or a page, where the break no longer shows;
 *  - `'ornament'`: a line holding `ornament`, centred, with no indent,
 *    which marks the break at the head of a page too. */
export type SectionBreakDesign = 'space' | 'ornament';

/** A section break: what a thematic break prints (#1950). */
export interface SectionBreakConfig {
  /** Default `'space'` (see {@link SectionBreakDesign}). */
  design?: SectionBreakDesign;
  /** `design: 'space'`: how many blank lines, 1 to 10. Default 1. */
  lines?: number;
  /** `design: 'ornament'`: the text of the line, in the body's font. Any
   *  text: an asterism `⁂`, a fleuron `❧`, three spaced asterisks, a run of
   *  dashes for a short rule (`———`). Default `'* * *'`. */
  ornament?: string;
}

/** {@link SectionBreakConfig} with its defaults filled in. */
export interface ResolvedSectionBreakConfig {
  design: SectionBreakDesign;
  lines: number;
  ornament: string;
}
