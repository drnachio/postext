import type { FolioPaperConfig } from './folio.js';

/** A measure of a binding profile, in millimetres, written so that one
 *  profile serves every trim:
 *  - a number: the same for any trim (a 3 mm square);
 *  - steps: the first whose `upTo` trim the book fits in, the last one
 *    (without `upTo`) for anything larger (board that the printer thickens
 *    on big books);
 *  - a ratio of the trim width or height, within `min` and `max` (flaps). */
export type ProductionLength =
  | number
  | ProductionLengthStep[]
  | { ratio: number; of?: 'width' | 'height'; min?: number; max?: number };

export interface ProductionLengthStep {
  /** Trim this step covers, mm; a book fits when both sides are within. */
  upTo?: { width: number; height: number };
  mm: number;
}

/** A trim size, mm. */
export interface TrimMm {
  width: number;
  height: number;
}

/** A paper as a profile of the user's library: the stock Folio already
 *  knows (`type`, `grammage`, `bulk`, finish, shade…) with a name, and who
 *  sells it. */
export interface PaperProfile extends FolioPaperConfig {
  id: string;
  name: string;
  supplier?: string;
  commercialName?: string;
}

/** How the cover is made: a softcover glued (`'perfect'`, PUR or hot
 *  melt) or sewn, or a case (hardcover) whose spine is flat or round. */
export type BindingStyle = 'perfect' | 'sewnSoftcover' | 'caseFlat' | 'caseRound';

/** The measures of a binding, every one a {@link ProductionLength}. Those of
 *  a softcover apply to a softcover, those of a case to a case; the jacket
 *  and the endpapers to whichever has them. */
export interface BindingMeasures {
  /** Added to the thickness of the block for the spine: glue, sewing and,
   *  on a softcover, the cover board round it. */
  spineAllowance: ProductionLength;
  /** Softcover: bleed round the cover sheet. */
  bleed: ProductionLength;
  /** Softcover: distance of the hinge scores from each spine fold (0: the
   *  cover is only scored at the spine). */
  hingeScore: ProductionLength;
  /** Softcover: width of each flap. */
  flapWidth: ProductionLength;
  /** Softcover with flaps: how much narrower than the trim each cover
   *  panel is made, so the flap folds just inside the fore-edge. */
  flapFoldInset: ProductionLength;
  /** Case: board thickness. */
  board: ProductionLength;
  /** Case: how far the boards stand out from the block at head, foot and
   *  fore-edge (the square). */
  square: ProductionLength;
  /** Case: the joint (hinge gap) between each board and the spine. */
  joint: ProductionLength;
  /** Case: the cover material turned in round the boards. */
  turnIn: ProductionLength;
  /** Case: how much narrower than the trim each board is cut at the spine
   *  side, before the square is added at the fore-edge. */
  boardSetback: ProductionLength;
  /** Case: added to block + 2 × board for the width of the spine board. */
  caseSpineAllowance: ProductionLength;
  /** Round case: added to the flat case spine for the round. */
  roundSpineAllowance: ProductionLength;
  /** Jacket: extra width at each fore-edge fold, for the board it wraps. */
  jacketFoldAllowance: ProductionLength;
  /** Jacket: width of each flap. */
  jacketFlapWidth: ProductionLength;
  /** Jacket: bleed round the sheet. */
  jacketBleed: ProductionLength;
  /** Endpapers: glue strip along the fold, tipped onto the block. */
  endpaperGlueStrip: ProductionLength;
  /** Endpapers: bleed at head, foot and fore-edge (none at the fold). */
  endpaperBleed: ProductionLength;
  /** Safe zone kept clear inside each fold, score, joint and trim. */
  safeMargin: ProductionLength;
  /** How far past the trim the design is drawn, mm: beyond it, out to the
   *  end of the bleed or the turn-in, the background and the movable
   *  elements are mirrored (`coverPage`'s `mirrorMargin`). */
  designMargin: ProductionLength;
  /** Clearance inside each side of the spine, mm. Left out: 2 mm, 1 mm on
   *  spines of 9 mm or less. */
  spineSafe?: ProductionLength;
  /** Band beside the spine on the front and back panels kept clear of
   *  text, mm: the hinge of a case laminate (KDP 10 mm). Left out: none
   *  beyond the safe margin. */
  hingeClear?: ProductionLength;
}

/** What a binding profile can make; a book outside it gets a
 *  `profileOutOfRange` warning instead of a cover nobody can bind. */
export interface BindingAccepts {
  trim?: { min?: TrimMm; max?: TrimMm };
  spine?: { min?: number; max?: number };
  /** Page count, after rounding to the signature. */
  pages?: { min?: number; max?: number };
}

/** A finished spine for page counts up to `upToPages`, mm: printers that
 *  make case spines in steps (Lulu's casewrap) give a table, not a
 *  formula. */
export interface SpineStep {
  upToPages: number;
  mm: number;
}

/** A binding as a profile of the user's library: a style, its measures
 *  (any left out take the defaults of the style) and its limits. */
export interface BindingProfile {
  id: string;
  name: string;
  printer?: string;
  style: BindingStyle;
  /** Pages per signature: the page count is rounded up to it. */
  signature?: number;
  measures?: Partial<BindingMeasures>;
  accepts?: BindingAccepts;
  /** Thickness of one page, mm, as a print-on-demand platform publishes
   *  it (KDP white paper: 0.002252 in). Set, the spine is pages × this
   *  instead of the book's own paper. */
  pageCaliper?: number;
  /** The finished spine by page count (the case's, on a case), over the
   *  calculated one. The last step serves any count beyond it. */
  spineTable?: SpineStep[];
  /** The spine is only an estimate: the platform gives the real one on
   *  its template, to be set as the version's `spineOverride`. */
  spineEstimated?: boolean;
  /** The platform's rule for spine lettering, under the version's own. */
  spineText?: { minPages?: number; minSpine?: number };
  /** The box on the back cover where the platform prints its barcode
   *  (KDP: 2 × 1.2 in in the corner by the spine and the foot), mm, from
   *  the back panel's spine edge and foot. The book's own barcode goes in
   *  it; without one, it is kept clear for the platform's. */
  barcodeBox?: BarcodeBox;
  /** The platform's rules for the book's retail listing (its keywords and
   *  description, from the front matter), checked with the cover. */
  listing?: ListingRules;
}

