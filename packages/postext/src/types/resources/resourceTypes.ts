import type { ArabicNumeralStyle, CyrillicNumeralStyle, EastAsianNumeralStyle } from '../../numerals/numbering.js';
import type { Dimension } from '../page.js';
import type { CaptionStyleConfig } from './tableStyles.js';

/** @deprecated Legacy content-model resource used by the VDT renderer
 *  (`VDTBlock.resource`). The Resources-panel feature uses the newer
 *  `Resource` / `ResourceType` model below. Retained until the renderer
 *  migrates off it. */
export interface PostextResource {
  id: string;
  type: 'image' | 'table' | 'figure' | 'pullQuote';
  src?: string;
  alt?: string;
  caption?: string;
  content?: string;
  width?: number;
  height?: number;
}

// ---------------------------------------------------------------------------
// Resources model (issue #49) — user-managed, typed, numbered resources
// (images, SVGs, HTML tables) that can be referenced inline.
// ---------------------------------------------------------------------------

/** How a counter renders for a given resource type. The East Asian and
 *  Arabic styles keep their CSS names (`simp-chinese-informal`,
 *  `circled-decimal`, `arabic-indic`…). The ordered lists' spellings are
 *  read too (`upper-roman`, `arabic`…), and `一` counts in the numerals of
 *  the document's language, `壹` in the formal Chinese ones (#2438). */
export type ResourceCounterFormat =
  | 'decimal'
  | 'roman-lower'
  | 'roman-upper'
  | 'alpha-lower'
  | 'alpha-upper'
  | 'lower-roman'
  | 'upper-roman'
  | 'lower-alpha'
  | 'upper-alpha'
  | 'arabic'
  | '一'
  | '壹'
  | EastAsianNumeralStyle
  | ArabicNumeralStyle
  | CyrillicNumeralStyle;

/** When the per-type counter resets back to its starting value. `'never'`
 *  yields a single document-wide running count; `'h1'..'h6'` resets the
 *  counter whenever a heading of that level is encountered. */
export type ResourceCounterReset = 'never' | 'h1' | 'h2' | 'h3' | 'h4' | 'h5' | 'h6';

/** Whether figures, tables and the other resource types count by chapter
 *  or through the whole document (#2007, `PostextConfig.numbering.scope`):
 *  - `'auto'` (default): through the document when the first chapter's
 *    front matter has `article` (a journal article), else by chapter;
 *  - `'chapter'`: the built-in types number by chapter ("Figure 2.3"),
 *    article or not;
 *  - `'document'`: the built-in types count 1, 2, 3 through the document.
 *  Only a type still numbered the built-in way (`{h1}.{n}`, or `{h1}-{n}`,
 *  reset on every `h1`) follows the scope: a type the config numbers
 *  otherwise keeps its own numbering. Equations count through the document
 *  unless `math.equationNumbering` says otherwise, in every scope. */
export type NumberingScope = 'auto' | 'chapter' | 'document';

/** How the document numbers its resources (`PostextConfig.numbering`). */
export interface NumberingConfig {
  /** See {@link NumberingScope}. Default `'auto'`. */
  scope?: NumberingScope;
}

/** Where a resource floats on the page. `'auto'` (the default) detaches the
 *  resource from the running text and lands it in the first free slot after
 *  its first reference — the bottom of the referencing column, the top or
 *  bottom of the next empty column on the same page, then the bands of the
 *  next page. `'top'` / `'bottom'` restrict the search to top or bottom
 *  slots. `'here'` opts out of floating and embeds the resource inline at
 *  the exact `::resource` directive position. `'paragraph'` embeds it inline
 *  right after the paragraph that first cites it, no directive needed (after
 *  the rest of a list, or the box, the citation sits in). */
export type ResourceFloatPosition = 'auto' | 'top' | 'bottom' | 'here' | 'paragraph';

/** How wide a floated resource is. `'column'` keeps it within a single column;
 *  `'page'` spans the full content width across all columns (a full-width
 *  float that breaks the column flow). In a single-column layout the two are
 *  equivalent. `'side'` sets the resource in the side column of a
 *  one-and-a-half layout whose side column is reserved for floats
 *  (`layout.sideColumnRole: 'floats'`), stacked beside the paragraph that
 *  first cites it; on a page without such a column it behaves as
 *  `'column'`. */
