// Columns: balancing, the regions text wraps round and the footnote area
// (#1276: split out of vdt.ts).
import type { VDTBlock } from './blocks.js';
import type { BoundingBox } from './document.js';

/** The column-balancing levers (`headings.balancing`), in the order they
 *  are tried on a short column:
 *  - `trailingCallout` — a box closing the column moved down by the room
 *    under its foot (after `afterFloat` with `closingBox: 'last'`, never
 *    with `'off'`);
 *  - `heading` — whole grid lines above a heading;
 *  - `listEnd` — a grid line where a list ends;
 *  - `afterDisplay` — a grid line under a display formula or a box;
 *  - `afterFloat` — a grid line under a float band heading the column;
 *  - `looseParagraph` — a paragraph re-broken a line long (plus tracking
 *    when word spacing alone could not gain the line), or with
 *    `fillShortColumns` (#1236) a line short;
 *  - `listSpacing` — off-grid list space taken back so the item at the
 *    column's foot keeps one more line (`shrinkListSpacing`, #1768). */
export type BalanceLever = 'trailingCallout' | 'flexFigure' | 'heading' | 'listEnd' | 'afterDisplay' | 'afterFloat' | 'looseParagraph' | 'listSpacing';

/** Column balancing on a character grid (`VDTDocument.gridBalancing`,
 *  #632). */
export interface VDTGridBalancing {
  /** Balancing is off because the document is set on the grid in
   *  horizontal text and its configuration does not turn it on
   *  (`headings.balancing.enabled`): short columns are left short.
   *  (Vertical text has balancing off by default on or off the grid.) */
  off?: true;
  /** `headings.balancing.gridLines: 'off'`: no lever adds grid lines. */
  gridLines?: 'off';
}

/** What column balancing did to one block (`VDTBlock.balancing`). */
export interface VDTBalancing {
  /** The levers that fired on the block, in the order above. Usually one;
   *  a paragraph after a list can take the list-end line and also run a
   *  line long. */
  levers: BalanceLever[];
  /** Space the spacing levers added above the block, in px: whole grid
   *  lines, or the exact room under a closing box (`trailingCallout`).
   *  `0` when only `looseParagraph` fired — that paragraph grows by its
   *  extra lines instead. */
  spaceAbove: number;
  /** `looseParagraph`: lines the paragraph gained (-1 when
   *  `headings.balancing.fillShortColumns` set it a line short, #1236). */
  extraLines?: number;
  /** `flexFigure`: px the picture was set taller, cropped within its safe
   *  area (`Resource.safeArea`); `spaceAbove` is then `0`. */
  bodyGrowth?: number;
  /** `looseParagraph`: tracking that gained the line, in thousandths of an
   *  em (`0` when word spacing alone did; negative, tighter, for a
   *  paragraph set a line short); the block's `letterSpacing` is the same
   *  value in px. */
  tracking?: number;
  /** `listSpacing`: px of list spacing taken back in the column, above
   *  this item and above the items before it (#1768). */
  spaceTaken?: number;
}

