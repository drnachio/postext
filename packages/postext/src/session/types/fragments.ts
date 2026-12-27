// Fragments of a page and what they hold: pictures, tables, contents rows, column groups and callouts.
import type { Rect, Block, Color, SourceRange } from './primitives.js';
import type { ParagraphOpening, Line } from './lines.js';
import type { BoxShape, BoxSurface } from './boxes.js';

/** A single video's playback policy, links and print artwork. */
export type Video = import('../../vdt/resources.js').VDTResourceVideo;

export interface Image {
  kind: 'image';
  id: string;
  bounds: Rect;
  alt: string;
  decorative: boolean;
  file: string | null;
  crop: Rect | null;
  /** Pieces to paint instead of the whole picture, each in its own place. */
  slices?: Array<{ bounds: Rect; crop: Rect | null }>;
  intrinsic: readonly [number, number] | null;
}
export interface Table {
  kind: 'table';
  bounds: Rect;
  rows: number;
  columns: number;
  headerRows: number;
  rules?: {kind: 'none' | 'grid' | 'horizontal' | 'outer' | 'other'} | {kind: 'booktabs'; rects: Rect[]};
  stroke?: Color;
  strokeWidth?: number;
  cells: Array<{row: number; column: number; rowSpan: number; columnSpan: number; bounds: Rect; text: string;
    sourceColumn?: number | null; image?: Image | null;
    alignment?: 'start' | 'end' | 'left' | 'right' | 'center' | 'justify';
    header: boolean; lines: readonly [number,number]; fill: Color}>;
}
/** Navigation entry from the converged outline. Valid on the page revision. */
export interface ContentsEntry {
  /** Heading or divider in the authored source. */
  target: Block;
  source: SourceRange | null;
  /** A divider without its own page points to the first following placement. */
  destination: {page: number; fragment: number; block: Block} | null;
  /** Zero identifies a part, one through six identify headings. */
  level: number;
  numbered: boolean;
  title: string;
  number: string;
  subtitle: string | null;
  label: string | null;
  /** Decorative leader text, excluded from copy and source selection. */
  leader: string | null;
}
/** Physical portion of one authored column group. Empty slots remain addressable. */
export interface ColumnGroup {
  /** Opening source fence. */
  block: Block;
  /** Complete fenced passage across continuations. */
  source: SourceRange | null;
  /** Independent streams keep their physical slots across breaks. */
  parallel: boolean;
  continued: boolean;
  narrow: boolean;
  /** Slot bounds and half-open page fragment ranges in flow order. */
  columns: Array<{ bounds: Rect; children: readonly [start: number, end: number] }>;
  rules: Array<{ bounds: Rect; color: Color }>;
}

/** Geometry of one piece of a callout, in the fragment's local coordinates.
 *  Apply the fragment transform once. Label and title indices refer to
 *  the session line query. Use Line.source for a directly addressable line. */
export interface CalloutFrame {
  style: string;
  /** Present on frames containing groups when columnGroups is supported. */
  groups?: ColumnGroup[];
  /** Present when capabilities().calloutFields is true. */
  backing?: Rect;
  body: Rect;
  background: Color;
  border: readonly [Color,number] | null;
  /** Corner radius of the box. */
  radius?: number;
  /** Paths to paint instead of the box when a rounded rectangle is not enough. */
  shapes?: BoxShape[];
  stripe: readonly [Rect,Color] | null;
  /** Paths to paint instead of the stripe when a round corner cuts it. */
  stripeShapes?: BoxShape[] | null;
  /** Half-open interval of child fragment indices on this page. */
  children: readonly [start: number, end: number];
  title: string;
  /** Original display-only header. Query lines by titleField for authored sources. */
  header: Line[];
  titleField?: {
    firstLine: number;
    lineCount: number;
    /** Original note, even in a numbered title. Generated headings have no direct line map. */
    source: SourceRange | null;
    direct: boolean;
  };
  label?: {
    line: number;
    placed: Line;
    bounds: Rect;
    background: Color;
    source: SourceRange | null;
    direct: boolean;
    rule: { bounds: Rect; color: Color } | null;
    /** Its own ink. A tab joined to the box is part of its shapes. */
    surface?: BoxSurface | null;
  } | null;
}

export interface Fragment {
  callout?: CalloutFrame;
  contents?: ContentsEntry;
  opening?: ParagraphOpening;
  block: Block;
  /** Generated paragraphs share the source owner and have their own ordinal per revision. */
  generated?: {
    ordinal: number;
    kind: 'bibliographyHeading' | 'bibliographyEntry' | 'citationNote' | 'contents' | 'statement' | 'other';
    key: string | null;
    before: boolean;
  };
  parent: number | null;
  kind: string;
  role: string;
  level?: number;
  note?: string;
  bounds: Rect;
  column: number;
  source: SourceRange | null;
  language: string;
  anchor: string | null;
  firstLine: number;
  last: boolean;
  floating: boolean;
  transform: readonly [number,number,number,number,number,number];
  lines: Line[];
  object: Image | Table | {kind:'vector';bounds:Rect;alt:string} | null;
}
