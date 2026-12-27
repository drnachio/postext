// Carets, pointer hits and selections.
import type { Point, Rect, Block, Offset, SourceRange, Affinity, Writing } from './primitives.js';

export interface Caret {
  revision: number;
  block: Block;
  page: number;
  fragment: number;
  line: number;
  offset: Offset;
  affinity: Affinity;
  start: Point;
  end: Point;
  writing: Writing;
  rtl: boolean;
}
export type Motion = 'left' | 'right' | 'up' | 'down' | 'next' | 'previous'
  | 'wordStart' | 'wordEnd' | 'previousWordStart' | 'previousWordEnd'
  | 'lineStart' | 'lineEnd' | 'lineBefore' | 'lineAfter' | 'blockStart' | 'blockEnd' | 'textStart' | 'textEnd';
export interface Hit {
  page: number;
  /** Present when the fragment and caret belong to the other page of this spread. */
  ownerPage?: number;
  fragment: number;
  block: Block;
  bounds: Rect;
  source: SourceRange;
  target: {kind:'text';caret:Caret} | {kind:'cell';row:number;column:number}
    | {kind:'image' | 'fragment'} | {kind:'auxiliary';role:string};
}
export interface Highlight {
  selection: number;
  page: number;
  /** Logical fragment owner when the bounds are clipped onto the opposite page. */
  ownerPage?: number;
  fragment: number;
  line: number | null;
  block: Block;
  source: SourceRange;
  bounds: Rect;
  rtl: boolean;
}
