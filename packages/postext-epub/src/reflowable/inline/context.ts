// What the running text needs to know about its document.

import type { CjkRegion } from 'postext';

/** What turning lines into items needs to know about their document. */
export interface InlineContext {
  /** Index of the chapter document (footnote ids are per document). */
  doc: number;
  /** Language of the text: a Catalan `l·l` broken as `l-` | `l` gets its
   *  middle dot back. */
  lang: string;
  /** Size (px) of the block's text, for formulas sized in ems. */
  basePx: number;
  /** A footnote marker was read: whether it is the note's first. */
  noteRef(id: string): boolean;
  /** The document is set in vertical lines: emphasis marks on the right
   *  of the text are the default side (`under right`, see `.pt-dots`). */
  vertical?: boolean;
  /** Vertical CJK text (#428, #2131): the short numbers (`uprightDigits`)
   *  and Japanese !? pairs the print sets in one upright cell, which carry no
   *  `tcy` flag (the renderers find them with `verticalRuns`), are
   *  written as `.pt-tcy` too. */
  tcy?: { region: CjkRegion; uprightDigits: number };
  /** The one-em space after a Japanese ？ or ！ (`cjk.spaceAfterQuestion`,
   *  #418) is on: the empty `autospace` segment after such a mark, which
   *  the print paints as space, is written as an ideographic space. */
  spaceAfterQuestion?: boolean;
  /** Emphasis marks other than the filled dot on the default side were
   *  read: the classes they need (`pt-dots-filled-sesame`, `pt-dots-over`…),
   *  for the stylesheet to define. */
  dotsClass?(cls: string): void;
}
