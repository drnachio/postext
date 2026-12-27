// Pages filled by a template: their frames and modules.
import type { Point, Rect, Block, SourceRange, Writing } from './primitives.js';
import type { Line } from './lines.js';
import type { Fragment } from './fragments.js';
import type { FramePathSegment, BoxSurface } from './boxes.js';

/** Stable only within a particular snapshot. */
export interface FrameAddress {
  chapter: number;
  id: string;
}

/** A single frame decoration in the current revision. */
export interface FrameTextHit {
  field: 'label' | 'title';
  /** Zero for the tab, otherwise the zero-based title line. */
  line: number;
  /** Fitted, turned advance envelope in page coordinates. */
  bounds: Rect;
  /** The complete attribute value, or null for a design default. */
  source: SourceRange | null;
}

/** A physical view of a template frame. Distances are document pixels. */
export interface ComposedFrame extends FrameAddress {
  name: string;
  configPath: string;
  style: string | null;
  fence: Block | null;
  source: SourceRange | null;
  /** Before rotation, followed by the physical envelope after rotation. */
  rect: Rect;
  bounds: Rect;
  writing: Writing;
  rotate: number;
  layer: number;
  scale: number;
  overflow: number;
  transform: Fragment['transform'];
  contentTransform: Fragment['transform'];
  /** Half-open ranges refer to the owner page, even on a facing view. */
  ownerPage: number;
  columns: readonly [number, number];
  fragments: readonly [number, number];
  /** Translation from physical coordinates on the owner to this page. */
  offset: Point;
  continuedFrom: FrameAddress | null;
  continuesTo: FrameAddress | null;
  /** Unturned page coordinates with fit applied. Use transform for every panel item. */
  panel?: {
    /** `outline` is the outer edge, empty for a plain rectangle. */
    surfaces: Array<BoxSurface & {bounds: Rect; outline: FramePathSegment[]}>;
    label: Line | null;
    title: Line[];
  };
  /** Generated lines in unscaled frame coordinates, without manuscript ranges. */
  marks?: Line[];
  /** A reservation can hold more or fewer lines after the folio is known. */
  markBoxes?: Array<{ incoming: boolean; lines: readonly [number, number]; bounds: Rect }>;
}

/** A reusable instance in a page template. Only a deferred instance lacks boxes. */
export interface ComposedModule {
  name: string;
  template: string;
  configPath: string;
  first: Block;
  last: Block;
  source: SourceRange | null;
  attrs: Record<string, string>;
  attrSources: Record<string, SourceRange>;
  /** Physical page coordinates, before clipping. */
  rect: Rect | null;
  /** Logical coordinates of the entire design, including both sides of a spread. */
  flowRect: Rect | null;
}

export interface ComposedPage {
  template: string;
  configPath: string;
  /** Fence ordinal within the source chapter. */
  index: number;
  first: Block;
  last: Block;
  source: SourceRange | null;
  attrs: Record<string, string>;
  attrSources: Record<string, SourceRange>;
  continuation: number;
  half: 0 | 1 | null;
  facingPage: number | null;
  frames: ComposedFrame[];
  /** Assigned to this sheet. Query a later instance by name with session.module(). */
  modules?: ComposedModule[];
  /** Number of instances deferred to later sheets. */
  pendingModules?: number;
  /** Indices in frames, back to front. */
  paintOrder: number[];
  /** Exchange order. Skip frames owned by another page when reading text. */
  readingOrder: number[];
}