export interface VDTColumn {
  index: number;
  bbox: BoundingBox;
  blocks: VDTBlock[];
  availableHeight: number;
  baselineOffset: number;
  /** Vertical band this column belongs to when a page is split into
   *  stacked bands (e.g. a full-width span above a multi-column flow).
   *  Absent for the plain single-band layout. */
  band?: number;
  /** `'text'` for a regular flow column, `'span'` for a full-width column
   *  that hosts page-spanning content, `'side'` for the float-only side
   *  column of a one-and-a-half layout (`layout.sideColumnRole: 'floats'`):
   *  body text never flows into it; the `span: 'side'` floats stacked in
   *  it consume its `availableHeight` from the top, so its used height is
   *  the stack's current bottom. Absent means `'text'`. */
  kind?: 'text' | 'span' | 'side';
  /** True when a `:::columnbreak` directive ended this column: its bottom
   *  gap is intentional, so column balancing leaves it alone. */
  forcedBreak?: boolean;
  /** True while a band cap (trailing or before a page-span box) cuts this
   *  column level with the others of its band. A closing band that ended
   *  level with no cap carries it too: its columns are cut on the grid line
   *  under its text when the flow of the page is closed (#713). */
  bandCapped?: boolean;
  /** True when a trailing band cap cut this column so a closing band ends
   *  level: its bottom is the level cut, and column balancing fills the
   *  column up to it even though the page does not flow on. */
  trailingCap?: boolean;
  /** Regions of the column that text wraps round (#627): a picture or a
   *  box narrower than the column, set at one of its sides, with the lines
   *  beside it set short. Page coordinates of the flow frame (as `bbox`);
   *  each covers the item and its gap on the text's side and under it, its
   *  height in whole grid lines from its top. Absent when nothing in the
   *  column wraps. */
  exclusions?: VDTExclusion[];
  /** In the column a page-span opener was set in, the foot (page y of the
   *  flow frame, as `bbox`) of the float band set under the opener at the
   *  column's head (#639, `layout.floatsUnderOpener`): the float is in
   *  `VDTPage.floats`, the column's text starts here, and the rule of the
   *  column's gutter starts no higher (`columnRuleSegments`). Absent when
   *  no float stands there. */
  headFloatFoot?: number;
  /** On a character grid (#632), the levers balancing would have used on
   *  this short column and the grid kept out: `'looseParagraph'` when a
   *  paragraph could gain its line only by spreading its characters off
   *  their cells, the whole-line levers (`'heading'`, `'listEnd'`,
   *  `'afterDisplay'`, `'afterFloat'`) under `headings.balancing.gridLines:
   *  'off'`. Why the column ends short; absent when nothing was refused. */
  gridRefused?: BalanceLever[];
}

/** A region of a column that text wraps round (see `VDTColumn.exclusions`,
 *  #627). */
export interface VDTExclusion {
  x: number;
  y: number;
  width: number;
  height: number;
  /** The side of the column it stands at, in the flow (the text runs on the
   *  other side). */
  side: 'left' | 'right';
  /** The space between the item and the text beside it (px), part of
   *  `width`. */
  gap: number;
  /** The id of the block that wraps the text: an inline figure's block, a
   *  float's, or a box's frame. */
  ownerId: string;
  /** A contour wrap (#883): the picture's shape, which sets each line
   *  beside it short by the shape's width there rather than by
   *  {@link width}. Absent: the rectangle. */
  contour?: VDTExclusionContour;
}

/** The shape a contour wrap runs round (#883), in page px: bands of the
 *  page, each with the shape's extent across it, and the margin kept round
 *  them (across, above and below). A line meets the shape where a band
 *  lies within the margin of the line's own band. */
export interface VDTExclusionContour {
  spans: VDTContourSpan[];
  margin: number;
  /** The insets are rounded up to whole multiples of this (px): one body
   *  character under a CJK character grid, so the lines keep to it. */
  quantum?: number;
}

/** One band of a contour (`VDTExclusionContour.spans`). */
export interface VDTContourSpan {
  y: number;
  height: number;
  left: number;
  right: number;
}

/** The notes set at the foot of one column (`footnotes.placement:
 *  'column'`). The note paragraphs themselves are in `VDTPage.floats` (and
 *  `doc.blocks`), so every renderer paints them as any block; the area
 *  carries what else is painted: the separator rule. */
export interface VDTFootnoteArea {
  /** The column the notes belong to. */
  columnIndex: number;
  /** From the separator's top edge (its space above included) to the last
   *  note's foot. */
  bbox: BoundingBox;
  /** Ids of the notes, in order. */
  noteIds: string[];
  /** The separator rule, when drawn: its left end, the y of its centre
   *  line, its length and thickness (px), and colour. */
  rule?: { x: number; y: number; width: number; lineWidthPx: number; color: string };
}