/** What a platform takes in a book's listing (#1777): the front matter's
 *  `keywords` (a list, or one line split at `;` or `,`) and `description`
 *  (text with a few HTML tags). */
export interface ListingRules {
  /** The platform, for the messages (`KDP`). */
  platform: string;
  keywords?: {
    /** Keywords the listing takes. */
    max?: number;
    /** Size of one keyword in UTF-8 bytes: an accented letter takes two. */
    maxBytes?: number;
    /** Size of one keyword in characters, for a platform that counts
     *  them so (Lulu: under 50). */
    maxChars?: number;
    /** Size of the whole list as the one line a platform takes, its
     *  keywords joined by `;` with no spaces, in characters (IngramSpark:
     *  500). */
    maxLineChars?: number;
  };
  description?: {
    /** Characters, tags included. */
    maxChars?: number;
    /** UTF-8 bytes, tags included, for a platform that counts them so
     *  (IngramSpark: 4,000). */
    maxBytes?: number;
    /** The fewest characters it takes, spaces not counted (Lulu: 50). A
     *  book without a description is not checked. */
    minChars?: number;
    /** The HTML tags it takes, lower case; any other is reported. An
     *  empty list: no tag at all (Lulu). */
    tags?: string[];
  };
  /** Words and phrases a keyword may not use (claims, the platform's
   *  programmes), matched whole and in any case. */
  bannedTerms?: string[];
}

/** A box kept for the barcode on the back cover, mm. */
export interface BarcodeBox {
  width: number;
  height: number;
  /** From the back panel's edge on the spine side. */
  fromSpine: number;
  /** From the back panel's foot. */
  fromFoot: number;
}

/** A version of the book as it is manufactured: a binding, its own ISBN
 *  and cover, over the same text block as the other versions (a paperback
 *  and a hardcover of one book). */
export interface ProductionVersion {
  id: string;
  name: string;
  /** This version's ISBN: each binding has its own. */
  isbn?: string;
  /** Five-digit add-on printed after the barcode. In Spain it carries no
   *  price: the ISBN agency only allows it starting with 9, for the
   *  publisher's own use (90000: no price). */
  isbnAddOn?: string;
  /** The ISBN of the whole work, for a volume of a collection or of a work
   *  in several volumes: the barcode carries the volume's (`isbn`), and
   *  this one is printed as text beside it. */
  workIsbn?: string;
  /** A profile id of the library, or the profile itself. */
  binding: string | BindingProfile;
  /** Softcover: flaps; case: a dust jacket. */
  flaps?: boolean;
  /** Case: the cover printed and laminated over the boards, or cloth
   *  (stamped, usually under a jacket). Default `'printed'`. */
  caseMaterial?: 'printed' | 'cloth';
  /** Measures this version sets for itself, mm, over the profile's (the
   *  printer asks for a different joint on this one book). */
  overrides?: Partial<Record<keyof BindingMeasures, number>>;
  /** The spine as the printer gives it, mm: replaces the calculated one. */
  spineOverride?: number;
  /** How the spine is lettered: falling (`'topToBottom'`, ISO 6357, the
   *  default) or rising (`'bottomToTop'`, the older Spanish way), the
   *  narrowest spine that takes text, mm, and the fewest pages (KDP: 79). */
  spineText?: { direction?: 'bottomToTop' | 'topToBottom'; minSpine?: number; minPages?: number };
  /** On a profile with a `barcodeBox`, who prints the barcode in it:
   *  `'book'` (its own, from `isbn`) or `'printer'` (the box is left clear
   *  for the platform's). Default `'book'` with an ISBN, else `'printer'`. */
  barcodeBy?: 'book' | 'printer';
}

/** The collection or multi-volume work a book belongs to: its own ISBN
 *  (printed as text next to the volume's), and its catalogue of
 *  advertisements for the endpapers. */
export interface ProductionCollection {
  name: string;
  /** The whole work's ISBN, printed beside the barcode of a version that
   *  names no `workIsbn` of its own. */
  isbn?: string;
  /** The collection's titles in order, each with an optional picture
   *  resource of the book: what `::catalogue` and a cover's `catalogue`
   *  element set on the endpapers. */
  catalogue?: { id: string; title: string; resource?: string }[];
  /** The catalogue entry (`id`) that is this book: marked where the
   *  catalogue is set. */
  volume?: string;
}

/** A book's print production (#1655, #1666): the versions it is published
 *  in, each with its binding and ISBN, the profiles they name, and the
 *  collection it belongs to. It belongs to the book, never to its design,
 *  and no layout reads it: the book block's paper is `folio.paper` and its
 *  pages' `:::paper` stocks. */
export interface ProductionConfig {
  /** Each binding the book is published in, in order. */
  versions?: ProductionVersion[];
  /** Binding profiles the versions name, carried with the book so a bundle
   *  opened elsewhere finds them (the built-in ones need not be listed). */
  bindings?: BindingProfile[];
  /** Paper profiles the book was set up with, carried with it. */
  papers?: PaperProfile[];
  /** The collection or multi-volume work the book belongs to. */
  collection?: ProductionCollection;
}
