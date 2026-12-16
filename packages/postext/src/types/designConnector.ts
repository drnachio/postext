import type { PageParity, PageRoleFilter, SidePosition } from './designPlacement.js';
import type { ColorValue, Dimension } from './page.js';

/** What ends a connector's line (#1056): nothing, a filled dot centred on
 *  the end, a filled arrowhead whose tip is the end, a ring (#1079: a
 *  hollow dot centred on the end, stroked in the line's width, the line
 *  stopping at its edge) or a bar (#1079: a stroke across the line at the
 *  end, in the line's width). */
export type LineCap = 'none' | 'dot' | 'arrow' | 'ring' | 'bar';

/** One end of a connector (#1056): a point on a side of a frame, a group,
 *  an instance of a repeated frame (`'#card[2]'`; `'#card[*]'` in a
 *  connector's `to` is every instance the page has) or another element of
 *  the decoration. */
export interface ConnectorEnd {
  to: `#${string}`;
  /** The side the line leaves or meets the box by; `start` / `end` follow
   *  the page's line direction (the right and the left of a right-to-left
   *  page). Default: the side facing the other end (for a tree's children,
   *  the side facing the parent). */
  side?: 'top' | 'bottom' | 'left' | 'right' | 'start' | 'end';
  /** The point along that side: its start, middle or end, or a fraction
   *  from its start (0…1; a horizontal side starts where the page's lines
   *  start, a vertical one at its top). Default `'center'`. */
  at?: SidePosition;
  /** Room between the box's edge and the line's end. Default 0. */
  gap?: Dimension;
  /** An anchor of the picture the frame holds (#1057, DESIGN §12.4): the
   *  end is that point of the first `:::figure` / `::resource` of the
   *  frame's story whose resource has the anchor, through the picture's
   *  crop, safe area and scale as its labels are, instead of a point of the
   *  frame's side. `side` then says which way the line arrives (default:
   *  from the other end), `at` is not read, and `gap` stops the line short
   *  of the point. An anchor no picture of the frame has: the end is left
   *  out (`labelAnchorUnknown`, with `connector`). */
  anchor?: string;
}

/** The look of a label's leader (#1057, DESIGN §12.4): the line from the
 *  label's box to its anchor point. */
export interface LeaderStyle {
  /** Default: the label's text colour. A colour with an alpha channel
   *  (`#rrggbbaa`) paints the line translucent (#1079). */
  color?: ColorValue;
  /** How opaque the line and its marks are, 0…1 (#1079), times the
   *  colour's own alpha. Default 1. Kept apart from the colour, so a
   *  palette-linked colour (the default main colour included) stays
   *  linked. */
  opacity?: number;
  /** Default 0.75 pt. */
  width?: Dimension;
  dash?: Dimension[];
  /** At the label's end. Default `'none'`. */
  startCap?: LineCap;
  /** At the anchor point. Default `'dot'`. */
  endCap?: LineCap;
  /** The size of a dot or a ring (across), an arrowhead (long) or a bar
   *  (across the line). Default 3 × width. */
  capSize?: Dimension;
  /** `'straight'` (the default): one segment from the middle of the box's
   *  side that faces the point; `'elbow'`: out of that side square, then
   *  along to the point. */
  routing?: 'straight' | 'elbow';
}

/**
 * A line that joins frames on a composed page (#1056, DESIGN §12.3): a
 * tree diagram's branches, an org chart, a timeline's drops, the arrows of
 * a flow chart. A decoration element of page templates only (running heads
 * and heading designs have no frames to join): laid after the frames'
 * final boxes, so it follows a text that grows, a language that is longer,
 * a group that moves its frames; painted under the frames as a vector
 * path, or over them (`over`, #1076; by default a pointer into a picture). An end on a frame the page does not have (collapsed, empty and
 * optional, an instance past the page's items) is dropped and the page's
 * reflow log says so (`connectorDropped`).
 */
export interface DesignConnectorElement {
  kind: 'connector';
  id: string;
  parity?: PageParity;
  pages?: PageRoleFilter;
  /** Running heads and a page template's decoration (#1087): drawn only on
   *  a composed page whose fence sets this attribute (`::::page{template=…
   *  folio}`: a flag, or any value but `false`). A page with no fence sets
   *  none. Ignored in heading, part and box designs. */
  when?: string;
  /** Running heads and a page template's decoration (#1087): not drawn on
   *  a composed page whose fence sets this attribute
   *  (`::::page{template=… frontmatter}`). Ignored in heading, part and box
   *  designs. */
  unless?: string;
  /** Read the frames' boxes as the template declares them (before groups
   *  and content move them). Default `false`. */
  pin?: boolean;
  /** The line's one end; a tree's parent. */
  from: ConnectorEnd;
  /** The other end, or several: one line to each (`straight`, `elbow`) or
   *  the children of a tree. */
  to: ConnectorEnd | ConnectorEnd[];
  /** `'straight'`: one segment. `'elbow'` (default): across, along, across
   *  again between facing sides (an L between a side and one across it).
   *  `'tree'`: a trunk from `from` to a bar, the bar over the children's
   *  points, a drop to each child. */
  routing?: 'straight' | 'elbow' | 'tree';
  /** Corner radius of an elbow's and a tree's bends. Default 0. */
  radius?: Dimension;
  /** Where an elbow's middle run or a tree's bar stands between the ends,
   *  0 (at `from`) … 1 (at the nearest `to`). Default 0.5. */
  trunk?: number;
  /** Default: the document's main colour. Palette-linked colours follow
   *  part and section palettes. A colour with an alpha channel
   *  (`#rrggbbaa`) paints the line translucent (#1079): a pale casing under
   *  a dashed line lets the picture under it show through. */
  color?: ColorValue;
  /** How opaque the line and its marks are, 0…1 (#1079), times the
   *  colour's own alpha. Default 1. Kept apart from the colour, so a
   *  palette-linked colour (the default main colour included) stays
   *  linked. */
  opacity?: number;
  /** Line width. Default `0.75pt`. */
  width?: Dimension;
  /** Dash pattern (on, off, …). Absent: solid. */
  dash?: Dimension[];
  /** Marks at the ends: `startCap` at `from`, `endCap` at every `to`.
   *  Default `'none'`. */
  startCap?: LineCap;
  endCap?: LineCap;
  /** Size of a dot or a ring (across), an arrowhead (long) or a bar
   *  (across the line). Default three times the line width. */
  capSize?: Dimension;
  /** Paint the line over every frame of the page (#1076) instead of with
   *  the rest of the decoration, under the frames. Default: `true` when
   *  an end has an `anchor` (a pointer into a picture, which its frame
   *  would cover), else `false`. */
  over?: boolean;
}
