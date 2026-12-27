// Lines of text: their runs, glyphs, inline objects, readings and tabs, placed or predicted.
import type { Point, Rect, Block, Color, SourceRange, Writing } from './primitives.js';

/** Positions in document pixels within a line. Add the line origin to x,
 * then apply the fragment transform to get a position on the page. */
export interface TabPlacement {
  /** UTF-16 offset in displayed paragraph text. Literal repeats may share an offset. */
  offset: number;
  /** Stop position including the paragraph indent. */
  at: number;
  align: 'start' | 'end' | 'center' | 'decimal';
  /** Logical start and end of the gap, excluding indentation. */
  start: number;
  end: number;
  /** Physical left edge after bidi reordering. */
  x: number;
  /** Null for previews or when there is no exact Markdown span. */
  source: SourceRange | null;
  /** Decorative ink. Rules carry empty text. The logical start and visual x can differ. */
  leader: { kind: 'text' | 'rule'; text: string; start: number; x: number; width: number } | null;
}
/** A shaped fragment of the pronunciation. Clusters and source fields
 * in these glyphs address local reading text, never the chapter. */
export interface ReadingPart {
  /** Rendered string after any configured kana substitution. */
  text: string;
  /** Physical displacement from the containing line's aligned origin. */
  origin: Point;
  /** Inline offset from the base and signed displacement from its baseline. */
  dx: number;
  dy: number;
  upright: boolean;
  writing: Writing;
  rtl: boolean;
  advance: number;
  /** Cross-axis baseline relative to this part's own origin. */
  baseline: number;
  height: number;
  runs: Run[];
  glyphs: Glyph[];
}
/** One placed pronunciation. Distances are document pixels. */
export interface RubyReading {
  /** Original reading, independent of the displayed glyphs. */
  text: string;
  language: string;
  /** One-based paragraph ordinal. Paired characters can share an id. */
  id: number;
  /** UTF-16 interval in the displayed paragraph, end exclusive. */
  base: readonly [number, number];
  /** Original chapter range of the base. Null in previews and generated text. */
  source: SourceRange | null;
  group: boolean;
  jukugo: boolean;
  position: 'over' | 'under' | 'right';
  /** Start of the allocated base along the inline axis, relative to the line. */
  start: number;
  width: number;
  /** Natural advance of the base before making space for the reading. */
  baseWidth: number;
  /** Width used by the 1.x interchange, including line-edge adjustments. */
  exchangeBaseWidth: number;
  readingWidth: number;
  inset: number;
  tracking: number;
  /** Union of the parts' ink in physical axes relative to the aligned line origin. */
  ink: Rect | null;
  parts: ReadingPart[];
}
/** Only present flags are transmitted. A free joint may be hyphenated without a division. */
export interface WordBreakInfo {
  wordDivided?: 'syllable' | 'character';
  wordOverflow?: boolean;
  numberOverflow?: boolean;
  hardHyphen?: boolean;
}
/** Extra properties when glyphs are requested. All indices are zero-based. */
export interface LineDetail {
  /** Present for lines with atomic boxes. Offsets always index the original text. */
  accessibleText?: string;
  glyphs?: Glyph[];
  runs?: Run[];
  /** Vertical lines only. Same coordinate space as baseline, which remains the central axis. */
  alphabeticBaseline?: number;
  /** Stroke rectangles in fragment coordinates, or local coordinates for a preview. */
  overlines?: { bounds: Rect; color: Color }[];
  /** One decoration per visible part of a backtick span, in paint order. */
  codeBoxes?: CodeBox[];
}
export interface PreviewLine extends WordBreakInfo, LineDetail {
  /** Physical displacement after indentation, before positioning the local glyphs. */
  alignment?: number;
  /** Present with glyph detail. */
  writing?: Writing;
  /** Local to the proposed paragraph. Source is null until committed. */
  readings?: RubyReading[];
  text: string;
  /** Predicted fields have no committed source span. */
  tabs?: TabPlacement[];
  offset: number;
  advance: number;
  height: number;
  baseline: number;
  rtl: boolean;
  hyphenated: boolean;
}
/** Placed initials refer to the fragment's line indices. A preview uses unplaced lines. */
export interface ParagraphOpening<T = number> {
  /** Null when the initial was declined. Consult the notice for the reason. */
  initial: {
    letter: T;
    hanging: T | null;
    /** Source consumed by the opening, including punctuation. Null in a preview. */
    source: SourceRange | null;
    /** UTF-16 range in the original plain paragraph. */
    plain: readonly [number, number];
    lines: number;
    /** One-based body line whose baseline the initial shares. */
    sink: number;
    reserve: number;
    room: number;
    rise: number;
    /** The complete first word and its remaining UTF-16 length in the body. */
    word: string;
    wordRest: number;
    unavailableFamily: string | null;
  } | null;
  notice: { reason: string; handling: 'reserve' | 'shrink' | 'skip' | null; lines: number | null } | null;
}
export interface Preview {
  revision: number;
  block: Block;
  preservesFlow: boolean;
  depth: number;
  lines: PreviewLine[];
  opening?: ParagraphOpening<PreviewLine>;
}
export type Glyph = readonly [
  gid: number, cluster: number, endCluster: number, sourceStart: number, sourceEnd: number,
  x: number, y: number, advance: number, pen: number,
];
/** Inline object. The label uses the chip's own coordinates. */
export interface InlineBox {
  /** Logical label, blank field description, or colour name. Omitted on code frames. */
  accessibleName?: string;
  kind?: 'label' | 'swatch' | 'other';
  style: string;
  field: string | null;
  attributes: Readonly<Record<string, string>>;
  bounds: Rect;
  transform: readonly [number, number, number, number, number, number];
  size: number;
  width: number;
  ascent: number;
  descent: number;
  marginLeft: number;
  marginRight: number;
  paddingX: number;
  borderWidth: number;
  borderRadius: number;
  background: Color;
  borderColor: Color;
  label: Line | null;
}
/** Resolved math in a glyph projection. Intrinsic width can exceed a display run's advance. */
export interface Equation {
  tex: string;
  display: boolean;
  labels: string[];
  error: string | null;
  unknownMacros: string[];
  /** Both delimiters in the owning chapter. Null for local resource fields. */
  source: SourceRange | null;
  width: number;
  height: number;
  ascent: number;
  depth: number;
  scale: number;
  viewBox: Rect;
  /** View box into the line's drawing group, before any fragment transform. */
  transform: readonly [number,number,number,number,number,number];
  bounds: Rect;
}
/** One code frame. Its text belongs to the enclosing line, including spaces. */
export interface CodeBox {
  /** Half-open UTF-8 byte interval in the line text. */
  bytes: readonly [number, number];
  /** Half-open interval of visual runs in that line. */
  runs: readonly [number, number];
  /** Painted inline distance from the aligned origin. */
  start: number;
  /** Logical prefix before justification and reordering. */
  naturalStart: number;
  /** Relative to the aligned line for predictions, in fragment coordinates after placement. */
  frame: InlineBox;
}
export interface Run {
  /** Reduced capital glyphs. Editable code keeps its original case in line.text. */
  smallCaps?: true;
  /** Horizontal group within one upright vertical cell (tate-chu-yoko). */
  combined?: true;
  /** Authored destination. Apply the application's activation policy before using it. */
  href?: string;
  /** Index into the enclosing line's readings. Fallback runs can share one base. */
  readingIndex?: number;
  /** A painted leader has a zero-length byte range in the logical line. */
  leader?: true;
  chip?: InlineBox;
  equation?: Equation;
  glyphs: readonly [number, number];
  bytes: readonly [number, number];
  font: number;
  size: number;
  weight: number;
  italic: boolean;
  color: Color;
  level: number;
  scale: Point;
  rotation: number;
  advance: number;
  start: number;
  underline: boolean;
  strike: boolean;
  ink: Rect | null;
}
/** Upright paths in the fragment's coordinates. The tick has round caps and joins. */
export interface TaskBox {
  checked: boolean;
  color: Color;
  bounds: Rect;
  stroke: number;
  /** Centerline of the inset outline. */
  outline: Rect;
  tick: readonly [Point, Point, Point] | null;
}
export interface Line extends WordBreakInfo, LineDetail {
  role: string;
  /** Present on a drawn task label even if glyphs were not requested. */
  taskBox?: TaskBox;
  /** Zero-based logical position of a table cell. */
  cell?: readonly [row: number, column: number];
  text: string;
  bounds: Rect;
  source: SourceRange | null;
  origin: Point;
  advance: number;
  baseline: number;
  writing: Writing;
  rtl: boolean;
  hyphenated: boolean;
  overfull: boolean;
  spaceRatio: number | null;
  letterSpacing?: number;
  tracking: number;
  glyphCount: number;
  /** Present with glyph detail on lines containing ruby. */
  readings?: RubyReading[];
  /** Present with glyph detail on lines containing aligned fields. */
  tabs?: TabPlacement[];
}