export type ResourceFloatSpan = 'column' | 'page' | 'side';
/** Rotation of a floated resource on the page, a quarter turn either way:
 *  `'ccw'` turns the resource counter-clockwise — its top faces the left
 *  edge of the page and the reader turns the book clockwise to read it, the
 *  convention for landscape tables in a portrait book; `'cw'` turns it
 *  clockwise, its top facing the right edge. */
export type ResourceRotation = 'ccw' | 'cw';

/** Where a full-page plate is set (`ResourcePlacement.plate`, #1461):
 *  in the content area, or over the whole page to the trim or the bleed. */
export type ResourcePlateArea = 'content' | 'trim' | 'bleed';

/** Placement of a resource on the page. Resolved per resource, falling back to
 *  its {@link ResourceType.defaultPlacement} and then the built-in default
 *  (`auto` / `column`). See {@link resolveResourcePlacement}. */
export interface ResourcePlacement {
  position?: ResourceFloatPosition;
  span?: ResourceFloatSpan;
  /** Set the resource turned a quarter turn on the page (a landscape table
   *  in a portrait book). A rotated resource is always a page-span float:
   *  it is laid out along the height of the page's content area, rounded
   *  down to whole lines of the baseline grid and less one body line (the
   *  float gap every float band keeps), takes a whole page (a table too wide for one page continues on the next, cut
   *  between rows like an upright table), and sits flush to the spine when
   *  the margins are mirrored, flush left otherwise. Ignored for an inline
   *  (`position: 'here'`) embed. */
  rotate?: ResourceRotation;
  /** Fraction of the column (or page) width the float — or the inline
   *  embed — takes, `0 < width < 1`: a narrow table centred in its column.
   *  Or a length in mm, cm, in or pt (#1461), `{ value: 95, unit: 'mm' }`:
   *  the resource is set that wide in the slot the layout gives it where
   *  it lands (the column it is set in, a styled section's or a box's
   *  column included; the columns a column float takes; the content area
   *  for a page-span float; the side column). As wide as the slot or
   *  wider, it takes the whole slot. A turned picture is set at most that
   *  wide before it is turned. A length in px, em or rem is not read.
   *  A resource that writes a share takes it over its type's length.
   *  Default: the whole width. */
  width?: number | Dimension;
  /** Where a resource narrower than its slot sits: a float or embed
   *  narrowed by `width`, and a picture (bitmap or SVG) narrower than its
   *  slot — a bitmap smaller than the column, or one `layout.fitFiguresToPage`
   *  shrank — whose caption and note keep the slot's measure. A turned
   *  figure and one with its caption beside it stay flush left. Default
   *  `'left'` (up to postext 1.4 a narrower picture was always set flush
   *  left). Sides of the body flow, so on a right-to-left document's
   *  mirrored pages `'left'` is the sheet's right; `'start'` / `'end'`
   *  (#371) are the same sides by their logical names. */
  align?: 'left' | 'center' | 'right' | 'start' | 'end';
  /** How many adjacent columns a `span: 'column'` float takes, on a page of
   *  more than one text column: a picture across two of a newspaper's four
   *  columns (#505). A whole number, default 1. The float's measure is
   *  those columns and the gutters between them; it takes the head or foot
   *  of all of them at once, the columns after the first empty on the
   *  current page. As many columns as the page has (or more) is a
   *  `span: 'page'` float. Ignored by `'page'` and `'side'` spans, by a
   *  rotated resource and by an inline (`position: 'here'`) embed. */
  columns?: number;
  /** Set the caption beside the figure, in the float-only side column of
   *  a `oneAndHalf` layout (`layout.sideColumnRole: 'floats'`): the body
   *  keeps its column, the caption goes to the margin level with the
   *  figure's top (its bottom for a bottom float). A page without such a
   *  column keeps the caption under the figure. For a column float, and
   *  for a resource set where its `::resource` line stands (`position:
   *  'here'`, #729, `layout.inlineCaptionSide`) or after its citing
   *  paragraph (`'paragraph'`): there the caption stands
   *  level with the body's top when the side column is free over its
   *  band, else under the body. Not for a page-span or rotated resource,
   *  one inside a box, or one text wraps round.
   *
   *  `'inside'` (#1106): the caption and note stand beside the picture
   *  within its own slot, in any layout (one column, two, a page-span
   *  float, a resource set in the text, a box, a composed page's frame).
   *  The picture takes `width` of the slot (default 0.5) on its `align`
   *  side (`'center'` reads as `'left'`); the caption takes the rest of
   *  the slot after `layout.gutterWidth`, its first line level with the
   *  picture's top. The block is as tall as the taller of the two, and
   *  moves on whole like any float or embed. Pictures only (bitmap, SVG,
   *  video); a table, a turned resource and one on a vertical page keep
   *  the caption under them. A caption band narrower than a fifth of the
   *  slot goes back under the picture. */
  captionSide?: boolean | 'inside';
  /** A full-page plate (#1461): the picture (a bitmap, an SVG, or a
   *  video's poster) is set alone on a page of its own, as large as the
   *  content area holds with its caption and note under it (enlarged when
   *  it is smaller, reduced when it is larger, its proportions kept), and
   *  centred unless {@link align} says otherwise. The text runs on to the
   *  foot of the page it is cited on and resumes on the page after the
   *  plate. The plate takes the first fresh page it can have whole: a
   *  page where an opener, another float or a block that opened it
   *  already stands is passed over, three at most, and the next one is
   *  taken as it is. Its `position`, `span`, `width`, `shrink`, `rotate`,
   *  `captionSide`, `wrap` and `citingPage` are not read; a resource set
   *  in the text (`'here'`, `'paragraph'`) or on a vertical page is no plate. `true` is
   *  `'content'`; `'trim'` and `'bleed'` set the picture over the whole
   *  page instead, to the trim or out to the bleed: it is enlarged to
   *  cover it and cropped about its centre, the caption and note stay at
   *  the foot of the content area on a band of the page's paper colour,
   *  and the page takes the `'plate'` role (no running heads, folio or
   *  design elements unless a design names the role). Without cut lines
   *  (`page.cutLines`) there is no bleed on the page, and `'bleed'`
   *  reaches the trim. A bitmap enlarged past its resolution is reported
   *  by the print preflight (`lowImageResolution`) at the resolution it
   *  prints at, its crop counted. `false` on a resource turns off a plate
   *  its type sets. Default `false`. */
  plate?: boolean | ResourcePlateArea;
  /** Scale a floated picture (bitmap, SVG, a video's poster) down, keeping
   *  its proportions, to the room a slot has, instead of moving it on
   *  (#626). `'never'`: a float either fits a slot at its size or waits
   *  for a later one. `'page'`: a float too tall for the band of a fresh
   *  page — the content area less what already stands there: an opener,
   *  other floats, footnotes, the float gap — shrinks to that band.
   *  `'slot'`: as `'page'`, and a float too tall for a slot of the page it
   *  is cited on (or for a fresh page's band beside another float) shrinks
   *  to it when it fits there at {@link minScale} or more; the slots are
   *  tried in their usual order. A picture with a safe area is cropped
   *  within it first. Tables (which split), floated boxes, comic strips,
   *  rotated floats and inline embeds are never scaled by it. Default:
   *  the type's `defaultPlacement`, then `layout.floatShrink.mode`, then
   *  `'never'`. */
  shrink?: FloatShrinkMode;
  /** The smallest scale {@link shrink} sets a picture at, 0 to 1 (default
   *  0.7, then `layout.floatShrink.minScale`). A slot that needs less is
   *  passed over; on a fresh page, where the float has nowhere else to go,
   *  it is set at this scale and runs past the band. */
  minScale?: number;
  /** The measure of a picture's caption and note when the picture is
   *  narrower than its slot (scaled by {@link shrink} or
   *  `layout.fitFiguresToPage`, or a bitmap smaller than the column):
   *  `'slot'` (the default) keeps the slot's measure; `'body'` sets them
   *  as wide as the picture, under it per {@link align}. */
  captionMeasure?: 'slot' | 'body';
  /** Run the text beside the resource (#627): it sits at this side of its
   *  column, and the lines beside it are set to the measure left over,
   *  {@link wrapGap} clear of its box (caption included), then return to
   *  the full measure under it. `'left'` / `'right'` are sides of the body
   *  flow, as {@link align}'s (on a right-to-left document's mirrored
   *  pages `'left'` is the sheet's right); `'start'` / `'end'` are the
   *  same sides by their logical names. Applies to an inline embed
   *  (`position: 'here'`, the text after the `::resource` line runs beside
   *  it; `'paragraph'` alike, the text after the citing paragraph) and to
   *  a `span: 'column'` float at the head or foot of one column
   *  (the column's first or last lines run beside it); a page-span float,
   *  a float across several columns, a side-column float, a rotated one
   *  and anything in vertical text keep their whole band. The resource
   *  takes {@link width} of the column, or `layout.wrap.defaultWidth`
   *  when it sets none. Where the text left beside it would be narrower
   *  than `layout.wrap.minTextWidth`, or the resource shorter than
   *  `layout.wrap.minLinesBeside` lines, it takes its band whole and a
   *  `textWrap` warning says so. `'contour'` (#883) runs the text round
   *  the picture's shape instead (`Resource.contour`: a polygon or the
   *  bitmap's alpha channel), the picture at the side {@link align} names
   *  (`'right'` / `'end'`, else the left): each line is set as short as the
   *  shape is wide beside it, plus the contour's margin; a picture whose
   *  shape is not known runs round its box (`textWrap` warning, reason
   *  `noContour`). Default `'none'`. */
  wrap?: ResourceWrap;
  /** The space between a wrapped resource's box (caption included) and
   *  the text beside it, and under it before the text runs full width
   *  again (rounded up to whole grid lines). Default `layout.wrap.gap`,
   *  else one body line, the float gap. */
  wrapGap?: Dimension;
  /** Let a `'top'` or `'auto'` float head the page (a page-span float) or
   *  the column (a column float, across {@link columns} too) where the line
   *  that first cites it lands, as LaTeX's `t` placement does, instead of
   *  the first free slot after that line (#633). The text above the
   *  reference moves down under it. It takes that head only when it fits
   *  there within `layout.maxTopFraction` of the column, when the earlier
   *  floats of its numbering sequence are already set, when the page is
   *  not the first of a chapter or the page after a forced break (an
   *  opener, a part, a `:::pagebreak`), and when nothing spanning the page
   *  (a heading, a box) stands above the citing line; and only when, so
   *  set, the citing line still lands on that page (that column). The
   *  engine settles this over a few extra placement passes; a float that
   *  does not qualify takes its usual slot. Rotated floats, side-column
   *  floats and the rest of a table split across pages never do. Default:
   *  the type's `defaultPlacement`, then `layout.floatsAtCitingPage`, then
   *  `false`. */
  citingPage?: boolean;
  /** Where the author set the float by hand (dragged in the canvas): a
   *  slot on a page counted from the page that first cites it. The engine
   *  tries that slot first and nothing else on that page; when it cannot
   *  be taken (the float does not fit, or the slot comes before the
   *  citation), the float is placed as usual and the layout reports it
   *  (`floatPinMissed`). Floats only; paged outputs only. */
  pin?: ResourcePin;
}

/** A float's hand-set slot (see `ResourcePlacement.pin`). */
export interface ResourcePin {
  /** Pages after the one that first cites the float: `0` is that page. */
  page: number;
  /** The text column, counted from 0 in reading order; unset for any
   *  (a page-span float ignores it). */
  column?: number;
  /** The head or the foot of the column (of the page, for a page-span
   *  float). */
  slot: 'top' | 'bottom';
}

/** The side of its column a resource or a box sits on with text running
 *  beside it (see `ResourcePlacement.wrap`, #627). */
export type WrapSide = 'none' | 'left' | 'right' | 'start' | 'end';

/** `ResourcePlacement.wrap`: a side, or `'contour'` (#883), the text
 *  running round the picture's shape (`Resource.contour`) rather than its
 *  box, the picture at the side its `align` names (`'right'` / `'end'`;
 *  anything else is the left). */
export type ResourceWrap = WrapSide | 'contour';

/** The document's text wrap settings (`LayoutConfig.wrap`, #627). */
export interface TextWrapConfig {
  /** Default `ResourcePlacement.wrapGap`: the space between a wrapped
   *  picture and the text. Default: one body line (the float gap). */
  gap?: Dimension;
  /** The narrowest measure the text beside a wrapped picture may take: a
   *  length, or a share of the column (`0.3`). Narrower, the picture takes
   *  its band whole (`textWrap` warning). Default 12 em of body text. */
  minTextWidth?: Dimension | number;
  /** The fewest lines of text worth setting beside a picture. A picture
   *  shorter than that (gap included) takes its band whole (`textWrap`
   *  warning). Default 2. */
  minLinesBeside?: number;
  /** The share of the column a wrapped resource takes when its placement
   *  sets no `width`, 0 to 1. Default 0.45. */
  defaultWidth?: number;
}

/** How a floated picture is scaled to the room of a slot (see
 *  `ResourcePlacement.shrink`). */
export type FloatShrinkMode = 'never' | 'page' | 'slot';

/** A user-definable category of resource (e.g. "Figure", "Table"). Drives
 *  numbering, caption prefixes, and inline-reference labels. */
export interface ResourceType {
  /** Stable identifier, referenced by `Resource.typeId`. */
  id: string;
  /** Display name, singular (e.g. "Figure"). */
  name: string;
  /** Optional plural display name (e.g. "Figures"). */
  namePlural?: string;
  /** Compact label used in inline references (e.g. "Fig."). */
  shortLabel: string;
  /** Template for the computed number. Placeholders: `{n}` (the counter),
   *  `{h1}`..`{h6}` (current heading numbers). E.g. `'{h1}.{n}'`. A token
   *  takes the style a heading template's does after a colon (#730):
   *  `'{h1:A}.{n}'` prints "A.1" under a lettered appendix, `'{h1:I}.{n}'`
   *  "II.3", and `{n:i}` wins over `counterFormat` for that token. Without
   *  one a heading number is decimal and `{n}` follows `counterFormat`. `''`
   *  prints no number: the caption reads "Do. Caption" and a reference the
   *  label alone, though the counter still counts. */
  numberingTemplate: string;
  /** When the counter resets. */
  resetOn: ResourceCounterReset;
  /** How the `{n}` counter is formatted. The page and list spellings of a
   *  format are read too (`'lower-roman'`, `'arabic'`…, see
   *  `parseNumberFormat`); an unknown value counts in decimal and is
   *  reported by `collectConfigWarnings`. */
  counterFormat: ResourceCounterFormat;
  /** Prefix prepended to the caption (e.g. "Figure"). The computed number
   *  follows this prefix, then a full stop ("Figure 1.7. "); without a
   *  number the stop follows the prefix, less its end spaces, unless it
   *  ends in `.`, `:`, `!`, `?` or `…` (or a full-width form) already. */
  captionPrefix: string;
  /** Default placement for resources of this type, used when a resource does
   *  not specify its own `placement`. Falls back to `auto` / `column`. */
  defaultPlacement?: ResourcePlacement;
  /** Optional partial caption-style override for resources of this type.
   *  Only the keys set here replace the resolved global `captionStyle`; the
   *  rest is inherited (see `mergeCaptionStyle`). */
  captionStyle?: CaptionStyleConfig;
  /** Snap the flow back onto the baseline grid under a figure or table of
   *  this type set in the text (`placement: 'here'`), the space under it
   *  rounded up to whole grid lines. `false` keeps the exact space the
   *  resource leaves: the text after it may sit off the grid until the
   *  next block that snaps. Floats set in a band at the head or foot of a
   *  column, and resources the text wraps round, are not affected.
   *  Default `true`. */
  snapToGrid?: boolean;
  /** Open a figure or table of this type set in the text on a grid line:
   *  the space above it rounds up so its top sits on the baseline grid,
   *  the float gap a minimum — the rule lists have in `snapTopToGrid`.
   *  Floats and wrapped resources are not affected. Default `false`. */
  snapTopToGrid?: boolean;
}

/** The concrete payload kind a `Resource` carries. */
export type ResourceKind = 'bitmap' | 'svg' | 'table' | 'video' | 'score' | 'diagram';
